use glam::{IVec3, Vec3};
use rook_dom::Dom;
use rook_terrain::{CHUNK_VOXELS, Grid, VOXEL_STUDS, chunks_to_mesh, mesh_chunk};

use super::workspace_terrain;
use crate::Physics;

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainChunk {
    chunk: IVec3,
    voxels: Grid,
}

#[derive(Clone, Copy, Debug)]
pub struct TerrainTriangle {
    pub material: &'static str,
    pub corners: [Vec3; 3],
}

impl TerrainChunk {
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
        if self.terrain.grid.is_empty() && saved.is_none_or(Grid::is_empty) {
            return Vec::new();
        }
        self.sync(dom);
        let size = CHUNK_VOXELS as f32 * VOXEL_STUDS;
        let grid = &self.terrain.grid;
        if grid.is_empty() {
            return Vec::new();
        }
        let first = (min / size).floor().as_ivec3();
        let last = (max / size).floor().as_ivec3();
        chunks_to_mesh(grid)
            .into_iter()
            .filter(|chunk| chunk.cmpge(first).all() && chunk.cmple(last).all())
            .map(|chunk| TerrainChunk {
                chunk,
                voxels: grid.around(chunk),
            })
            .collect()
    }
}
