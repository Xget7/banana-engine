use std::ops::Range;

use quick_xml::Reader;
use quick_xml::events::Event;
use rbx_dom_weak::WeakDom;
use rbx_types::{Ref, Variant};

use crate::legacy::attribute;

const CONTENT_MAP: &str = "AssetContentMap";
pub(crate) const CONTENT_MAP_CLASS: &str = "Terrain";
pub(crate) const CONTENT_MAP_PROPERTY: &str = "VoxelGridAssetContentMap";
pub(crate) const OBSERVED_CONTENT_MAP_TEXT: &str = "[]";
const STRING: &str = "string";
const BOM: &[u8] = b"\xEF\xBB\xBF";

const READABLE: [&str; 35] = [
    "Axes",
    "BinaryString",
    "Color3",
    "Color3uint8",
    "ColorSequence",
    "Content",
    "ContentId",
    "CoordinateFrame",
    "Faces",
    "Font",
    "NetAssetRef",
    "NumberRange",
    "NumberSequence",
    "OptionalCoordinateFrame",
    "PhysicalProperties",
    "ProtectedString",
    "Ray",
    "Rect2D",
    "Ref",
    "SecurityCapabilities",
    "SharedString",
    "UDim",
    "UDim2",
    "UniqueId",
    "Vector2",
    "Vector2int16",
    "Vector3",
    "Vector3int16",
    "bool",
    "double",
    "float",
    "int",
    "int64",
    STRING,
    "token",
];

pub const INVALID_UTF8: &str = "invalid UTF-8";
pub(crate) const UNREADABLE_ATTRIBUTES: &str = "unreadable attributes";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedProperty {
    pub referent: Option<Ref>,
    pub item_referent: Option<String>,
    pub class: String,
    pub property: String,
    pub type_name: String,
    pub stored: Vec<u8>,
}

pub fn unread_warning(skipped: &[SkippedProperty]) -> Option<String> {
    let lost: Vec<_> = (skipped.iter())
        .filter(|skip| ![INVALID_UTF8, UNREADABLE_ATTRIBUTES].contains(&skip.type_name.as_str()))
        .collect();
    let names: Vec<_> = (lost.iter().take(5))
        .map(|skip| format!("{}.{}", skip.class, skip.property))
        .collect();
    let more = if lost.len() > names.len() {
        format!(" and {} more", lost.len() - names.len())
    } else {
        String::new()
    };
    let noun = if lost.len() == 1 { "value" } else { "values" };
    (!lost.is_empty()).then(|| {
        format!(
            "{} {noun} couldn't be read and would be lost on save: {}{more}",
            lost.len(),
            names.join(", ")
        )
    })
}

struct Element {
    item_referent: Option<String>,
    class: String,
    property: String,
    type_name: String,
    open: usize,
    close: Option<usize>,
    inner: Range<usize>,
    text_only: bool,
}

impl Element {
    fn is_content_map(&self) -> bool {
        is_content_map(&self.class, &self.property)
    }

    fn tag_names(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        (std::iter::once(self.open).chain(self.close)).map(|at| at..at + self.type_name.len())
    }
}

pub(crate) fn is_content_map(class: &str, property: &str) -> bool {
    class == CONTENT_MAP_CLASS && property == CONTENT_MAP_PROPERTY
}

#[derive(Debug, Clone, PartialEq)]
pub struct OmittedProperty {
    pub referent: Ref,
    pub class: String,
    pub property: String,
    pub value: Variant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmittedAttribute {
    pub referent: Ref,
    pub instance: String,
    pub attribute: String,
    pub value_type: rbx_types::VariantType,
}

impl std::fmt::Display for OmittedAttribute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cannot save attribute {} on {}: ",
            self.attribute, self.instance
        )?;
        if self.value_type == rbx_types::VariantType::Ref {
            f.write_str("the file encoding of an instance reference is unknown")
        } else {
            write!(f, "a file cannot store a {:?} attribute", self.value_type)
        }
    }
}

pub(crate) fn is_empty_content_map(text: &str) -> bool {
    let mut characters = text.chars().filter(|c| !c.is_whitespace());
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (None, None, None) | (Some('['), Some(']'), None)
    )
}

pub(crate) fn read_content_maps(xml: &[u8]) -> (Option<Vec<u8>>, Vec<SkippedProperty>) {
    let unreadable = elements(xml, |_, _, type_name| !READABLE.contains(&type_name));
    let (maps, skipped): (Vec<_>, Vec<_>) = (unreadable.into_iter()).partition(|element| {
        element.type_name == CONTENT_MAP && element.is_content_map() && element.text_only
    });
    let skipped = (skipped.into_iter())
        .map(|element| SkippedProperty {
            referent: None,
            stored: xml[element.inner].to_vec(),
            item_referent: element.item_referent,
            class: element.class,
            property: element.property,
            type_name: element.type_name,
        })
        .collect();
    let rewritten = (!maps.is_empty()).then(|| rename(xml, &maps, STRING));
    (rewritten, skipped)
}

