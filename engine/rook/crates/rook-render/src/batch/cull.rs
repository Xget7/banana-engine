//! Skipping draws nothing in them can be seen in: each batch keeps a box
//! around its instances in the world, and one per run of 16 of them, and a
//! pass records only the runs whose box reaches into the pass's view (the camera's, or the
//! sun's for the shadow map). The GPU clips away the same triangles, so no
//! pixel changes; big places just record far fewer draws.

use std::ops::Range;

use glam::{Mat4, Vec3, Vec4};

/// How far the main pass's shader moves a vertex from where its instance
/// puts it, at most: grass blades lean and sway up to about 3 studs and
/// sink up to 3.7, and water rises and falls by `WaterWaveSize`
/// (`shaders/terrain.wgsl`), so boxes reach this much further.
pub(crate) const MOTION_STUDS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// Holds nothing; any view misses it.
    pub(crate) const EMPTY: Self = Self {
        min: Vec3::splat(f32::INFINITY),
        max: Vec3::splat(f32::NEG_INFINITY),
    };

    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.min.cmpgt(self.max).any()
    }
}

/// What a view keeps: the six planes bounding its clip volume (x and y
/// from -w to w, z from 0 to w), in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frustum {
    pub(crate) planes: [Vec4; 6],
}

impl Frustum {
    /// A view that sees everything (tests).
    #[cfg(test)]
    pub(crate) const ALL: Self = Self {
        planes: [Vec4::W; 6],
    };

    pub(crate) fn of(view_proj: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view_proj.row(i));
        Self {
            planes: [w + x, w - x, w + y, w - y, z, w - z],
        }
    }

    /// Whether any of `b`, grown by `margin` studs, is inside. A box in
    /// front of all six planes may still miss the view near a corner;
    /// that only costs a draw.
    ///
    /// Each plane is tested at the box's corner farthest along its normal
    /// (the "p-vertex"), not as center and half size: a box joined with a
    /// part parked a float's range away has both near 1e38, and their sum
    /// loses everything nearby to rounding, so what it holds came and went
    /// as the camera turned. A plane the corner's sum isn't a number for
    /// keeps the box, so doubt costs a draw, never a part.
    pub(crate) fn sees(&self, b: Aabb, margin: f32) -> bool {
        if b.is_empty() {
            return false;
        }
        let (min, max) = (b.min - margin, b.max + margin);
        self.planes.iter().all(|p| {
            let n = p.truncate();
            let far = Vec3::select(n.cmpge(Vec3::ZERO), max, min);
            let d = n.dot(far) + p.w;
            d >= 0.0 || d.is_nan()
        })
    }
}

impl Frustum {
    /// Whether all of `b`, grown by `margin` studs, is inside: each plane
    /// is in front of the box's corner nearest along its normal (the
    /// "n-vertex"; see [`Frustum::sees`]). In doubt it isn't, and its
    /// batches are tested one by one.
    pub(crate) fn holds(&self, b: Aabb, margin: f32) -> bool {
        if b.is_empty() {
            return false;
        }
        let (min, max) = (b.min - margin, b.max + margin);
        self.planes.iter().all(|p| {
            let n = p.truncate();
            let near = Vec3::select(n.cmpge(Vec3::ZERO), min, max);
            n.dot(near) + p.w >= 0.0
        })
    }
}

/// Where `position` falls along a Z-order curve through 16-stud cells:
/// entries placed in this order fill a batch's slots near each other, so
/// each run of [`CULL_SLOTS`](crate::batch::CULL_SLOTS) slots gets a small
/// box that views can skip.
pub(crate) fn spatial_key(position: Vec3) -> u64 {
    // 21 bits an axis, centered on the origin (±16.7M studs).
    let cell = |v: f32| ((v / 16.0).floor() as i64 + (1 << 20)).clamp(0, (1 << 21) - 1) as u64;
    let spread = |mut v: u64| {
        v = (v | (v << 32)) & 0x1f00000000ffff;
        v = (v | (v << 16)) & 0x1f0000ff0000ff;
        v = (v | (v << 8)) & 0x100f00f00f00f00f;
        v = (v | (v << 4)) & 0x10c30c30c30c30c3;
        (v | (v << 2)) & 0x1249249249249249
    };
    spread(cell(position.x)) | spread(cell(position.y)) << 1 | spread(cell(position.z)) << 2
}

/// The runs of a batch's `instances` that `view` sees: consecutive
/// `chunks` (a box per `per` instances) it sees, joined, in order.
pub(crate) fn seen_runs<'a>(
    view: &'a Frustum,
    chunks: &'a [Aabb],
    per: u32,
    margin: f32,
    instances: Range<u32>,
) -> impl Iterator<Item = Range<u32>> + 'a {
    let mut c = 0;
    std::iter::from_fn(move || {
        while c < chunks.len() && !view.sees(chunks[c], margin) {
            c += 1;
        }
        if c == chunks.len() {
            return None;
        }
        let first = c;
        while c < chunks.len() && view.sees(chunks[c], margin) {
            c += 1;
        }
        let start = instances.start + first as u32 * per;
        let end = (instances.start + c as u32 * per).min(instances.end);
        (start < end).then_some(start..end)
    })
}

