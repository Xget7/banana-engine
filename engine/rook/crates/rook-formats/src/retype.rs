//! Binary files that store a property as a type the reflection database
//! no longer gives it. `rbx_binary` rejects the whole file then; Studio
//! converts. Text objects' `TextSize` was saved as an Int32 in files from
//! about 2016 and is a Float32 now. This rewrites such properties' chunks
//! as the database's type, so the file can be decoded again.

use rbx_dom_weak::{Instance, Ustr, WeakDom};
use rbx_reflection::{DataType, PropertyKind, ReflectionDatabase};
use rbx_types::{Color3uint8, Ref, Variant, VariantType};
use rustc_hash::FxHashMap;

use crate::LoadError;
use crate::chunks::{HEADER, Reader, chunks, interleave, interleaved, unzigzag, write_chunk};

/// The binary file's property type ids for what can be converted.
const INT32: u8 = 0x03;
const FLOAT32: u8 = 0x04;
const VECTOR3INT16: u8 = 0x14;
const COLOR3UINT8: u8 = 0x1a;

pub(crate) struct Retyped {
    pub(crate) bytes: Vec<u8>,
    colors: FxHashMap<Ustr, Vec<Ustr>>,
}

impl Retyped {
    pub(crate) fn restore(&self, dom: &mut WeakDom) {
        let refs: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
        for referent in refs {
            let Some(instance) = dom.get_by_ref_mut(referent) else {
                continue;
            };
            for name in self.colors.get(&instance.class).into_iter().flatten() {
                if let Some(value) = instance.properties.get_mut(name)
                    && let Variant::Vector3int16(v) = *value
                {
                    let color = Color3uint8::new(v.x as u8, v.y as u8, v.z as u8);
                    *value = Variant::Color3uint8(color);
                }
            }
        }
    }
}

/// `bytes` with each property stored as a type it converts from rewritten
/// as the database's type, or `None` when there's none.
pub(crate) fn retype(bytes: &[u8], db: &ReflectionDatabase) -> Result<Option<Retyped>, LoadError> {
    let mut out = bytes[..HEADER].to_vec();
    let mut classes: Vec<(u32, String)> = Vec::new();
    let mut changed = false;
    let mut colors: FxHashMap<Ustr, Vec<Ustr>> = FxHashMap::default();
    for chunk in chunks(bytes)? {
        if !matches!(chunk.name, b"INST" | b"PROP") {
            out.extend_from_slice(chunk.stored);
            continue;
        }
        let data = chunk.data()?;
        let mut r = Reader::new(&data);
        let class = r.u32()?;
        let name = String::from_utf8_lossy(r.string()?).into_owned();
        if chunk.name == b"INST" {
            classes.push((class, name));
            out.extend_from_slice(chunk.stored);
            continue;
        }
        let stored = r.u8()?;
        let class_name = classes.iter().find(|(c, _)| *c == class).map(|(_, n)| n);
        let wanted = class_name.and_then(|c| canonical_type(db, c, &name));
        let values = r.rest();
        match (stored, wanted) {
            (COLOR3UINT8, None) if values.len().is_multiple_of(3) => {
                if let Some(class_name) = class_name {
                    let names = colors.entry(class_name.as_str().into()).or_default();
                    names.push(name.as_str().into());
                }
                let mut prop = data[..data.len() - values.len() - 1].to_vec();
                prop.push(VECTOR3INT16);
                let count = values.len() / 3;
                for i in 0..count {
                    for plane in 0..3 {
                        let byte = values[plane * count + i];
                        prop.extend_from_slice(&i16::from(byte).to_le_bytes());
                    }
                }
                write_chunk(&mut out, b"PROP", &prop);
                changed = true;
            }
            (INT32, Some(VariantType::Float32)) => {
                let floats: Vec<u32> = interleaved(values)
                    .map(|v| (unzigzag(v) as f32).to_bits().rotate_left(1))
                    .collect();
                let mut rewritten = data[..r.at - values.len() - 1].to_vec();
                rewritten.push(FLOAT32);
                rewritten.extend_from_slice(&interleave(&floats));
                write_chunk(&mut out, b"PROP", &rewritten);
                changed = true;
            }
            _ => out.extend_from_slice(chunk.stored),
        }
    }
    Ok(changed.then_some(Retyped { bytes: out, colors }))
}

