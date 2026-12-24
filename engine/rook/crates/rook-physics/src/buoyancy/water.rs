use glam::{IVec3, Vec3};
use rook_terrain::{CHUNK_VOXELS, Grid, TerrainMaterial, VOXEL_STUDS, Voxel, chunk_of};
use rustc_hash::FxHashMap;

use crate::shape::terrain::Terrain;

const MOST_VOXELS: i32 = 1024;

#[derive(Default)]
pub(crate) struct Wet {
    chunks: FxHashMap<IVec3, bool>,
}

impl Wet {
    pub(crate) fn forget(&mut self, chunk: IVec3) {
        self.chunks.remove(&chunk);
    }

    fn any(&mut self, grid: &Grid, first: IVec3, last: IVec3) -> bool {
        let (c0, _) = chunk_of(first);
        let (c1, _) = chunk_of(last);
        (c0.y..=c1.y).any(|y| {
            let c = IVec3::new(c0.x, y, c0.z);
            *self.chunks.entry(c).or_insert_with(|| holds_water(grid, c))
        })
    }
}

fn holds_water(grid: &Grid, chunk: IVec3) -> bool {
    if let Some(voxel) = grid.uniform(chunk) {
        return voxel.is_wet();
    }
    let mut voxels = Vec::new();
    grid.read_block(
        chunk * CHUNK_VOXELS,
        IVec3::splat(CHUNK_VOXELS),
        &mut voxels,
    );
    voxels.iter().any(|v| v.is_wet())
}

fn water_fill(voxel: Voxel) -> f32 {
    match voxel.material {
        TerrainMaterial::Water => voxel.fill(),
        _ if voxel.is_wet() => voxel.water_fill(),
        _ => 0.0,
    }
}

impl Terrain {
    pub(super) fn water_levels(
        &mut self,
        middle: Vec3,
        low: f32,
        high: f32,
        levels: &mut Vec<(f32, f32)>,
    ) -> bool {
        levels.clear();
        if !middle.is_finite() || !low.is_finite() || !high.is_finite() {
            return false;
        }
        let mut first = (middle / VOXEL_STUDS).floor().as_ivec3();
        first.y = (low / VOXEL_STUDS).floor() as i32;
        let mut last = first;
        last.y = (high / VOXEL_STUDS)
            .floor()
            .min((first.y + MOST_VOXELS) as f32) as i32;
        if !self.wet.any(&self.grid, first, last) {
            return false;
        }
        for y in first.y..=last.y {
            let fill = water_fill(self.grid.voxel(IVec3::new(first.x, y, first.z)));
            if fill <= 0.0 {
                continue;
            }
            let bottom = y as f32 * VOXEL_STUDS;
            let top = bottom + fill * VOXEL_STUDS;
            match levels.last_mut() {
                Some(level) if level.1 == bottom => level.1 = top,
                _ => levels.push((bottom, top)),
            }
        }
        !levels.is_empty()
    }
}
