//! Conservative screen-space occlusion for dense meshes. Only the interiors
//! of solid blocks write tiles. A tile stores the farthest possible blocker
//! depth, a candidate uses its nearest possible depth. Unknown stays visible.
//! Rebuild from this frame's poses so doors and camera cuts never lag.

use super::cull::seen_runs;
use super::*;
use glam::{Mat4, Vec2};

const W: usize = 256;
const H: usize = 144;
const HALF: Vec2 = Vec2::new(W as f32 / 2., H as f32 / 2.);
// Half a cell plus an inset for raster edge rounding.
const SUPPORT: f32 = 0.55;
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
    // Keep the GPU layout derived from the same rounded dimensions as reduce().
    #[cfg(feature = "gpu-driven-lab")]
    pub(crate) const GRID_SIZE: usize = OFFSETS[LEVELS];

    #[cfg(feature = "gpu-driven-lab")]
    pub(crate) fn gpu_grid(&self) -> Option<(Mat4, &[f32])> {
        (self.depths.len() == Self::GRID_SIZE).then_some((self.transform, &self.depths))
    }

    #[cfg(feature = "gpu-driven-lab")]
    pub(crate) fn mip_layout() -> [[u32; 4]; 9] {
        const _: () = assert!(LEVELS == 9);
        std::array::from_fn(|i| {
            [
                (W >> i) as u32,
                H.div_ceil(1 << i) as u32,
                OFFSETS[i] as u32,
                0,
            ]
        })
    }

    pub(crate) fn build(
        opaque: &Batches,
        seen: &[bool],
        transform: Mat4,
        draws: impl Fn(Aabb) -> bool,
    ) -> Self {
        let count = if cfg!(feature = "hierarchy-lab") {
            OFFSETS[LEVELS]
        } else {
            W * H
        };
        let mut grid = Self {
            transform,
            depths: vec![f32::INFINITY; count],
        };
        let view = Frustum::of(transform);
        for k in (0..seen.len()).filter(|&k| seen[k]) {
            let (key, slots, chunks, _) = opaque.draw(k);
            if key.shape != DrawShape::Part(PartShape::Block) {
                continue;
            }
            let near = seen_runs(&view, chunks, CULL_SLOTS, 0.0, slots).flatten();
            for instance in near.map(|at| &opaque.pool.instances[at as usize]) {
                if let Some(quad) = instance.block_interior() {
                    // If the near plane enters the solid, its front face
                    // can disappear. The interior alone cannot prove coverage.
                    let bounds = instance.world_box();
                    let plane = transform.row(3) - transform.row(2);
                    let nearest =
                        Vec3::select(plane.truncate().cmpge(Vec3::ZERO), bounds.min, bounds.max);
                    if plane.dot(nearest.extend(1.)) > 0. && draws(bounds) {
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
        let mut reciprocal = [0.; 4];
        for ((p, q), point) in corners.iter_mut().zip(&mut reciprocal).zip(quad) {
            let v = self.transform * point.extend(1.);
            if !v.is_finite() || v.w <= 1. || v.z >= v.w {
                return;
            }
            *p = HALF + HALF * v.truncate().truncate() / v.w;
            if !p.is_finite() {
                return;
            }
            *q = v.w.recip();
            far = far.max(v.w);
            low = low.min(*p);
            high = high.max(*p);
        }
        // Only spend time on faces large enough to cover several whole cells.
        if (high - low).min_element() < 2. {
            return;
        }
        // In screen coordinates q = 1/w is affine on a plane. Solve its
        // two slopes, then lower the intercept to bound all four vertices
        // (and hence every convex combination in the projected quad).
        let a = corners[1] - corners[0];
        let b = corners[2] - corners[0];
        let area = a.perp_dot(b);
        if !area.is_finite() || area.abs() < 1e-4 {
            return;
        }
        let sign = area.signum();
        let slope = (a * (reciprocal[2] - reciprocal[0]) - b * (reciprocal[1] - reciprocal[0]))
            .perp()
            / area;
        if !slope.is_finite() {
            return;
        }
        let intercept = corners
            .iter()
            .zip(reciprocal)
            .map(|(&p, q)| q - slope.dot(p))
            .fold(f32::INFINITY, f32::min);
        // Minimum over the entire square, not just its center. The same
        // support function gives the inward edge tests below.
        let floor = intercept - SUPPORT * slope.abs().element_sum();
        let mut edges = [(Vec2::ZERO, 0.); 4];
        for (i, (normal, bias)) in edges.iter_mut().enumerate() {
            let p = corners[i];
            *normal = (corners[(i + 1) % 4] - p).perp() * sign;
            // Test the worst corner of each cell, with an inward safety margin.
            *bias = normal.dot(p) + normal.abs().element_sum() * SUPPORT;
            if !bias.is_finite() || normal.dot(corners[(i + 2) % 4]) <= normal.dot(p) {
                return;
            }
        }
        for y in low.y.ceil() as usize..(high.y as usize).min(H) {
            for x in low.x.ceil() as usize..(high.x as usize).min(W) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                if edges.iter().all(|(n, b)| n.dot(p) > *b) {
                    let cell = &mut self.depths[y * W + x];
                    let q = slope.dot(p) + floor;
                    let bound = if q.is_finite() && q > 0. {
                        far.min(q.recip())
                    } else {
                        far
                    };
                    *cell = cell.min(bound);
                }
            }
        }
    }

    pub(crate) fn hides(&self, bounds: Aabb, margin: f32) -> bool {
        if bounds.is_empty() || !margin.is_finite() || margin < 0. {
            return false;
        }
        let mut low = Vec2::splat(f32::INFINITY);
        let mut high = Vec2::splat(f32::NEG_INFINITY);
        let mut near = f32::INFINITY;
        for x in [bounds.min.x - margin, bounds.max.x + margin] {
            for y in [bounds.min.y - margin, bounds.max.y + margin] {
                for z in [bounds.min.z - margin, bounds.max.z + margin] {
                    let v = self.transform * Vec3::new(x, y, z).extend(1.);
                    if !v.is_finite() || v.w <= 1. || v.z >= v.w {
                        return false;
                    }
                    near = near.min(v.w);
                    let p = HALF + HALF * v.truncate().truncate() / v.w;
                    if !p.is_finite() {
                        return false;
                    }
                    low = low.min(p);
                    high = high.max(p);
                }
            }
        }
        // Keep frustum rejection separate. Clamping an entirely off-screen
        // box to a border cell would misattribute it to an occluder.
        if low.cmpgt(HALF * 2.).any() || high.cmplt(Vec2::ZERO).any() {
            return false;
        }
        let cell = |p: Vec2| [(p.x as usize).min(W - 1), (p.y as usize).min(H - 1)];
        self.covered(cell(low), cell(high), near)
    }

    fn covered(&self, [x, y]: [usize; 2], [right, bottom]: [usize; 2], near: f32) -> bool {
        // Guard both the near-field depth gap and floating-point precision
        // at long range. Equality never proves the depth test will fail.
        let guard = 1_f32.max(near * 1e-4);
        let test = |level: usize| {
            let width = W >> level;
            (y >> level..=bottom >> level).all(|row| {
                let offset = OFFSETS[level] + row * width;
                self.depths[offset + (x >> level)..=offset + (right >> level)]
                    .iter()
                    .all(|&depth| depth + guard < near)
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
        let mut grid =
            Coverage::build(&Batches::default(), &[], camera.view_projection(1.), |_| {
                true
            });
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
    fn tilted_wall_bounds_every_ray_in_each_written_cell() {
        let mut camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        camera.fov_y = 90.;
        let mut grid =
            Coverage::build(&Batches::default(), &[], camera.view_projection(1.), |_| {
                true
            });
        // Depth d = 20 + 5x/3. The far corner is at 30, but rays on
        // the left pass through the wall before they reach depth 20.
        grid.cover([
            Vec3::new(-6., -5., -10.),
            Vec3::new(6., -5., -30.),
            Vec3::new(6., 5., -30.),
            Vec3::new(-6., 5., -10.),
        ]);
        grid.reduce();
        let point = |x| Aabb {
            min: Vec3::new(x, 0., -20.),
            max: Vec3::new(x, 0., -20.),
        };
        assert!(grid.hides(point(-4.), 0.));
        assert!(!grid.hides(point(2.), 0.));
        assert!(!grid.hides(point(-4.), f32::NAN));
        // Independent ray-plane intersection. Convexity covers the MSAA
        // samples between the four corners, even at a sloping edge.
        for (i, &depth) in grid.depths[..W * H].iter().enumerate() {
            if !depth.is_finite() {
                continue;
            }
            for x in [i % W, i % W + 1] {
                for y in [i / W, i / W + 1] {
                    let ray = Vec2::new(x as f32, y as f32) / HALF - Vec2::ONE;
                    let d = 20. / (1. - ray.x * 5. / 3.);
                    assert!(d > 0. && d <= depth);
                    assert!((ray.x * d).abs() <= 6. && (ray.y * d).abs() <= 5.);
                }
            }
        }
    }

    #[test]
    fn clipped_or_skipped_blocks_never_supply_coverage() {
        let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        let transform = camera.view_projection(1.);
        let shape = DrawShape::Part(PartShape::Block);
        let key = BatchKey {
            shape,
            images: Default::default(),
            double_sided: false,
        };
        let mut batches = Batches::default();
        let make = |z| {
            let part = PartInstance::plain(
                shape,
                Vec3::Z * z,
                glam::Mat3::IDENTITY,
                Vec3::new(20., 20., 16.),
            );
            Instance::new(&part, (Vec3::splat(-0.5), Vec3::splat(0.5)), [0; 3])
        };
        let (batch, slot) = batches.occupy(0, key, 0, make(-6.));
        let check = |batches: &Batches, draws| {
            let grid = Coverage::build(batches, &[true], transform, |_| draws);
            let at = Vec3::NEG_Z * 50.;
            grid.hides(Aabb { min: at, max: at }, 0.)
        };
        assert!(!check(&batches, true));
        batches.set(batch, slot, make(-15.));
        assert!(!check(&batches, false));
        assert!(check(&batches, true));
    }

    #[test]
    fn hierarchy_matches_fine_grid_including_gaps_and_the_bottom_row() {
        let mut grid = Coverage::build(&Batches::default(), &[], Mat4::IDENTITY, |_| true);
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