/// The type `class` (or a class it inherits from) gives `property`.
pub(crate) fn canonical_type(
    db: &ReflectionDatabase,
    class: &str,
    property: &str,
) -> Option<VariantType> {
    let descriptor = db.classes.get(class)?;
    let (owner, found) = db
        .superclasses_iter(descriptor)
        .find_map(|c| Some((c, c.properties.get(property)?)))?;
    let canonical = match found.kind {
        PropertyKind::Alias { alias_for } => owner.properties.get(alias_for)?,
        _ => found,
    };
    Some(match canonical.data_type {
        DataType::Value(ty) => ty,
        _ => VariantType::Enum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::write_chunk;

    /// A file holding one TextLabel whose `TextSize` is stored as the
    /// Int32 `size`.
    fn file_with_int_text_size(size: i32) -> Vec<u8> {
        let mut out = b"<roblox!\x89\xff\x0d\x0a\x1a\x0a\0\0".to_vec();
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&[0; 8]);
        let string = |out: &mut Vec<u8>, s: &[u8]| {
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s);
        };
        let mut inst = 0u32.to_le_bytes().to_vec();
        string(&mut inst, b"TextLabel");
        inst.push(0);
        inst.extend_from_slice(&1u32.to_le_bytes());
        inst.extend_from_slice(&interleave(&[0]));
        write_chunk(&mut out, b"INST", &inst);
        let mut prop = 0u32.to_le_bytes().to_vec();
        string(&mut prop, b"TextSize");
        prop.push(INT32);
        let zigzag = ((size << 1) ^ (size >> 31)) as u32;
        prop.extend_from_slice(&interleave(&[zigzag]));
        write_chunk(&mut out, b"PROP", &prop);
        let mut prnt = vec![0];
        prnt.extend_from_slice(&1u32.to_le_bytes());
        prnt.extend_from_slice(&interleave(&[0]));
        prnt.extend_from_slice(&interleave(&[1]));
        write_chunk(&mut out, b"PRNT", &prnt);
        write_chunk(&mut out, b"END\0", b"</roblox>");
        out
    }

    #[test]
    fn int_text_size_loads_as_float() {
        let loaded = crate::load(&file_with_int_text_size(24)).unwrap();
        let label = loaded.dom.root().children()[0];
        let label = loaded.dom.get_by_ref(label).unwrap();
        assert_eq!(
            label.properties.get(&"TextSize".into()),
            Some(&rbx_types::Variant::Float32(24.0))
        );
    }

    #[test]
    fn newer_color3uint8_properties_keep_their_type_and_bytes() {
        use rbx_dom_weak::{InstanceBuilder, WeakDom};
        use rbx_types::{Color3uint8, Variant};

        let colored = |class: &str, r: u8| {
            InstanceBuilder::new(class).with_property("Tint", Color3uint8::new(r, r + 1, r + 2))
        };
        let dom = WeakDom::new(
            InstanceBuilder::new("DataModel")
                .with_child(colored("Part", 10).with_property("Color", Color3uint8::new(1, 2, 3)))
                .with_child(colored("Part", 20))
                .with_child(colored("FutureGadget", 30))
                .with_child(colored("FutureGadget", 40)),
        );
        let wire = |bytes: &[u8], name: &str| {
            let mut found: Vec<Vec<u8>> = chunks(bytes)
                .unwrap()
                .iter()
                .filter(|c| c.name == b"PROP")
                .filter_map(|c| {
                    let data = c.data().unwrap();
                    let mut r = Reader::new(&data);
                    r.u32().unwrap();
                    (r.string().unwrap() == name.as_bytes()).then(|| r.rest().to_vec())
                })
                .collect();
            found.sort();
            found
        };
        let expected = vec![
            vec![0x1a, 10, 20, 11, 21, 12, 22],
            vec![0x1a, 30, 40, 31, 41, 32, 42],
        ];
        let first = crate::save(&dom, crate::Format::Binary).unwrap();
        assert_eq!(wire(&first, "Tint"), expected);

        let loaded = crate::load(&first).unwrap();
        let direct = crate::save(&loaded.dom, crate::Format::Binary).unwrap();
        let mut runtime = rook_dom::Dom::new();
        let root = runtime.root();
        let tops = crate::copy_into_dom(&loaded.dom, &mut runtime, root).top;
        let runtime =
            crate::save(&crate::from_dom(&runtime, &tops), crate::Format::Binary).unwrap();

        for bytes in [direct, runtime] {
            assert_eq!(wire(&bytes, "Tint"), expected);
            assert_eq!(
                wire(&bytes, "Color3uint8"),
                [vec![0x1a, 1, 163, 2, 162, 3, 165]]
            );
            let again = crate::load(&bytes).unwrap();
            let tints: Vec<_> = again
                .dom
                .descendants()
                .filter_map(|i| i.properties.get(&"Tint".into()))
                .cloned()
                .collect();
            assert_eq!(
                tints,
                [10, 20, 30, 40].map(|r| Variant::Color3uint8(Color3uint8::new(r, r + 1, r + 2)))
            );
        }
    }
}