/// A visible chunk may have only one visible instance. For dense meshes the
/// extra draw boundaries cost less than sending thousands of clipped triangles.
/// Keep adjacent slots together and test against the pass's own view.
pub(crate) fn visible_spans(
    mut slots: Range<u32>,
    mut visible: impl FnMut(u32) -> bool,
) -> impl Iterator<Item = Range<u32>> {
    std::iter::from_fn(move || {
        let first = slots.find(|&i| visible(i))?;
        let last = slots.find(|&i| !visible(i)).unwrap_or(slots.end);
        Some(first..last)
    })
}

/// Main camera only. Shadow casters, terrain, UI and viewport worlds keep
/// their own visibility rules. Use the output height even at reduced scale.
#[cfg(feature = "projected-size-lab")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Footprint {
    depth: Vec4,
    units_per_pixel: f32,
}

#[cfg(feature = "projected-size-lab")]
impl Footprint {
    pub(crate) fn new(view_proj: Mat4, height: u32) -> Self {
        Self {
            depth: view_proj.row(3),
            // Keep small previews from dropping whole objects as their targets shrink.
            units_per_pixel: 2. / (height.max(480) as f32 * view_proj.row(1).truncate().length()),
        }
    }

    pub(crate) fn tiny(self, bounds: Aabb) -> bool {
        let center = bounds.min * 0.5 + bounds.max * 0.5;
        let radius = (bounds.max - bounds.min).length() * 0.5;
        let nearest = self.depth.dot(center.extend(1.)) - radius;
        let cutoff = 1.5 * nearest * self.units_per_pixel;
        cutoff.is_finite() && radius < cutoff
    }
}

#[cfg(all(test, feature = "projected-size-lab"))]
#[test]
fn projected_radius_follows_distance_zoom_and_resolution() {
    let screen = |fov: f32, height| {
        let mut camera = crate::Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        camera.fov_y = fov;
        Footprint::new(camera.view_projection(1.), height)
    };
    let at = |z: f32| Aabb {
        min: Vec3::new(-1., 0., -z),
        max: Vec3::new(1., 0., -z),
    };
    assert!(!screen(90., 1000).tiny(at(0.)));
    assert!(!screen(90., 16).tiny(at(100.)));
    assert!(!screen(90., 1000).tiny(at(330.)));
    assert!(screen(90., 1000).tiny(at(400.)));
    assert!(!screen(60., 1000).tiny(at(400.)));
    assert!(!screen(90., 2000).tiny(at(400.)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    #[test]
    fn dense_spans_preserve_order_and_reject_empty_or_clipped_slots() {
        let view = Frustum::of(Mat4::IDENTITY);
        let bounds = [
            Aabb::EMPTY,
            cube(Vec3::ZERO),
            cube(Vec3::ZERO),
            cube(Vec3::splat(20.)),
            Aabb::EMPTY,
            cube(Vec3::ZERO),
        ];
        let spans = visible_spans(10..16, |i| view.sees(bounds[i as usize - 10], 0.));
        assert_eq!(spans.collect::<Vec<_>>(), [11..13, 15..16]);
        assert_eq!(visible_spans(0..4, |_| false).next(), None);
    }

    fn cube(at: Vec3) -> Aabb {
        Aabb {
            min: at - Vec3::ONE,
            max: at + Vec3::ONE,
        }
    }

    /// The camera at the origin looks down -Z: boxes ahead are seen,
    /// boxes behind it or far off to the side aren't, nor an empty one.
    #[test]
    fn the_camera_sees_what_is_ahead() {
        let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        let view = Frustum::of(camera.view_projection(16.0 / 9.0));
        assert!(view.sees(cube(Vec3::new(0.0, 0.0, -10.0)), 0.0));
        assert!(view.sees(cube(Vec3::new(0.0, 0.0, -5000.0)), 0.0));
        assert!(!view.sees(cube(Vec3::new(0.0, 0.0, 10.0)), 0.0));
        assert!(!view.sees(cube(Vec3::new(100.0, 0.0, -10.0)), 0.0));
        assert!(!view.sees(Aabb::EMPTY, MOTION_STUDS));
        // Grown far enough, the box beside the view reaches into it.
        assert!(view.sees(cube(Vec3::new(30.0, 0.0, -10.0)), 25.0));
    }

    /// Seen chunks join into runs; the last run stops at the batch's end.
    #[test]
    fn seen_chunks_join_into_runs() {
        let camera = Camera::look_at(Vec3::ZERO, Vec3::NEG_Z);
        let view = Frustum::of(camera.view_projection(16.0 / 9.0));
        let (ahead, behind) = (cube(Vec3::NEG_Z * 10.0), cube(Vec3::Z * 10.0));
        let chunks = [ahead, behind, ahead, ahead];
        let runs: Vec<_> = seen_runs(&view, &chunks, 16, 0.0, 100..155).collect();
        assert_eq!(runs, [100..116, 132..155]);
    }
}
