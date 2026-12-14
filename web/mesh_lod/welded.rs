//! Exact index reuse. The native tool decides the mapping. The renderer
//! checks every merge before compacting the three ordinary vertex streams.
use super::{Mesh, eligible};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

pub type Key = [u8; 32];

/// For a plain mesh box_point equals position and face is constant. Never
/// merge zero normals. Rook supplies those from the first incident triangle,
/// which can differ even when two source records have identical bytes.
pub fn vertex(m: &Mesh, i: usize) -> ([u32; 3], [u32; 3], [u32; 2]) {
    (
        m.positions[i].map(f32::to_bits),
        m.normals[i].map(f32::to_bits),
        m.uvs[i].map(f32::to_bits),
    )
}

/// The same mapping can be used after baking extra index ranges. Its key
/// covers the original vertex streams independently of the index lists.
pub fn fingerprint(mesh: &Mesh) -> Option<Key> {
    eligible::check(mesh, true).ok()?;
    let mut hash = blake3::Hasher::new();
    hash.update(b"rook-weld-v1");
    hash.update(bytemuck::cast_slice(&mesh.positions));
    hash.update(bytemuck::cast_slice(&mesh.normals));
    hash.update(bytemuck::cast_slice(&mesh.uvs));
    Some(hash.finalize().into())
}

pub fn needs_face_normal([x, y, z]: [f32; 3]) -> bool {
    x * x + y * y + z * z < 1e-10
}

#[derive(Default, Serialize, Deserialize)]
pub struct Bank(pub BTreeMap<Key, Vec<u16>>);

impl Bank {
    pub fn apply(&self, mesh: &mut Arc<Mesh>) -> Result<bool, &'static str> {
        let Some(map) = fingerprint(mesh).and_then(|key| self.0.get(&key)) else {
            return Ok(false);
        };
        if map.len() != mesh.positions.len() {
            return Err("wrong vertex map length");
        }
        // Representative indices increase, so in-place compaction cannot
        // clobber a later input. Keep even unreferenced points for bounds.
        let mut keep = Vec::with_capacity(map.len());
        for (i, &dst) in map.iter().enumerate() {
            let dst = usize::from(dst);
            if dst == keep.len() {
                keep.push(i);
            } else if dst > keep.len()
                || needs_face_normal(mesh.normals[i])
                || vertex(mesh, i) != vertex(mesh, keep[dst])
            {
                return Err("vertex map changes attributes");
            }
        }
        let m = Arc::make_mut(mesh);
        for (to, &from) in keep.iter().enumerate() {
            m.positions[to] = m.positions[from];
            m.normals[to] = m.normals[from];
            m.uvs[to] = m.uvs[from];
        }
        m.positions.truncate(keep.len());
        m.normals.truncate(keep.len());
        m.uvs.truncate(keep.len());
        for i in &mut m.indices {
            *i = u32::from(map[*i as usize]);
        }
        Ok(true)
    }
}
