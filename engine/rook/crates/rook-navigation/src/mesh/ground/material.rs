use glam::IVec2;
use rook_terrain::{TerrainMaterial, VOXEL_STUDS};
use rustc_hash::FxHashSet;

use super::super::{TILE, corner_cells};
use super::{Rastering, WATER, faces};

const SIDE: i32 = VOXEL_STUDS as i32;

fn dominant(mut names: [u8; 4], rank: &[usize]) -> u8 {
    names.sort_unstable_by_key(|&name| rank[usize::from(name)]);
    let [a, b, c, d] = names;
    if b == c {
        b
    } else if c == d && a != b {
        c
    } else {
        a
    }
}

impl Rastering {
    fn vertex(&self, at: IVec2, height: f32, rank: &[usize]) -> Option<u8> {
        let mut names = [0; 4];
        for (cell, name) in corner_cells(at).zip(&mut names) {
            if !self.floor.get(cell) || self.heights.get(cell) != height {
                return None;
            }
            *name = self.materials.get(cell);
            let material = self.names[usize::from(*name)];
            if material == WATER
                || !faces(&self.sheets, cell)
                    .any(|face| face.up && face.height == height && face.material == material)
            {
                return None;
            }
        }
        Some(dominant(names, rank))
    }

    pub(super) fn paint(&mut self) -> FxHashSet<IVec2> {
        let mut tiles = FxHashSet::default();
        if self.names.len() < 2 || self.key.chunks.is_empty() {
            return tiles;
        }
        let rank: Vec<_> = self
            .names
            .iter()
            .map(|&name| {
                TerrainMaterial::ALL
                    .iter()
                    .position(|m| m.name() == name)
                    .unwrap_or(usize::MAX)
            })
            .collect();
        let window = self.key.window;
        let mut painted = None;
        for z in (window.lo.y..window.hi.y).step_by(SIDE as usize) {
            for x in (window.lo.x..window.hi.x).step_by(SIDE as usize) {
                let low = IVec2::new(x, z);
                if !self.floor.get(low) {
                    continue;
                }
                let height = self.heights.get(low);
                let corners = [
                    low,
                    low + IVec2::Y * SIDE,
                    low + SIDE,
                    low + IVec2::X * SIDE,
                ];
                let [Some(a), Some(b), Some(c), Some(d)] =
                    corners.map(|at| self.vertex(at, height, &rank))
                else {
                    continue;
                };
                if a == b && b == c && c == d && a == self.materials.get(low) {
                    continue;
                }
                for row in 0..SIDE {
                    for col in 0..SIDE {
                        let cell = low + IVec2::new(col, row);
                        if !self.floor.get(cell) || self.heights.get(cell) != height {
                            continue;
                        }
                        let name = if a != c && b == d {
                            if col + row < SIDE - 1 { d } else { c }
                        } else if col < row {
                            b
                        } else {
                            a
                        };
                        if name == self.materials.get(cell) {
                            continue;
                        }
                        tiles.insert(low.div_euclid(IVec2::splat(TILE)));
                        painted
                            .get_or_insert_with(|| self.materials.clone())
                            .set(cell, name);
                        self.areas.set(
                            cell,
                            super::Area {
                                zone: self.zones[usize::from(name)],
                                ..self.areas.get(cell)
                            },
                        );
                    }
                }
            }
        }
        if let Some(painted) = painted {
            self.materials = painted;
        }
        tiles
    }
}
