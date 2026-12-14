//! Conservative screen-space occlusion for dense meshes. Only the interiors
//! of solid blocks write tiles. A tile stores the farthest possible blocker
//! depth, a candidate uses its nearest possible depth. Unknown stays visible.
//! Rebuild from this frame's poses so doors and camera cuts never lag.

use super::*;
use glam::{Mat4, Vec2};

const W: usize = 256;
const H: usize = 144;
const HALF: Vec2 = Vec2::new(W as f32 / 2., H as f32 / 2.);
const LEVELS: usize = W.ilog2() as usize + 1;

// One allocation for all mip levels. A partial row at the bottom survives
// reduction, including the odd-height 16x9 level.
const OFFSETS: [usize; LEVELS + 1] = {
    let mut offsets = [0; LEVELS + 1];
    let mut level = 0;
    while level < LEVELS {
        let side = 1 << level;
        offsets[level + 1] = offsets[level] + W.div_ceil(side) * H.div_ceil(side);
        level += 1;
    }
    offsets
};

#[derive(Debug)]
pub(crate) struct Coverage {
    transform: Mat4,
    depths: Vec<f32>,
}

impl Coverage {
    pub(crate) fn build(opaque: &Batches, seen: &[bool], transform: Mat4) -> Self {
        let count = if cfg!(feature = "hierarchy-lab") {
            OFFSETS[LEVELS]
        } else {
            W * H
        };
        let mut grid = Self {
            transform,
            depths: vec![f32::INFINITY; count],
        };
        for k in (0..seen.len()).filter(|&k| seen[k]) {
            let (key, slots, ..) = opaque.draw(k);
            if key.shape != DrawShape::Part(PartShape::Block) {
                continue;
            }
            for instance in &opaque.pool.instances[slots.start as usize..slots.end as usize] {
                if let Some(quad) = instance.block_interior() {
                    // If the near plane enters the solid, its front face
                    // can disappear. The interior alone cannot prove coverage.
                    let bounds = instance.world_box();
                    let plane = transform.row(3) - transform.row(2);
                    let nearest =
                        Vec3::select(plane.truncate().cmpge(Vec3::ZERO), bounds.min, bounds.max);
                    if plane.dot(nearest.extend(1.)) > 0. {
                        grid.cover(quad);
                    }
                }
            }
        }
        if cfg!(feature = "hierarchy-lab") {
            grid.reduce();
        }
        grid
    }