pub(crate) fn write_content_maps(dom: &WeakDom, xml: Vec<u8>) -> Vec<u8> {
    let has_map = dom.descendants().any(|instance| {
        instance.class == CONTENT_MAP_CLASS
            && matches!(
                instance.properties.get(&CONTENT_MAP_PROPERTY.into()),
                Some(Variant::String(_))
            )
    });
    if !has_map {
        return xml;
    }
    let maps = elements(&xml, |class, property, type_name| {
        type_name == STRING && is_content_map(class, property)
    });
    rename(&xml, &maps, CONTENT_MAP)
}

fn rename(xml: &[u8], elements: &[Element], type_name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(xml.len() + elements.len() * 2 * CONTENT_MAP.len());
    let mut copied = 0;
    for name in elements.iter().flat_map(Element::tag_names) {
        out.extend_from_slice(&xml[copied..name.start]);
        out.extend_from_slice(type_name.as_bytes());
        copied = name.end;
    }
    out.extend_from_slice(&xml[copied..]);
    out
}

fn elements(xml: &[u8], wanted: impl Fn(&str, &str, &str) -> bool) -> Vec<Element> {
    let start = if xml.starts_with(BOM) { BOM.len() } else { 0 };
    let Ok(text) = std::str::from_utf8(&xml[start..]) else {
        return Vec::new();
    };
    let mut reader = Reader::from_str(text);
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = false;

    let mut out = Vec::new();
    let mut items: Vec<(Option<String>, String)> = Vec::new();
    let mut in_properties = false;
    let mut depth = 0usize;
    let mut current: Option<Element> = None;
    loop {
        let at = start + reader.buffer_position() as usize;
        let Ok(event) = reader.read_event() else {
            return out;
        };
        let end = start + reader.buffer_position() as usize;
        match event {
            Event::Eof => return out,
            Event::Start(tag) if in_properties => {
                depth += 1;
                if depth > 1 {
                    if let Some(element) = &mut current {
                        element.text_only = false;
                    }
                    continue;
                }
                current = property(&tag, &items, &wanted, at + 1, end);
            }
            Event::Empty(tag) if in_properties => {
                if depth > 0 {
                    if let Some(element) = &mut current {
                        element.text_only = false;
                    }
                } else {
                    out.extend(property(&tag, &items, &wanted, at + 1, end));
                }
            }
            Event::End(_) if in_properties => {
                if depth == 0 {
                    in_properties = false;
                    continue;
                }
                depth -= 1;
                if depth == 0
                    && let Some(mut element) = current.take()
                {
                    element.close = Some(at + 2);
                    element.inner.end = at;
                    out.push(element);
                }
            }
            Event::Start(tag) => match tag.local_name().as_ref() {
                "Item" => items.push((
                    attribute(&tag, "referent"),
                    attribute(&tag, "class").unwrap_or_default(),
                )),
                "Properties" => in_properties = !items.is_empty(),
                _ => {}
            },
            Event::End(tag) if tag.local_name().as_ref() == "Item" => {
                items.pop();
            }
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {}
            _ => {
                if let Some(element) = &mut current {
                    element.text_only = false;
                }
            }
        }
    }
}

fn property(
    tag: &quick_xml::events::BytesStart<'_>,
    items: &[(Option<String>, String)],
    wanted: impl Fn(&str, &str, &str) -> bool,
    open: usize,
    end: usize,
) -> Option<Element> {
    let (item_referent, class) = items.last()?;
    let type_name = tag.local_name().as_ref().to_owned();
    let property = attribute(tag, "name")?;
    wanted(class, &property, &type_name).then(|| Element {
        item_referent: item_referent.clone(),
        class: class.clone(),
        property,
        open: open + tag.name().as_ref().len() - type_name.len(),
        type_name,
        close: None,
        inner: end..end,
        text_only: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_types_are_never_skipped_silently() {
        let skipped = |type_name: &str| {
            let xml = format!(
                r#"<roblox version="4"><Item class="FutureGadget"><Properties><{type_name} name="P">?</{type_name}></Properties></Item></roblox>"#
            );
            let options = rbx_xml::DecodeOptions::new()
                .reflection_database(rook_reflection::rbx_database())
                .property_behavior(rbx_xml::DecodePropertyBehavior::ReadUnknown);
            rbx_xml::from_str(&xml, options).is_ok_and(|dom| {
                let gadget = dom.get_by_ref(dom.root().children()[0]).unwrap();
                gadget.properties.is_empty()
            })
        };
        assert!(skipped(CONTENT_MAP));
        for type_name in READABLE {
            assert!(!skipped(type_name), "{type_name}");
        }
    }

    #[test]
    fn emptiness_ignores_whitespace() {
        for text in ["", " ", "[]", " [ \n] "] {
            assert!(is_empty_content_map(text), "{text:?}");
        }
        for text in ["[1]", "[][]", "{}", "[", "[[]]"] {
            assert!(!is_empty_content_map(text), "{text:?}");
        }
    }
}
