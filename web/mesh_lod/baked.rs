//! A sidecar stores only the additional index ranges. Both the native baker
//! and the wasm renderer verify them against the same full-detail geometry.
use super::{Mesh, eligible};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

pub type Key = [u8; 32];

pub fn fingerprint(mesh: &Mesh) -> Option<Key> {
    if eligible::check(mesh, false).is_err() || mesh.indices.len() > 3_000_000 {
        return None;
    }
    let mut hash = blake3::Hasher::new();
    hash.update(b"rook-mesh-lods-v1");
    hash.update(&(mesh.positions.len() as u32).to_le_bytes());
    hash.update(bytemuck::cast_slice(&mesh.positions));
    hash.update(bytemuck::cast_slice(&mesh.normals));
    hash.update(bytemuck::cast_slice(&mesh.uvs));
    hash.update(bytemuck::cast_slice(&mesh.indices));
    Some(hash.finalize().into())
}

#[derive(Serialize, Deserialize)]
pub struct Tail {
    pub starts: Vec<u32>,
    pub high_quality: u8,
    pub indices: Vec<u32>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Bank(pub BTreeMap<Key, Tail>);

impl Bank {
    pub fn apply(&self, mesh: &mut Arc<Mesh>) -> Result<bool, &'static str> {
        let Some(tail) = fingerprint(mesh).and_then(|key| self.0.get(&key)) else {
            return Ok(false);
        };
        let count = mesh.indices.len();
        if tail.starts.first().copied() != Some(count as u32)
            || tail.starts.len() > 3
            || !(2..=(1 + tail.starts.len()).min(3) as u8).contains(&tail.high_quality)
            || tail.indices.len() > count * 3
            || tail
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.positions.len())
        {
            return Err("invalid baked mesh indices");
        }
        let mut previous = count;
        let mut start = count;
        for end in tail
            .starts
            .iter()
            .skip(1)
            .map(|&n| n as usize)
            .chain([count + tail.indices.len()])
        {
            let size = end.saturating_sub(start);
            if size == 0 || !size.is_multiple_of(3) || size > previous * 9 / 10 {
                return Err("invalid baked mesh level");
            }
            previous = size;
            start = end;
        }
        let dst = Arc::make_mut(mesh);
        dst.indices.extend_from_slice(&tail.indices);
        dst.levels.starts.clone_from(&tail.starts);
        dst.levels.high_quality = tail.high_quality;
        Ok(true)
    }
}
