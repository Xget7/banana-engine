//! XML text adjustments `rbx_xml` does not make.
//!
//! XML 1.0 normalizes literal carriage returns to line feeds in both text and
//! CDATA, so a script's CRLF text written by `rbx_xml` reads back with LF
//! only. Writing carriage returns as `&#13;` keeps them. In CDATA a character
//! reference is literal text, so the section is split around the reference.
//!
//! `rbx_xml`'s reader also drops every whitespace-only character event, which
//! would discard a `&#13;` that stands alone between CDATA pieces. Before
//! decoding, character references to CR become an unused private-use
//! character so they arrive as characters; after decoding, the tree is
//! restored.

use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{Content, ContentType, Ref, Variant};

/// Rewrite literal `\r` bytes in an XML document as `&#13;`, splitting CDATA
/// sections where needed. Other bytes are unchanged.
pub(crate) fn preserve_carriage_returns(xml: Vec<u8>) -> Vec<u8> {
    if !xml.contains(&b'\r') {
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
            } else if byte == b'\r' {
                out.extend_from_slice(b"]]>&#13;<![CDATA[");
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
                } else if byte == b'\r' {
                    out.extend_from_slice(b"&#13;");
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
        } else if byte == b'\r' {
            out.extend_from_slice(b"&#13;");
            i += 1;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    out
}

/// Swap character references to `\r` outside CDATA for an unused private-use
/// character, returning the rewritten document (when anything changed) and the
/// character used.
pub(crate) fn protect_carriage_returns(xml: &[u8]) -> (Option<Vec<u8>>, Option<char>) {
    if !xml.windows(2).any(|window| window == b"&#") {
        return (None, None);
    }
    let mut out = Vec::with_capacity(xml.len());
    let mut placeholder: Option<char> = None;
    let mut in_cdata = false;
    let mut i = 0;
    while i < xml.len() {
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
            && value == 13
        {
            let used = *placeholder.get_or_insert_with(|| unused_placeholder(xml));
            let mut buffer = [0u8; 4];
            out.extend_from_slice(used.encode_utf8(&mut buffer).as_bytes());
            i = end;
            continue;
        }
        out.push(xml[i]);
        i += 1;
    }
    if placeholder.is_some() {
        (Some(out), placeholder)
    } else {
        (None, None)
    }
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

fn unused_placeholder(xml: &[u8]) -> char {
    let mut referenced = rustc_hash::FxHashSet::default();
    let mut at = 0;
    while at + 1 < xml.len() {
        if xml[at] == b'&'
            && xml[at + 1] == b'#'
            && let Some((value, end)) = numeric_reference(xml, at)
        {
            referenced.insert(value);
            at = end;
            continue;
        }
        at += 1;
    }
    ('\u{E000}'..='\u{F8FF}')
        .chain('\u{F0000}'..='\u{FFFFD}')
        .chain('\u{100000}'..='\u{10FFFD}')
        .find(|&candidate| {
            let mut buffer = [0u8; 4];
            let bytes = candidate.encode_utf8(&mut buffer).as_bytes();
            !referenced.contains(&(candidate as u32))
                && !xml.windows(bytes.len()).any(|window| window == bytes)
        })
        .unwrap_or('\u{E000}')
}

/// Put `\r` back wherever the placeholder was used in decoded text values.
pub(crate) fn restore_carriage_returns(dom: &mut WeakDom, placeholder: char) {
    let refs: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = dom.get_by_ref_mut(referent) else {
            continue;
        };
        restore_text(&mut instance.name, placeholder);
        for value in instance.properties.values_mut() {
            restore_variant(value, placeholder);
        }
    }
}

fn restore_text(text: &mut String, placeholder: char) {
    if text.contains(placeholder) {
        *text = text.replace(placeholder, "\r");
    }
}

fn restore_variant(value: &mut Variant, placeholder: char) {
    match value {
        Variant::String(text) => restore_text(text, placeholder),
        Variant::ContentId(id) => {
            if id.as_str().contains(placeholder) {
                *id = id.as_str().replace(placeholder, "\r").into();
            }
        }
        Variant::Content(content) => {
            if let ContentType::Uri(uri) = content.value()
                && uri.contains(placeholder)
            {
                let restored = uri.replace(placeholder, "\r");
                *content = Content::from_uri(restored);
            }
        }
        Variant::Font(font) => {
            restore_text(&mut font.family, placeholder);
            if let Some(face_id) = &mut font.cached_face_id {
                restore_text(face_id, placeholder);
            }
        }
        Variant::EnumItem(item) => restore_text(&mut item.ty, placeholder),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(input: &[u8]) -> String {
        String::from_utf8(preserve_carriage_returns(input.to_vec())).unwrap()
    }

    #[test]
    fn leaves_documents_without_carriage_returns_alone() {
        let input = b"<roblox version=\"4\">\n  <string name=\"x\">a\nb</string>\n</roblox>";
        assert_eq!(preserve_carriage_returns(input.to_vec()), input.to_vec());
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
    fn protects_only_carriage_return_references_outside_cdata() {
        let input = b"<a x=\"&#13;\">&#xD;&#10;<![CDATA[&#13;]]>&#xE000;</a>";
        let (protected, placeholder) = protect_carriage_returns(input);
        let placeholder = placeholder.expect("placeholder used");
        let protected = protected.expect("document rewritten");
        let text = String::from_utf8(protected).unwrap();
        assert_eq!(
            text,
            format!("<a x=\"{placeholder}\">{placeholder}&#10;<![CDATA[&#13;]]>&#xE000;</a>")
        );
    }
}
