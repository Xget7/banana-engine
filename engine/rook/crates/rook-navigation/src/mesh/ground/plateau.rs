use glam::{IVec2, Vec2};
use rook_terrain::VOXEL_STUDS;

use super::super::TILE;
use super::{Rastering, SKIN, WATER, Window, column, faces};

const SIDE: i32 = VOXEL_STUDS as i32;

pub(super) struct Plateau {
    rim: Window,
    height: i32,
}

impl Rastering {
    pub(super) fn plateaus(&mut self) -> Vec<Plateau> {
        let mut plateaus = Vec::new();
        if self.key.chunks.is_empty() {
            return plateaus;
        }
        let window = self.key.window;
        for z in (window.lo.y..window.hi.y).step_by(TILE as usize) {
            for x in (window.lo.x..window.hi.x).step_by(TILE as usize) {
                let lo = IVec2::new(x, z);
                let tile = Window { lo, hi: lo + TILE };
                if let Some(plateau) = self.plateau(tile) {
                    plateaus.push(plateau);
                }
            }
        }
        plateaus
    }

    fn plateau(&mut self, tile: Window) -> Option<Plateau> {
        let mut lo = tile.hi;
        let mut hi = tile.lo;
        for p in tile.iter().filter(|&p| self.floor.get(p)) {
            if p.cmpeq(tile.lo).any() || p.cmpeq(tile.hi - 1).any() {
                return None;
            }
            lo = lo.min(p);
            hi = hi.max(p + 1);
        }
        let grid = IVec2::splat(SIDE);
        let rim = Window {
            lo: lo.div_euclid(grid) * SIDE,
            hi: (hi + SIDE - 1).div_euclid(grid) * SIDE,
        };
        if (rim.hi - rim.lo).min_element() <= SIDE * 2
            || rim.lo.cmple(tile.lo).any()
            || rim.hi.cmpge(tile.hi).any()
            || (lo - rim.lo).max_element() > 1
            || (rim.hi - hi).max_element() > 1
            || self
                .key
                .blocks
                .iter()
                .any(|(b, _)| b.cells(rim).next().is_some())
        {
            return None;
        }
        let mid = rim.lo + (rim.hi - rim.lo) / 2;
        let material = self.materials.get(mid);
        let name = *self.names.get(usize::from(material))?;
        let top = self.heights.get(mid);
        let height = top.round() as i32 - 1;
        if (top - top.round()).abs() > SKIN
            || name == WATER
            || height.rem_euclid(SIDE) == 1
            || !self.floor.get(mid)
        {
            return None;
        }
        let mut fill = Vec::new();
        let inner = Window {
            lo: rim.lo + 1,
            hi: rim.hi - 1,
        };
        for p in inner.iter() {
            let inset = (p - rim.lo).min(rim.hi - 1 - p);
            if self.floor.get(p) {
                let y = self.heights.get(p);
                if self.materials.get(p) != material
                    || y > top
                    || top - y > VOXEL_STUDS
                    || (inset.min_element() >= SIDE && y != top)
                {
                    return None;
                }
            } else {
                if inset.max_element() >= SIDE {
                    return None;
                }
                let mut found = faces(&self.sheets, p).copied().collect();
                let face = column(&mut found, &[], p, &self.key)
                    .walk
                    .filter(|f| f.material == name && f.foothold)?;
                if !(0.0..=VOXEL_STUDS).contains(&(top - face.height)) {
                    return None;
                }
                fill.push((p, face.height));
            }
        }
        for (p, y) in fill {
            self.floor.set(p, true);
            self.walls.set(p, false);
            self.heights.set(p, y);
            self.materials.set(p, material);
            self.areas.set(p, self.areas.get(mid));
        }
        Some(Plateau { rim, height })
    }
}

impl Plateau {
    pub(super) fn contains(&self, point: Vec2) -> bool {
        point.cmpge((self.rim.lo + 1).as_vec2()).all()
            && point.cmple((self.rim.hi - 1).as_vec2()).all()
    }

    pub(super) fn height(&self, point: Vec2) -> Option<f32> {
        if !self.contains(point) {
            return None;
        }
        let near = point - self.rim.lo.as_vec2();
        let far = self.rim.hi.as_vec2() - point;
        let lift = match self.height.rem_euclid(SIDE) {
            2 => shallow(near, far),
            3 => ((near.x + near.y.min(far.y)) / 3.0 - 1.0).min(0.0),
            _ => (near / 2.0).min(far / 3.0).element_sum().min(1.0) - 1.0,
        };
        Some(self.height as f32 + lift)
    }
}

fn shallow(near: Vec2, far: Vec2) -> f32 {
    let size = near + far;
    let side = VOXEL_STUDS;
    if near.y <= side {
        let left = near.x.min((side - near.element_sum()) / 2.0);
        let run = (size.x - side) / side;
        let right = ((run * near.y + side - far.x) / (run + 2.0))
            .min(far.x / 2.0)
            .min((side - near.y) / 3.0);
        return left.max(right).max(0.0);
    }
    if far.y < 2.0 {
        return 1.0 - 2.0 * (2.0 - far.max_element()).max(0.0);
    }
    let slope = size.x / (size.y - 2.0 * side);
    let diagonal = (near.x + (side - far.y) * slope) / (1.0 + 2.0 * slope);
    diagonal
        .min((near.y - side) / (size.y - side - 2.0))
        .max(0.0)
}
