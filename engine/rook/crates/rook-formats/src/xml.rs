use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{Content, ContentType, Ref, Variant};

fn is_escaped(value: u32) -> bool {
    value < 0x20 && value != 0x09 && value != 0x0A
}

fn is_escaped_byte(byte: u8) -> bool {
    is_escaped(u32::from(byte))
}

fn push_reference(out: &mut Vec<u8>, byte: u8) {
    out.extend_from_slice(format!("&#{byte};").as_bytes());
}

pub(crate) fn preserve_control_characters(xml: Vec<u8>) -> Vec<u8> {
    if !xml.iter().copied().any(is_escaped_byte) {
        return xml;
    }
    let mut out = Vec::with_capacity(xml.len() + 16);
    let mut i = 0;
    let mut in_tag = false;
    let mut quote: Option<u8> = None;
    let mut in_cdata = false;
    while i < xml.len() {
        let byte = xml[i];
        if in_cdata {
            if xml[i..].starts_with(b"]]>") {
                out.extend_from_slice(b"]]>");
                i += 3;
                in_cdata = false;
            } else if is_escaped_byte(byte) {
                out.extend_from_slice(b"]]>");
                push_reference(&mut out, byte);
                out.extend_from_slice(b"<![CDATA[");
                i += 1;
            } else {
                out.push(byte);
                i += 1;
            }
        } else if in_tag {
            if let Some(active) = quote {
                if byte == active {
                    quote = None;
                    out.push(byte);
                } else if is_escaped_byte(byte) {
                    push_reference(&mut out, byte);
                } else {
                    out.push(byte);
                }
                i += 1;
            } else if byte == b'>' {
                out.push(byte);
                in_tag = false;
                i += 1;
            } else if matches!(byte, b'"' | b'\'') {
                quote = Some(byte);
                out.push(byte);
                i += 1;
            } else {
                out.push(byte);
                i += 1;
            }
        } else if xml[i..].starts_with(b"<![CDATA[") {
            out.extend_from_slice(b"<![CDATA[");
            in_cdata = true;
            i += 9;
        } else if byte == b'<' {
            in_tag = true;
            out.push(byte);
            i += 1;
        } else if is_escaped_byte(byte) {
            push_reference(&mut out, byte);
            i += 1;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    out
}

pub(crate) fn protect_control_characters(xml: &[u8]) -> (Option<Vec<u8>>, Option<char>) {
    if !xml.iter().copied().any(is_escaped_byte) && !xml.windows(2).any(|window| window == b"&#") {
        return (None, None);
    }
    let mut out = Vec::with_capacity(xml.len());
    let mut block: Option<char> = None;
    let mut protect = |out: &mut Vec<u8>, value: u32| {
        let first = *block.get_or_insert_with(|| unused_block(xml));
        let mut buffer = [0u8; 4];
        out.extend_from_slice(stand_in(first, value).encode_utf8(&mut buffer).as_bytes());
    };
    let mut in_cdata = false;
    let mut i = 0;
    while i < xml.len() {
        if is_escaped_byte(xml[i]) && xml[i] != b'\r' {
            protect(&mut out, u32::from(xml[i]));
            i += 1;
            continue;
        }
        if in_cdata {
            if xml[i..].starts_with(b"]]>") {
                out.extend_from_slice(b"]]>");
                i += 3;
                in_cdata = false;
            } else {
                out.push(xml[i]);
                i += 1;
            }
            continue;
        }
        if xml[i..].starts_with(b"<![CDATA[") {
            out.extend_from_slice(b"<![CDATA[");
            i += 9;
            in_cdata = true;
            continue;
        }
        if xml[i] == b'&'
            && xml.get(i + 1) == Some(&b'#')
            && let Some((value, end)) = numeric_reference(xml, i)
            && is_escaped(value)
        {
            protect(&mut out, value);
            i = end;
            continue;
        }
        out.push(xml[i]);
        i += 1;
    }
    if block.is_some() {
        (Some(out), block)
    } else {
        (None, None)
    }
}

fn stand_in(first: char, value: u32) -> char {
    char::from_u32(first as u32 + value).unwrap_or(first)
}

fn numeric_reference(xml: &[u8], start: usize) -> Option<(u32, usize)> {
    let mut at = start + 2;
    let hex = matches!(xml.get(at), Some(b'x' | b'X'));
    if hex {
        at += 1;
    }
    let digits = at;
    while at < xml.len()
        && (if hex {
            xml[at].is_ascii_hexdigit()
        } else {
            xml[at].is_ascii_digit()
        })
    {
        at += 1;
    }
    if at == digits || xml.get(at) != Some(&b';') {
        return None;
    }
    let text = std::str::from_utf8(&xml[digits..at]).ok()?;
    let value = u32::from_str_radix(text, if hex { 16 } else { 10 }).ok()?;
    Some((value, at + 1))
}

fn unused_block(xml: &[u8]) -> char {
    let mut used: rustc_hash::FxHashSet<u32> = String::from_utf8_lossy(xml)
        .chars()
        .map(u32::from)
        .collect();
    let mut at = 0;
    while at + 1 < xml.len() {
        if xml[at] == b'&'
            && xml[at + 1] == b'#'
            && let Some((value, end)) = numeric_reference(xml, at)
        {
            used.insert(value);
            at = end;
            continue;
        }
        at += 1;
    }
    (0xE000..0xF8E0)
        .chain(0xF0000..0xFFFE0)
        .chain(0x10_0000..0x10_FFE0)
        .step_by(32)
        .find(|first| (*first..first + 32).all(|value| !used.contains(&value)))
        .and_then(char::from_u32)
        .unwrap_or('\u{E000}')
}

pub(crate) fn restore_control_characters(dom: &mut WeakDom, block: char) {
    let refs: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = dom.get_by_ref_mut(referent) else {
            continue;
        };
        restore_text(&mut instance.name, block);
        for value in instance.properties.values_mut() {
            restore_variant(value, block);
        }
    }
}

fn restored(text: &str, block: char) -> Option<String> {
    let first = u32::from(block);
    let stands = |c: char| (first..first + 32).contains(&u32::from(c));
    text.contains(stands).then(|| {
        text.chars()
            .map(|c| {
                if stands(c) {
                    char::from_u32(u32::from(c) - first).unwrap_or(c)
                } else {
                    c
                }
            })
            .collect()
    })
}

fn restore_text(text: &mut String, block: char) {
    if let Some(value) = restored(text, block) {
        *text = value;
    }
}

fn restore_variant(value: &mut Variant, block: char) {
    match value {
        Variant::String(text) => restore_text(text, block),
        Variant::ContentId(id) => {
            if let Some(text) = restored(id.as_str(), block) {
                *id = text.into();
            }
        }
        Variant::Content(content) => {
            if let ContentType::Uri(uri) = content.value()
                && let Some(uri) = restored(uri, block)
            {
                *content = Content::from_uri(uri);
            }
        }
        Variant::Font(font) => {
            restore_text(&mut font.family, block);
            if let Some(face_id) = &mut font.cached_face_id {
                restore_text(face_id, block);
            }
        }
        Variant::EnumItem(item) => restore_text(&mut item.ty, block),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(input: &[u8]) -> String {
        String::from_utf8(preserve_control_characters(input.to_vec())).unwrap()
    }

    #[test]
    fn leaves_documents_without_carriage_returns_alone() {
        let input = b"<roblox version=\"4\">\n  <string name=\"x\">a\nb</string>\n</roblox>";
        assert_eq!(preserve_control_characters(input.to_vec()), input.to_vec());
    }

    #[test]
    fn escapes_text_attribute_and_cdata_carriage_returns() {
        assert_eq!(
            escaped(b"<a x=\"1\r2\">a\rb</a>"),
            "<a x=\"1&#13;2\">a&#13;b</a>"
        );
        assert_eq!(
            escaped(b"<a><![CDATA[a\rb]]></a>"),
            "<a><![CDATA[a]]>&#13;<![CDATA[b]]></a>"
        );
        assert_eq!(
            escaped(b"<a><![CDATA[\r]]></a>"),
            "<a><![CDATA[]]>&#13;<![CDATA[]]></a>"
        );
    }

    #[test]
    fn protects_only_control_references_outside_cdata() {
        let input = b"<a x=\"&#13;\">&#xD;&#10;<![CDATA[&#13;]]>&#xE000;</a>";
        let (protected, block) = protect_control_characters(input);
        let placeholder = stand_in(block.expect("block used"), 13);
        let protected = protected.expect("document rewritten");
        let text = String::from_utf8(protected).unwrap();
        assert_eq!(
            text,
            format!("<a x=\"{placeholder}\">{placeholder}&#10;<![CDATA[&#13;]]>&#xE000;</a>")
        );
    }
}
