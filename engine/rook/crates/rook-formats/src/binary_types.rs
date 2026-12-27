use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{BinaryString, Ref, Variant, VariantType};

use crate::chunks::{HEADER, Reader, chunks, write_chunk};
use crate::compiled::BYTECODE;
use crate::property_types::{
    CONTENT_MAP_CLASS, CONTENT_MAP_PROPERTY, INVALID_UTF8, is_content_map,
};
use crate::retype::canonical_type;
use crate::{LoadError, SaveError, SkippedProperty};

const STRING: u8 = 0x01;
const CONTENT_MAP: u8 = 0x23;
const OBSERVED_CONTENT_MAP: [u8; 9] = [2, 0, 0, 0, 0, 0, 0, 0, 0];
const OBSERVED_GRID_VERSION: [u8; 2] = [1, 5];

fn is_readable(type_id: u8) -> bool {
    matches!(type_id, 0x01..=0x0E | 0x10 | 0x12..=0x1C | 0x1E..=0x22)
}

pub(crate) fn is_observed_content_map(values: &[u8]) -> bool {
    values == OBSERVED_CONTENT_MAP
}

pub(crate) fn has_observed_grid_version(terrain: &Instance) -> bool {
    let Some(Variant::BinaryString(grid)) = terrain.properties.get(&"SmoothGrid".into()) else {
        return false;
    };
    let grid: &[u8] = grid.as_ref();
    grid.starts_with(&OBSERVED_GRID_VERSION)
}

pub(crate) fn only_terrain(dom: &WeakDom) -> Option<Ref> {
    let mut terrains = (dom.descendants())
        .filter(|instance| instance.class == CONTENT_MAP_CLASS)
        .map(Instance::referent);
    terrains.next().filter(|_| terrains.next().is_none())
}

pub(crate) fn read_skipped(
    bytes: &[u8],
    dom: &mut WeakDom,
) -> Result<Vec<SkippedProperty>, LoadError> {
    let mut classes: Vec<(u32, String, u32)> = Vec::new();
    let mut skipped = Vec::new();
    for chunk in chunks(bytes)? {
        if !matches!(chunk.name, b"INST" | b"PROP") {
            continue;
        }
        let data = chunk.data()?;
        let mut reader = Reader::new(&data);
        let class_id = reader.u32()?;
        let name = String::from_utf8_lossy(reader.string()?).into_owned();
        if chunk.name == b"INST" {
            reader.u8()?;
            classes.push((class_id, name, reader.u32()?));
            continue;
        }
        let Ok(type_id) = reader.u8() else {
            continue;
        };
        let Some((_, class, count)) = classes.iter().find(|(id, _, _)| *id == class_id) else {
            continue;
        };
        if type_id == STRING && is_text(class, &name) {
            let mut values = Reader::new(reader.rest());
            for _ in 0..*count {
                let Ok(value) = values.string() else {
                    break;
                };
                if std::str::from_utf8(value).is_err() {
                    skipped.push(SkippedProperty {
                        referent: None,
                        item_referent: None,
                        class: class.clone(),
                        property: name.clone(),
                        type_name: INVALID_UTF8.to_owned(),
                        stored: value.to_vec(),
                    });
                }
            }
            continue;
        }
        if is_readable(type_id) || type_id == BYTECODE {
            continue;
        }
        let values = reader.rest();
        if type_id == CONTENT_MAP
            && *count == 1
            && is_content_map(class, &name)
            && keep_content_map(dom, values)
        {
            continue;
        }
        skipped.push(SkippedProperty {
            referent: None,
            item_referent: None,
            class: class.clone(),
            property: name,
            type_name: format!("{type_id:#04x}"),
            stored: values.to_vec(),
        });
    }
    Ok(skipped)
}

pub(crate) fn is_text(class: &str, property: &str) -> bool {
    property == "Name"
        || canonical_type(rook_reflection::rbx_database(), class, property)
            == Some(VariantType::String)
}

fn keep_content_map(dom: &mut WeakDom, values: &[u8]) -> bool {
    let Some(terrain) = only_terrain(dom).and_then(|terrain| dom.get_by_ref_mut(terrain)) else {
        return false;
    };
    let property = CONTENT_MAP_PROPERTY.into();
    if terrain.properties.contains_key(&property) {
        return false;
    }
    let value = Variant::BinaryString(BinaryString::from(values.to_vec()));
    terrain.properties.insert(property, value);
    true
}

pub(crate) fn write_observed_content_map(saved: &[u8]) -> Result<Vec<u8>, SaveError> {
    let failed = |error: LoadError| SaveError::Binary(error.to_string());
    let mut out = Vec::with_capacity(saved.len() + 64);
    out.extend_from_slice(&saved[..HEADER]);
    let mut terrain = None;
    let mut written = false;
    for chunk in chunks(saved).map_err(failed)? {
        if chunk.name == b"INST" {
            let data = chunk.data().map_err(failed)?;
            let mut reader = Reader::new(&data);
            let class_id = reader.u32().map_err(failed)?;
            if reader.string().map_err(failed)? == CONTENT_MAP_CLASS.as_bytes() {
                terrain = Some(class_id);
            }
        }
        if chunk.name == b"PRNT"
            && let Some(class_id) = terrain
        {
            let mut data = class_id.to_le_bytes().to_vec();
            data.extend_from_slice(&(CONTENT_MAP_PROPERTY.len() as u32).to_le_bytes());
            data.extend_from_slice(CONTENT_MAP_PROPERTY.as_bytes());
            data.push(CONTENT_MAP);
            data.extend_from_slice(&OBSERVED_CONTENT_MAP);
            write_chunk(&mut out, b"PROP", &data);
            written = true;
        }
        out.extend_from_slice(chunk.stored);
    }
    if written {
        Ok(out)
    } else {
        Err(SaveError::Binary(format!(
            "{CONTENT_MAP_CLASS}.{CONTENT_MAP_PROPERTY} has no class chunk to belong to"
        )))
    }
}

#[cfg(test)]
mod tests {
    use rbx_dom_weak::InstanceBuilder;

    use super::*;

    #[test]
    fn readable_type_ids_match_the_decoder() {
        let folder = InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Folder"));
        let saved = crate::save(&WeakDom::new(folder), crate::Format::Binary).unwrap();
        for type_id in 0..=u8::MAX {
            let mut bytes = saved[..HEADER].to_vec();
            for chunk in chunks(&saved).unwrap() {
                if chunk.name == b"PRNT" {
                    let mut data = 0u32.to_le_bytes().to_vec();
                    data.extend_from_slice(&6u32.to_le_bytes());
                    data.extend_from_slice(b"Future");
                    data.push(type_id);
                    write_chunk(&mut bytes, b"PROP", &data);
                }
                bytes.extend_from_slice(chunk.stored);
            }
            let ignored = rbx_binary::from_reader(bytes.as_slice()).is_ok_and(|dom| {
                let folder = dom.get_by_ref(dom.root().children()[0]).unwrap();
                !folder.properties.contains_key(&"Future".into())
            });
            assert_eq!(!ignored, is_readable(type_id), "{type_id:#04x}");
        }
    }
}
