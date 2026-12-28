use rbx_dom_weak::{Instance, Ustr, WeakDom};
use rbx_types::{Attributes, Ref, Variant};
use rustc_hash::FxHashMap;

use crate::chunks::{Reader, chunks};
use crate::property_types::UNREADABLE_ATTRIBUTES;
use crate::transforms::exact_attributes;
use crate::{LoadError, SkippedProperty};

const REFERENCE: u8 = 0x25;
const NO_TARGET: i32 = -1;

struct Decoded {
    attributes: Attributes,
    references: Vec<(String, i32)>,
}

fn take<'a>(bytes: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (head, tail) = bytes.split_at_checked(len)?;
    *bytes = tail;
    Some(head)
}

fn take_u32(bytes: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?))
}

fn take_string<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = take_u32(bytes)?;
    take(bytes, len as usize)
}

fn skip_value(bytes: &mut &[u8], type_id: u8) -> Option<()> {
    let fixed = match type_id {
        0x02 => return take_string(bytes).map(drop),
        0x03 => 1,
        0x04 | 0x05 | 0x0E => 4,
        0x06 | 0x09 | 0x10 | 0x1B => 8,
        0x0F | 0x11 => 12,
        0x0A | 0x1C => 16,
        0x14 => {
            take(bytes, 12)?;
            if take(bytes, 1)? == [0] { 36 } else { 0 }
        }
        0x15 => {
            take_string(bytes)?;
            4
        }
        0x17 => (take_u32(bytes)? as usize).checked_mul(12)?,
        0x19 => (take_u32(bytes)? as usize).checked_mul(20)?,
        0x21 => {
            take(bytes, 3)?;
            take_string(bytes)?;
            take_string(bytes)?;
            0
        }
        _ => return None,
    };
    take(bytes, fixed).map(drop)
}

fn decode(blob: &[u8]) -> Option<Decoded> {
    let mut rest = blob;
    let count = take_u32(&mut rest)?;
    let mut plain = Vec::new();
    let mut plain_count = 0u32;
    let mut references = Vec::new();
    for _ in 0..count {
        let start = rest;
        let name = take_string(&mut rest)?;
        let type_id = take(&mut rest, 1)?[0];
        if type_id == REFERENCE {
            let target = take_u32(&mut rest)?.cast_signed();
            references.push((std::str::from_utf8(name).ok()?.to_owned(), target));
        } else {
            skip_value(&mut rest, type_id)?;
            plain.extend_from_slice(&start[..start.len() - rest.len()]);
            plain_count += 1;
        }
    }
    if !rest.is_empty() {
        return None;
    }
    let mut buffer = plain_count.to_le_bytes().to_vec();
    buffer.append(&mut plain);
    Some(Decoded {
        attributes: Attributes::from_reader(buffer.as_slice()).ok()?,
        references,
    })
}

pub(crate) fn encode(
    attributes: &Attributes,
    referents: &FxHashMap<Ref, i32>,
) -> Result<Vec<u8>, String> {
    let count = u32::try_from(attributes.len()).map_err(|error| error.to_string())?;
    let mut out = count.to_le_bytes().to_vec();
    for (name, value) in attributes.iter() {
        if let Variant::Ref(target) = value {
            let len = u32::try_from(name.len()).map_err(|error| error.to_string())?;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.push(REFERENCE);
            let target = referents.get(target).copied().unwrap_or(NO_TARGET);
            out.extend_from_slice(&target.to_le_bytes());
            continue;
        }
        let single = Attributes::new().with(name.as_str(), value.clone());
        let entry = if let Some(exact) = exact_attributes(&single)? {
            exact
        } else {
            let mut entry = Vec::new();
            (single.to_writer(&mut entry)).map_err(|error| error.to_string())?;
            entry
        };
        out.extend_from_slice(&entry[size_of::<u32>()..]);
    }
    Ok(out)
}

pub(crate) fn binary_referents(dom: &WeakDom) -> FxHashMap<Ref, i32> {
    fn visit(dom: &WeakDom, referent: Ref, out: &mut FxHashMap<Ref, i32>) {
        let Some(instance) = dom.get_by_ref(referent) else {
            return;
        };
        for &child in instance.children() {
            visit(dom, child, out);
        }
        let next = i32::try_from(out.len()).unwrap_or(NO_TARGET);
        out.insert(referent, next);
    }
    let mut out = FxHashMap::default();
    for &root in dom.root().children() {
        visit(dom, root, &mut out);
    }
    out
}

