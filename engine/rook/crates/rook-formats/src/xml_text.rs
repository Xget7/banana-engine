use rbx_dom_weak::{Instance, Ustr, WeakDom};
use rbx_types::{Content, ContentId, ContentType, Variant};

use crate::SkippedProperty;
use crate::normalize::clone_builder;

pub const XML_FORBIDDEN: &str = "character XML cannot carry";

fn forbidden(c: char) -> bool {
    c == '\0'
}

fn replaced(text: &str) -> Option<String> {
    text.contains(forbidden)
        .then(|| text.replace(forbidden, "\u{FFFD}"))
}

fn carried(value: &Variant, lost: &mut Vec<Vec<u8>>) -> Option<Variant> {
    let mut clean = |text: &str| {
        let clean = replaced(text)?;
        lost.push(text.as_bytes().to_vec());
        Some(clean)
    };
    match value {
        Variant::String(text) => clean(text).map(Variant::String),
        Variant::ContentId(id) => clean(id.as_str()).map(|id| ContentId::from(id).into()),
        Variant::Content(content) => match content.value() {
            ContentType::Uri(uri) => clean(uri).map(|uri| Content::from_uri(uri).into()),
            _ => None,
        },
        Variant::Font(font) => {
            let family = clean(&font.family);
            let face = font.cached_face_id.as_deref().and_then(&mut clean);
            (family.is_some() || face.is_some()).then(|| {
                let mut font = font.clone();
                if let Some(family) = family {
                    font.family = family;
                }
                if face.is_some() {
                    font.cached_face_id = face;
                }
                Variant::Font(font)
            })
        }
        _ => None,
    }
}

struct Edit {
    name: Option<String>,
    properties: Vec<(Ustr, Variant)>,
}

pub(crate) fn clean(dom: &WeakDom) -> (Option<WeakDom>, Vec<SkippedProperty>) {
    let mut report = Vec::new();
    let mut edits = Vec::new();
    for instance in dom.descendants() {
        let mut note = |instance: &Instance, property: &str, stored: Vec<u8>| {
            report.push(SkippedProperty {
                referent: Some(instance.referent()),
                item_referent: None,
                class: instance.class.to_string(),
                property: property.to_owned(),
                type_name: XML_FORBIDDEN.to_owned(),
                stored,
            });
        };
        let mut edit = Edit {
            name: replaced(&instance.name),
            properties: Vec::new(),
        };
        if edit.name.is_some() {
            note(instance, "Name", instance.name.clone().into_bytes());
        }
        for (property, value) in &instance.properties {
            let mut lost = Vec::new();
            if let Some(value) = carried(value, &mut lost) {
                edit.properties.push((*property, value));
            }
            for stored in lost {
                note(instance, property, stored);
            }
        }
        if edit.name.is_some() || !edit.properties.is_empty() {
            edits.push((instance.referent(), edit));
        }
    }
    if edits.is_empty() {
        return (None, report);
    }
    let mut copy = WeakDom::new(clone_builder(dom, dom.root_ref()));
    for instance in dom.descendants() {
        let target = copy
            .get_by_ref_mut(instance.referent())
            .expect("cloned instance exists");
        target.properties = instance.properties.clone();
    }
    for (referent, edit) in edits {
        let target = copy
            .get_by_ref_mut(referent)
            .expect("cloned instance exists");
        if let Some(name) = edit.name {
            target.name = name;
        }
        target.properties.extend(edit.properties);
    }
    (Some(copy), report)
}
