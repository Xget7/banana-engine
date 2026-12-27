use rbx_dom_weak::{Instance, Ustr, WeakDom};
use rbx_types::{Content, ContentType, Ref, Variant};

const CDATA_START: &[u8] = b"<![CDATA[";
const CDATA_END: &[u8] = b"]]>";
const CDATA_SEAM: &[u8] = b"]]><![CDATA[";
const STAND_INS: u32 = 64;

fn is_escaped(value: u32) -> bool {
    value < 0x20 && value != 0x09 && value != 0x0A
}

fn is_escaped_byte(byte: u8) -> bool {
    is_escaped(u32::from(byte))
}

fn is_noncharacter(text: &[u8]) -> bool {
    matches!(text, [0xEF, 0xBF, 0xBE | 0xBF, ..])
}

fn needs_reference(text: &[u8]) -> bool {
    text.iter().copied().any(is_escaped_byte)
        || (0..text.len()).any(|at| is_noncharacter(&text[at..]))
}

fn push_reference(out: &mut Vec<u8>, byte: u8) {
    out.extend_from_slice(format!("&#{byte};").as_bytes());
}

pub(crate) fn preserve_control_characters(xml: Vec<u8>) -> Vec<u8> {
    if !needs_reference(&xml) && !xml.contains(&b'\t') && find(&xml, CDATA_SEAM).is_none() {
        return xml;
    }
    let mut out = Vec::with_capacity(xml.len() + 16);
    let mut i = 0;
    let mut in_tag = false;
    let mut quote: Option<u8> = None;
    while i < xml.len() {
        let byte = xml[i];
        if in_tag {
            if let Some(active) = quote {
                if byte == active {
                    quote = None;
                    out.push(byte);
                } else if is_escaped_byte(byte) || byte == b'\t' {
                    push_reference(&mut out, byte);
                } else if is_noncharacter(&xml[i..]) {
                    xml[i..i + 3]
                        .iter()
                        .for_each(|&byte| push_reference(&mut out, byte));
                    i += 2;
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
        } else if xml[i..].starts_with(CDATA_START) {
            let mut text = Vec::new();
            let mut sections = 0;
            while xml[i..].starts_with(CDATA_START) {
                let start = i + CDATA_START.len();
                let end = find(&xml[start..], CDATA_END).map_or(xml.len(), |at| start + at);
                text.extend_from_slice(&xml[start..end]);
                i = xml.len().min(end + CDATA_END.len());
                sections += 1;
            }
            push_text(&mut out, &text, sections == 1);
        } else if byte == b'<' {
            in_tag = true;
            out.push(byte);
            i += 1;
        } else if is_escaped_byte(byte) {
            push_reference(&mut out, byte);
            i += 1;
        } else if is_noncharacter(&xml[i..]) {
            xml[i..i + 3]
                .iter()
                .for_each(|&byte| push_reference(&mut out, byte));
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    out
}

fn push_text(out: &mut Vec<u8>, text: &[u8], was_whole: bool) {
    if was_whole && !needs_reference(text) {
        out.extend_from_slice(CDATA_START);
        out.extend_from_slice(text);
        out.extend_from_slice(CDATA_END);
        return;
    }
    let mut noncharacter = 0;
    for (at, &byte) in text.iter().enumerate() {
        if is_noncharacter(&text[at..]) {
            noncharacter = 3;
        }
        match byte {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            _ if noncharacter > 0 || is_escaped_byte(byte) => push_reference(out, byte),
            _ => out.push(byte),
        }
        noncharacter -= u8::from(noncharacter > 0);
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn opens_text_element(xml: &[u8]) -> bool {
    xml.starts_with(b"<string ") || xml.starts_with(b"<ProtectedString ")
}

fn is_blank_text(xml: &[u8]) -> bool {
    xml.iter()
        .find(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .is_none_or(|&byte| byte == b'<')
}

fn byte_reference(xml: &[u8], at: usize) -> Option<(u8, usize)> {
    if !xml[at..].starts_with(b"&#") {
        return None;
    }
    let (value, end) = numeric_reference(xml, at)?;
    let byte = u8::try_from(value).ok().filter(|byte| !byte.is_ascii())?;
    Some((byte, end))
}

fn join_byte_references(xml: &[u8]) -> Option<Vec<u8>> {
    find(xml, b"&#")?;
    let mut out = Vec::with_capacity(xml.len());
    let mut joined = false;
    let mut i = 0;
    while i < xml.len() {
        if xml[i..].starts_with(CDATA_START) {
            let end = find(&xml[i..], CDATA_END).map_or(xml.len(), |at| i + at + CDATA_END.len());
            out.extend_from_slice(&xml[i..end]);
            i = end;
            continue;
        }
        let mut bytes = Vec::new();
        let mut written = Vec::new();
        while let Some((byte, end)) = byte_reference(xml, i) {
            bytes.push(byte);
            written.push(&xml[i..end]);
            i = end;
        }
        if bytes.is_empty() {
            out.push(xml[i]);
            i += 1;
            continue;
        }
        let mut written = written.into_iter();
        for chunk in bytes.utf8_chunks() {
            for c in chunk.valid().chars() {
                let references = written.by_ref().take(c.len_utf8());
                if matches!(c, '\u{FFFE}' | '\u{FFFF}') {
                    references.for_each(|reference| out.extend_from_slice(reference));
                } else {
                    references.for_each(drop);
                    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    joined = true;
                }
            }
            for reference in written.by_ref().take(chunk.invalid().len()) {
                out.extend_from_slice(reference);
            }
        }
    }
    joined.then_some(out)
}

fn noncharacter_reference(xml: &[u8], at: usize) -> Option<(u32, usize)> {
    let (first, at) = byte_reference(xml, at)?;
    let (second, at) = byte_reference(xml, at)?;
    let (third, end) = byte_reference(xml, at)?;
    is_noncharacter(&[first, second, third]).then(|| (u32::from(third & 0x3F), end))
}

pub(crate) fn protect_control_characters(xml: &[u8]) -> (Option<Vec<u8>>, Option<char>) {
    let joined = join_byte_references(xml);
    let (protected, block) = protect_controls(joined.as_deref().unwrap_or(xml));
    (protected.or(joined), block)
}

fn protect_controls(xml: &[u8]) -> (Option<Vec<u8>>, Option<char>) {
    if !xml.iter().copied().any(is_escaped_byte)
        && !xml.windows(2).any(|window| window == b"&#")
        && !xml
            .windows(4)
            .any(|window| window.starts_with(CDATA_END) && window[3].is_ascii_whitespace())
    {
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
    let mut in_text_element = false;
    let mut in_tag = false;
    let mut quote = None;
    let mut blank = false;
    let mut i = 0;
    while i < xml.len() {
        let in_text = in_text_element && !in_tag;
        if in_text && !in_cdata && blank && xml[i] != b'<' {
            i += 1;
            continue;
        }
        if is_escaped_byte(xml[i]) && (xml[i] != b'\r' || in_text) {
            protect(&mut out, u32::from(xml[i]));
            i += 1;
            continue;
        }
        if in_cdata {
            if xml[i..].starts_with(b"]]>") {
                out.extend_from_slice(b"]]>");
                i += 3;
                in_cdata = false;
                blank = is_blank_text(&xml[i..]);
            } else {
                out.push(xml[i]);
                i += 1;
            }
            continue;
        }
        if xml[i..].starts_with(CDATA_START) {
            out.extend_from_slice(CDATA_START);
            i += CDATA_START.len();
            in_cdata = true;
            continue;
        }
        if in_tag {
            match (quote, xml[i]) {
                (None, b'"' | b'\'') => quote = Some(xml[i]),
                (None, b'>') => {
                    in_tag = false;
                    in_text_element &= xml[i - 1] != b'/';
                    blank = is_blank_text(&xml[i + 1..]);
                }
                (Some(open), byte) if byte == open => quote = None,
                _ => {}
            }
        } else if xml[i..].starts_with(b"<!--") {
            let end = find(&xml[i..], b"-->").map_or(xml.len(), |at| i + at + 3);
            out.extend_from_slice(&xml[i..end]);
            i = end;
            blank = is_blank_text(&xml[i..]);
            continue;
        } else if xml[i] == b'<' {
            in_tag = true;
            in_text_element = opens_text_element(&xml[i..]);
        }
        if let Some((value, end)) = noncharacter_reference(xml, i) {
            protect(&mut out, value);
            i = end;
            continue;
        }
        if xml[i] == b'&'
            && xml.get(i + 1) == Some(&b'#')
            && let Some((value, end)) = numeric_reference(xml, i)
            && (is_escaped(value) || (in_text && matches!(value, 0x09 | 0x0A | 0x20)))
        {
            protect(&mut out, value);
            i = end;
            continue;
        }
        out.push(xml[i]);
        i += 1;
    }
    (
        (block.is_some() || out.len() != xml.len()).then_some(out),
        block,
    )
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
    (0xE000..0xF8C0)
        .chain(0xF0000..0xFFFC0)
        .chain(0x10_0000..0x10_FFC0)
        .step_by(STAND_INS as usize)
        .find(|first| (*first..first + STAND_INS).all(|value| !used.contains(&value)))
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
        if let Some(class) = restored(&instance.class, block) {
            instance.class = class.as_str().into();
        }
        let renamed: Vec<(Ustr, String)> = (instance.properties.keys())
            .filter_map(|&key| Some((key, restored(&key, block)?)))
            .collect();
        for (key, name) in renamed {
            if let Some(value) = instance.properties.remove(&key) {
                instance.properties.insert(name.as_str().into(), value);
            }
        }
        for value in instance.properties.values_mut() {
            restore_variant(value, block);
        }
    }
}

fn restored(text: &str, block: char) -> Option<String> {
    let first = u32::from(block);
    let stands = |c: char| (first..first + STAND_INS).contains(&u32::from(c));
    text.contains(stands).then(|| {
        text.chars()
            .map(|c| {
                if stands(c) {
                    let value = match u32::from(c) - first {
                        offset @ (0x3E | 0x3F) => 0xFFC0 + offset,
                        offset => offset,
                    };
                    char::from_u32(value).unwrap_or(c)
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

    #[test]
    fn leaves_documents_without_carriage_returns_alone() {
        let input = b"<roblox version=\"4\">\n  <string name=\"x\">a\nb</string>\n</roblox>";
        assert_eq!(preserve_control_characters(input.to_vec()), input.to_vec());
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
