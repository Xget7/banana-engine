//! Conservative screen-space occlusion for dense meshes. Only the interiors
//! of solid blocks write tiles. A tile stores the farthest possible blocker
//! depth, a candidate uses its nearest possible depth. Unknown stays visible.
//! Rebuild from this frame's poses so doors and camera cuts never lag.

use super::*;
use glam::{Mat4, Vec2};

const W: usize = 256;
const H: usize = 144;
const HALF: Vec2 = Vec2::new(W as f32 / 2., H as f32 / 2.);

#[derive(Debug)]
pub(crate) struct Coverage {
    transform: Mat4,
    depths: Vec<f32>,
}

impl Coverage {
    pub(crate) fn build(opaque: &Batches, seen: &[bool], transform: Mat4) -> Self {
        let mut grid = Self {
            transform,
            depths: vec![f32::INFINITY; W * H],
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
        grid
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
        let x = (low.x as usize).min(W - 1)..=(high.x as usize).min(W - 1);
        for y in (low.y as usize).min(H - 1)..=(high.y as usize).min(H - 1) {
            for col in x.clone() {
                if self.depths[y * W + col] + 1. >= near {
                    return false;
                }
            }
        }
        true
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
        assert!(grid.hides(target(0., -30.), 0.));
        assert!(!grid.hides(target(0., -6.), 0.));
        assert!(!grid.hides(target(12., -30.), 0.));
        assert!(!grid.hides(target(6., -30.), 6.));
        assert!(!grid.hides(target(0., 0.), 0.));
    }
}
