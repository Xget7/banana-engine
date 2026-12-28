use rbx_dom_weak::{Instance, Ustr, WeakDom};
use rbx_types::{Ref, Variant};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::attribute_refs::file_referents;
use crate::binary_types::is_text;
use crate::chunks::{HEADER, Reader, chunks};
use crate::transforms::write_compressed;
use crate::{INVALID_UTF8, LoadError, SkippedProperty};

const STRING: u8 = 0x01;

type Replacement<'a> = dyn FnMut(Ref, &str, &str, &[u8]) -> Option<Vec<u8>> + 'a;

fn walk(bytes: &[u8], dom: &WeakDom, visit: &mut Replacement<'_>) -> Result<Vec<u8>, LoadError> {
    let referents = file_referents(bytes, dom)?;
    let mut classes: FxHashMap<u32, (String, Vec<i32>)> = FxHashMap::default();
    let mut out = bytes[..HEADER].to_vec();
    for chunk in chunks(bytes)? {
        if matches!(chunk.name, b"INST" | b"PROP") {
            let data = chunk.data()?;
            let mut reader = Reader::new(&data);
            let class_id = reader.u32()?;
            let name = String::from_utf8_lossy(reader.string()?).into_owned();
            if chunk.name == b"INST" {
                reader.u8()?;
                let count = reader.u32()? as usize;
                classes.insert(class_id, (name, reader.referents(count)?));
            } else if matches!(reader.u8(), Ok(STRING))
                && let Some((class, ids)) = classes.get(&class_id)
                && is_text(class, &name)
            {
                let mut rewritten = data[..reader.at].to_vec();
                let mut changed = false;
                for id in ids {
                    let Ok(stored) = reader.string() else {
                        break;
                    };
                    let replacement = (referents.get(id))
                        .and_then(|&referent| visit(referent, class, &name, stored));
                    changed |= replacement.is_some();
                    let value = replacement.as_deref().unwrap_or(stored);
                    rewritten.extend_from_slice(&(value.len() as u32).to_le_bytes());
                    rewritten.extend_from_slice(value);
                }
                if changed {
                    write_compressed(&mut out, chunk.name, &rewritten);
                    continue;
                }
            }
        }
        out.extend_from_slice(chunk.stored);
    }
    Ok(out)
}

pub(crate) fn read(bytes: &[u8], dom: &WeakDom) -> Result<Vec<SkippedProperty>, LoadError> {
    let mut found = Vec::new();
    walk(bytes, dom, &mut |referent, class, property, stored| {
        if std::str::from_utf8(stored).is_err() {
            found.push(SkippedProperty {
                referent: Some(referent),
                item_referent: None,
                type_name: INVALID_UTF8.to_owned(),
                class: class.to_owned(),
                property: property.to_owned(),
                stored: stored.to_vec(),
            });
        }
        None
    })?;
    Ok(found)
}

fn still_replaced(instance: &Instance, text: &SkippedProperty) -> bool {
    let current = match text.property.as_str() {
        "Name" => Some(instance.name.as_str()),
        property => match instance.properties.get(&Ustr::from(property)) {
            Some(Variant::String(current)) => Some(current.as_str()),
            _ => None,
        },
    };
    current.is_none_or(|current| current == String::from_utf8_lossy(&text.stored))
}

pub(crate) fn held(dom: &WeakDom, skipped: &[SkippedProperty]) -> Vec<SkippedProperty> {
    (skipped.iter())
        .filter(|text| text.type_name == INVALID_UTF8)
        .filter(|text| {
            (text.referent.and_then(|referent| dom.get_by_ref(referent)))
                .is_some_and(|instance| still_replaced(instance, text))
        })
        .cloned()
        .collect()
}

pub(crate) fn restore(
    saved: &[u8],
    dom: &WeakDom,
    held: &mut Vec<SkippedProperty>,
) -> Result<Vec<u8>, LoadError> {
    let wanted: FxHashMap<(Ref, &str), &[u8]> = (held.iter())
        .filter_map(|text| {
            let key = (text.referent?, text.property.as_str());
            Some((key, text.stored.as_slice()))
        })
        .collect();
    let mut restored = FxHashSet::default();
    let bytes = walk(saved, dom, &mut |referent, _, property, value| {
        let &stored = wanted.get(&(referent, property))?;
        (value == String::from_utf8_lossy(stored).as_bytes()).then(|| {
            restored.insert((referent, property.to_owned()));
            stored.to_vec()
        })
    })?;
    held.retain(|text| {
        (text.referent)
            .is_none_or(|referent| !restored.contains(&(referent, text.property.clone())))
    });
    Ok(bytes)
}
