use glam::{IVec3, Vec2, Vec3, Vec3Swizzles};
use rook_dom::Dom;
use rook_terrain::{CHUNK_VOXELS, Grid, VOXEL_STUDS, chunks_to_mesh, mesh_chunk};

use super::workspace_terrain;
use crate::Physics;

#[derive(Clone, Debug)]
pub struct TerrainChunk {
    chunk: IVec3,
    revision: u64,
    voxels: Grid,
}

impl PartialEq for TerrainChunk {
    fn eq(&self, other: &Self) -> bool {
        (self.chunk, self.revision) == (other.chunk, other.revision)
    }
}

const SPAN: f32 = CHUNK_VOXELS as f32 * VOXEL_STUDS;
const OVERHANG: f32 = 2.0 * VOXEL_STUDS;

pub fn map_terrain<T: Send>(
    chunks: &[&TerrainChunk],
    read: impl Fn(&TerrainChunk) -> T + Sync,
) -> Vec<T> {
    if chunks.is_empty() {
        return Vec::new();
    }
    rook_platform::get()
        .workers
        .map(chunks, |&chunk| read(chunk))
}

#[derive(Clone, Copy, Debug)]
pub struct TerrainTriangle {
    pub material: &'static str,
    pub corners: [Vec3; 3],
}

impl TerrainChunk {
    pub fn reaches(&self, min: Vec2, max: Vec2) -> bool {
        let low = self.chunk.as_vec3().xz() * SPAN;
        (low - OVERHANG).cmple(max).all() && (low + SPAN + OVERHANG).cmpge(min).all()
    }

    pub fn triangles(&self) -> Vec<TerrainTriangle> {
        let mesh = mesh_chunk(&self.voxels, self.chunk);
        let origin = mesh.origin();
        mesh.surfaces
            .iter()
            .flat_map(|surface| {
                let at = move |i: u32| origin + Vec3::from(surface.positions[i as usize]);
                surface
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(move |corners| TerrainTriangle {
                        material: surface.material.name(),
                        corners: corners.map(at),
                    })
            })
            .collect()
    }
}

impl Physics {
    pub fn terrain_chunks(&mut self, dom: &mut Dom, min: Vec3, max: Vec3) -> Vec<TerrainChunk> {
        let saved = workspace_terrain(dom).and_then(|(_, voxels)| voxels);
        let stored = |grid: &Grid| grid.chunks().next().is_some();
        if !stored(&self.terrain.grid) && !saved.is_some_and(stored) {
            return Vec::new();
        }
        self.sync(dom);
        let grid = &self.terrain.grid;
        let first = (min / SPAN).floor().as_ivec3();
        let last = (max / SPAN).floor().as_ivec3();
        chunks_to_mesh(grid)
            .into_iter()
            .filter(|chunk| chunk.cmpge(first).all() && chunk.cmple(last).all())
            .map(|chunk| TerrainChunk {
                chunk,
                revision: self.terrain.revision_of(chunk),
                voxels: grid.around(chunk),
            })
            .collect()
    }
}