pub(crate) fn file_referents(
    bytes: &[u8],
    dom: &WeakDom,
) -> Result<FxHashMap<i32, Ref>, LoadError> {
    let mut children: FxHashMap<i32, Vec<i32>> = FxHashMap::default();
    for chunk in chunks(bytes)? {
        if chunk.name != b"PRNT" {
            continue;
        }
        let data = chunk.data()?;
        let mut reader = Reader::new(&data);
        reader.u8()?;
        let count = reader.u32()? as usize;
        let subjects = reader.referents(count)?;
        let parents = reader.referents(count)?;
        for (subject, parent) in subjects.into_iter().zip(parents) {
            children.entry(parent).or_default().push(subject);
        }
    }
    let mut out = FxHashMap::default();
    let mut pending = vec![(NO_TARGET, dom.root_ref())];
    while let Some((id, referent)) = pending.pop() {
        let Some(instance) = dom.get_by_ref(referent) else {
            continue;
        };
        for (&child_id, &child) in (children.remove(&id).iter().flatten()).zip(instance.children())
        {
            out.insert(child_id, child);
            pending.push((child_id, child));
        }
    }
    Ok(out)
}

pub(crate) fn restore(
    bytes: Option<&[u8]>,
    dom: &mut WeakDom,
    skipped: &mut Vec<SkippedProperty>,
) -> Result<(), LoadError> {
    let keys: [Ustr; 2] = ["Attributes".into(), "AttributesSerialize".into()];
    let opaque: Vec<(Ref, Ustr)> = (dom.descendants())
        .filter_map(|instance: &Instance| {
            let key = keys.iter().find(|key| {
                matches!(instance.properties.get(key), Some(Variant::BinaryString(_)))
            })?;
            Some((instance.referent(), *key))
        })
        .collect();
    if opaque.is_empty() {
        return Ok(());
    }
    let referents = bytes.map(|bytes| file_referents(bytes, dom)).transpose()?;
    for (referent, key) in opaque {
        let Some(instance) = dom.get_by_ref_mut(referent) else {
            continue;
        };
        let class = instance.class.to_string();
        let Some(Variant::BinaryString(blob)) = instance.properties.get(&key) else {
            continue;
        };
        let stored: &[u8] = blob.as_ref();
        let report = |property: String, type_name: &str, stored: Vec<u8>| SkippedProperty {
            referent: None,
            item_referent: None,
            class: class.clone(),
            property,
            type_name: type_name.to_owned(),
            stored,
        };
        let Some(mut decoded) = decode(stored) else {
            if !stored.is_empty() {
                skipped.push(report(
                    "Attributes".to_owned(),
                    UNREADABLE_ATTRIBUTES,
                    stored.to_vec(),
                ));
            }
            continue;
        };
        for (name, target) in decoded.references {
            let resolved = referents.as_ref().and_then(|referents| {
                if target == NO_TARGET {
                    Some(Ref::none())
                } else {
                    referents.get(&target).copied()
                }
            });
            match resolved {
                Some(target) => {
                    decoded.attributes.insert(name, Variant::Ref(target));
                }
                None => skipped.push(report(
                    format!("Attributes.{name}"),
                    "0x25",
                    target.to_le_bytes().to_vec(),
                )),
            }
        }
        instance.properties.remove(&key);
        (instance.properties).insert("Attributes".into(), Variant::Attributes(decoded.attributes));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blob_that_is_not_whole_is_not_read() {
        let blob = b"\x02\0\0\0\x04\0\0\0MRef\x25\x02\0\0\0\x01\0\0\0N\x06\0\0\0\0\0\x90\x79\x40";
        assert!(decode(blob).is_some());
        for length in 0..blob.len() {
            assert!(decode(&blob[..length]).is_none(), "{length}");
        }
        for invalid in [
            &b"\xff\xff\xff\xff"[..],
            &b"\x01\0\0\0\xff\xff\xff\xffA"[..],
            &b"\x01\0\0\0\x01\0\0\0A\x19\xff\xff\xff\xff"[..],
            &b"\x01\0\0\0\x01\0\0\0A\x7f\0\0\0\0"[..],
        ] {
            assert!(decode(invalid).is_none(), "{invalid:?}");
        }
    }
}