    /// A parent can only prove occlusion if all its children can. An
    /// uncovered child therefore propagates infinity up the pyramid.
    fn reduce(&mut self) {
        self.depths.resize(OFFSETS[LEVELS], f32::INFINITY);
        for level in 1..LEVELS {
            let width = W >> (level - 1);
            let (lower, upper) = self.depths.split_at_mut(OFFSETS[level]);
            let rows = lower[OFFSETS[level - 1]..].chunks(2 * width);
            for (rows, output) in rows.zip(upper.chunks_exact_mut(width / 2)) {
                let (a, b) = rows.split_at(width);
                let b = if b.is_empty() { a } else { b };
                let pairs = a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0);
                for ((a, b), depth) in pairs.zip(output) {
                    *depth = a[0].max(a[1]).max(b[0].max(b[1]));
                }
            }
        }
    }

    fn cover(&mut self, quad: [Vec3; 4]) {
        let mut far = 0_f32;
        let mut low = HALF * 2.;
        let mut high = Vec2::ZERO;
        let mut corners = [Vec2::ZERO; 4];
        for (p, point) in corners.iter_mut().zip(quad) {
            let v = self.transform * point.extend(1.);
            if !v.is_finite() || v.w <= 1. || v.z >= v.w {
                return;
            }
            *p = HALF + HALF * v.truncate().truncate() / v.w;
            far = far.max(v.w);
            low = low.min(*p);
            high = high.max(*p);
        }
        // Only spend time on faces large enough to cover several whole cells.
        if (high - low).min_element() < 2. {
            return;
        }
        let sign = (corners[1] - corners[0])
            .perp_dot(corners[2] - corners[0])
            .signum();
        let mut edges = [(Vec2::ZERO, 0.); 4];
        for (i, (normal, bias)) in edges.iter_mut().enumerate() {
            let p = corners[i];
            *normal = (corners[(i + 1) % 4] - p).perp() * sign;
            // Test the worst corner of each cell, with an inward safety margin.
            *bias = normal.dot(p) + normal.abs().element_sum() * 0.55;
        }
        for y in low.y.ceil() as usize..(high.y as usize).min(H) {
            for x in low.x.ceil() as usize..(high.x as usize).min(W) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                if edges.iter().all(|(n, b)| n.dot(p) > *b) {
                    let cell = &mut self.depths[y * W + x];
                    *cell = cell.min(far);
                }
            }
        }
    }

    pub(crate) fn hides(&self, bounds: Aabb, margin: f32) -> bool {
        if bounds.is_empty() {
            return false;
        }
        let mut low = HALF * 2.;
        let mut high = Vec2::ZERO;
        let mut near = f32::INFINITY;
        for x in [bounds.min.x - margin, bounds.max.x + margin] {
            for y in [bounds.min.y - margin, bounds.max.y + margin] {
                for z in [bounds.min.z - margin, bounds.max.z + margin] {
                    let v = self.transform * Vec3::new(x, y, z).extend(1.);
                    if !v.is_finite() || v.w <= 1. {
                        return false;
                    }
                    near = near.min(v.w);
                    let p = HALF + HALF * v.truncate().truncate() / v.w;
                    low = low.min(p);
                    high = high.max(p);
                }
            }
        }
        let cell = |p: Vec2| [(p.x as usize).min(W - 1), (p.y as usize).min(H - 1)];
        self.covered(cell(low), cell(high), near)
    }

    fn covered(&self, [x, y]: [usize; 2], [right, bottom]: [usize; 2], near: f32) -> bool {
        let test = |level: usize| {
            let width = W >> level;
            (y >> level..=bottom >> level).all(|row| {
                let offset = OFFSETS[level] + row * width;
                self.depths[offset + (x >> level)..=offset + (right >> level)]
                    .iter()
                    .all(|&depth| depth + 1. < near)
            })
        };
        // Test at most four parents. If their extra footprint includes a
        // gap outside the candidate, refine to the exact touched cells.
        let side = (right - x).max(bottom - y) + 1;
        (self.depths.len() > W * H && side >= 4 && test(side.ilog2() as usize)) || test(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_requires_a_solid_wall_in_front_of_the_whole_box() {
        let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        let mut grid = Coverage::build(&Batches::default(), &[], camera.view_projection(1.));
        let target = |x: f32, z: f32| Aabb {
            min: Vec3::new(x - 1., -1., z - 1.),
            max: Vec3::new(x + 1., 1., z + 1.),
        };
        assert!(!grid.hides(target(0., -30.), 0.));
        let wall = [
            Vec3::new(-4., -4., -10.),
            Vec3::new(4., -4., -10.),
            Vec3::new(4., 4., -10.),
            Vec3::new(-4., 4., -10.),
        ];
        grid.cover(wall);
        grid.reduce();
        assert!(grid.hides(target(0., -30.), 0.));
        assert!(!grid.hides(target(0., -6.), 0.));
        assert!(!grid.hides(target(12., -30.), 0.));
        assert!(!grid.hides(target(6., -30.), 6.));
        assert!(!grid.hides(target(0., 0.), 0.));
    }

    #[test]
    fn hierarchy_matches_fine_grid_including_gaps_and_the_bottom_row() {
        let mut grid = Coverage::build(&Batches::default(), &[], Mat4::IDENTITY);
        grid.depths[..W * H].fill(8.);
        grid.depths[W * H - 1] = 40.;
        grid.reduce();
        assert_eq!(grid.depths[OFFSETS[LEVELS - 1]], 40.);
        assert!(grid.covered([0, 0], [W - 1, H - 1], 42.));
        assert!(!grid.covered([0, 0], [W - 1, H - 1], 41.));
        grid.depths[W + 1] = f32::INFINITY;
        grid.reduce();
        assert_eq!(grid.depths[OFFSETS[LEVELS - 1]], f32::INFINITY);
        for size in [1, 2, 3, 4, 7, 16, 63, 128, 256] {
            for (x, y) in [(0, 0), (1, 1), (2, 2), (71, 84), (122, H - 1)] {
                let right = (x + size - 1).min(W - 1);
                let bottom = (y + size - 1).min(H - 1);
                let fine = (y..=bottom)
                    .all(|row| (x..=right).all(|col| grid.depths[row * W + col] + 1. < 20.));
                assert_eq!(grid.covered([x, y], [right, bottom], 20.), fine);
            }
        }
    }
}
