use rbx_dom_weak::WeakDom;
use rbx_types::{Attributes, CFrame, Matrix3, Variant, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::chunks::{HEADER, Reader, chunks};
use crate::{LoadError, SaveError};

const CFRAME: u8 = 0x10;
const OPTIONAL_CFRAME: u8 = 0x1E;
const ROTATION: usize = 36;
const FIRST_MARKER: f32 = 2.0;

#[derive(Default)]
pub(crate) struct ExactRotations {
    marker: u32,
    rotations: Vec<Matrix3>,
}

impl ExactRotations {
    pub(crate) fn unused_in(dom: &WeakDom) -> Self {
        let used: FxHashSet<u32> = (dom.descendants())
            .flat_map(|instance| instance.properties.values())
            .filter_map(|value| match value {
                Variant::CFrame(value) | Variant::OptionalCFrame(Some(value)) => {
                    Some(value.orientation.x.x.to_bits())
                }
                _ => None,
            })
            .collect();
        let marker = (FIRST_MARKER.to_bits()..)
            .find(|bits| !used.contains(bits))
            .expect("a tree has fewer rotations than there are markers");
        Self {
            marker,
            rotations: Vec::new(),
        }
    }

    pub(crate) fn mark(&mut self, value: &CFrame) -> Option<CFrame> {
        if !loses_bits(&value.orientation) {
            return None;
        }
        let index = u32::try_from(self.rotations.len()).expect("rotation count fits the format");
        self.rotations.push(value.orientation);
        let zero = Vector3::new(0.0, 0.0, 0.0);
        let row = Vector3::new(f32::from_bits(self.marker), f32::from_bits(index), 0.0);
        Some(CFrame::new(value.position, Matrix3::new(row, zero, zero)))
    }

    pub(crate) fn restore(&self, saved: Vec<u8>) -> Result<Vec<u8>, SaveError> {
        if self.rotations.is_empty() {
            return Ok(saved);
        }
        self.rewrite(&saved)
            .map_err(|error| SaveError::Binary(error.to_string()))
    }

    fn rewrite(&self, saved: &[u8]) -> Result<Vec<u8>, LoadError> {
        let mut counts: FxHashMap<u32, u32> = FxHashMap::default();
        let mut out = Vec::with_capacity(saved.len() + self.rotations.len() * ROTATION);
        out.extend_from_slice(&saved[..HEADER]);
        for chunk in chunks(saved)? {
            if matches!(chunk.name, b"INST" | b"PROP") {
                let mut data = chunk.data()?;
                let mut reader = Reader::new(&data);
                let class = reader.u32()?;
                reader.string()?;
                let kind = reader.u8()?;
                if chunk.name == b"INST" {
                    counts.insert(class, reader.u32()?);
                } else if matches!(kind, CFRAME | OPTIONAL_CFRAME) {
                    if kind == OPTIONAL_CFRAME {
                        reader.u8()?;
                    }
                    let count = counts.get(&class).copied().unwrap_or_default();
                    let marked = self.marked(&mut reader, count)?;
                    if !marked.is_empty() {
                        for (at, rotation) in marked {
                            data[at..at + ROTATION].copy_from_slice(&stored(rotation));
                        }
                        write_compressed(&mut out, chunk.name, &data);
                        continue;
                    }
                }
            }
            out.extend_from_slice(chunk.stored);
        }
        Ok(out)
    }

    fn marked(
        &self,
        reader: &mut Reader<'_>,
        count: u32,
    ) -> Result<Vec<(usize, &Matrix3)>, LoadError> {
        let mut marked = Vec::new();
        for _ in 0..count {
            if reader.u8()? != 0 {
                continue;
            }
            let at = reader.at;
            let (marker, index) = (reader.u32()?, reader.u32()?);
            reader.take(ROTATION - 8)?;
            if marker == self.marker {
                let rotation = (self.rotations.get(index as usize))
                    .ok_or_else(|| LoadError::Binary("unknown rotation marker".to_owned()))?;
                marked.push((at, rotation));
            }
        }
        Ok(marked)
    }
}

pub(crate) fn exact_attributes(attributes: &Attributes) -> Result<Option<Vec<u8>>, String> {
    let lossy = |value: &Variant| match value {
        Variant::CFrame(value) if loses_bits(&value.orientation) => Some(*value),
        _ => None,
    };
    if !attributes.iter().any(|(_, value)| lossy(value).is_some()) {
        return Ok(None);
    }
    let count = u32::try_from(attributes.len()).map_err(|error| error.to_string())?;
    let mut out = count.to_le_bytes().to_vec();
    for (name, value) in attributes.iter() {
        let exact = lossy(value);
        let written = exact.map_or_else(
            || value.clone(),
            |value| {
                let zero = Vector3::new(0.0, 0.0, 0.0);
                Variant::CFrame(CFrame::new(value.position, Matrix3::new(zero, zero, zero)))
            },
        );
        let mut entry = Vec::new();
        (Attributes::new().with(name.as_str(), written))
            .to_writer(&mut entry)
            .map_err(|error| error.to_string())?;
        if let Some(value) = exact {
            let at = entry.len() - ROTATION;
            entry[at..].copy_from_slice(&stored(&value.orientation));
        }
        out.extend_from_slice(&entry[size_of::<u32>()..]);
    }
    Ok(Some(out))
}

fn loses_bits(rotation: &Matrix3) -> bool {
    (rotation.to_basic_rotation_id())
        .and_then(|id| Matrix3::from_basic_rotation_id(id).ok())
        .is_some_and(|basic| stored(&basic) != stored(rotation))
}

fn stored(rotation: &Matrix3) -> [u8; ROTATION] {
    let Matrix3 { x, y, z } = rotation;
    let mut out = [0; ROTATION];
    let components = [x.x, x.y, x.z, y.x, y.y, y.z, z.x, z.y, z.z];
    for (bytes, component) in out.as_chunks_mut::<4>().0.iter_mut().zip(components) {
        *bytes = component.to_le_bytes();
    }
    out
}

pub(crate) fn write_compressed(out: &mut Vec<u8>, name: &[u8], data: &[u8]) {
    let compressed = lz4_flex::block::compress(data);
    out.extend_from_slice(name);
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&compressed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_defaults_need_no_marker() {
        let database = rook_reflection::rbx_database();
        let mut checked = 0;
        for class in database.classes.values() {
            for (name, value) in &class.default_properties {
                if let Variant::CFrame(value) | Variant::OptionalCFrame(Some(value)) = value {
                    assert!(!loses_bits(&value.orientation), "{}.{name}", class.name);
                    assert!(value.orientation.x.x < FIRST_MARKER);
                    checked += 1;
                }
            }
        }
        assert!(checked > 0);
    }
}
