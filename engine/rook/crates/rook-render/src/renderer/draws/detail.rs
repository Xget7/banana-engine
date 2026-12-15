//! Which level of detail each mesh file draws at, by Studio's rule
//! (docs/behavior/meshes/file-meshes.md): the camera's distance to the
//! part's box, scaled to a 70 degree view, against fixed thresholds, with
//! a margin so a camera hovering at a threshold doesn't flip the level
//! every frame. Each scene entry keeps its level; image layers and
//! adornments draw at their part's, so a decal never parts from its mesh.
//! Levels are picked only for instances in runs a pass draws, so the cost
//! follows what's seen, not the place's size.

use crate::batch::Batch;
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};

use super::*;

/// Where each level after the full one begins: studs from the part's box,
/// seen with a 70 degree field of view (`RenderFidelity` Performance in
/// Studio 0.744, observed to 0.01 stud). Levels past these aren't drawn.
const THRESHOLDS: [f32; 4] = [250.0, 500.0, 2000.0, 3000.0];

/// How much nearer than its threshold the camera comes before a coarser
/// level gives way to a finer one again. Studio has none: there a camera
/// hovering at a threshold swaps the level back and forth.
const MARGIN: f32 = 0.05;

/// No level picked yet.
const UNSET: u8 = u8::MAX;

#[derive(Debug, Default)]
pub(crate) struct Detail {
    /// Each scene entry's own entry or the part it's drawn over, whose
    /// level it shares.
    owners: Vec<u32>,
    governor: super::adaptive::Governor,
    last: Option<crate::Instant>,
    fidelity: Vec<Fidelity>,
    /// Each entry's last level. Atomic so passes can pick while sharing the
    /// renderer; a level is only ever set to what the same inputs give.
    levels: Vec<AtomicU8>,
}

/// A camera levels are picked for: a world's camera this frame (an entry
/// is in one world, so its level is only ever picked from one camera).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DetailView {
    eye: Vec3,
    #[cfg(feature = "web-detail")]
    pub(crate) material_distance_squared: Option<f32>,
    #[cfg(feature = "distance-proxy-lab")]
    pub(crate) proxy_ratio_squared: Option<f32>,
    /// Squared distances from a box where each threshold and its margin
    /// fall in this view.
    coarser: [f32; THRESHOLDS.len()],
    finer: [f32; THRESHOLDS.len()],
}

impl DetailView {
    /// Split only adjacent slots inside one visible draw. Sorting by
    /// material would break translucent blending and world GUI cuts.
    #[cfg(feature = "web-detail")]
    pub(super) fn material_spans(
        &self,
        span: Range<u32>,
        bounds: impl Fn(u32) -> Aabb,
        mut emit: impl FnMut(bool, Range<u32>),
    ) {
        if span.is_empty() {
            return;
        }
        let Some(limit) = self.material_distance_squared else {
            return emit(false, span);
        };
        let distant = |at| {
            let b = bounds(at);
            !b.is_empty() && self.eye.distance_squared(self.eye.clamp(b.min, b.max)) > limit
        };
        let mut start = span.start;
        let mut current = distant(start);
        for at in start + 1..span.end {
            let next = distant(at);
            if next != current {
                emit(current, start..at);
                current = next;
                start = at;
            }
        }
        emit(current, start..span.end);
    }

    /// Picks for `camera`'s view: a narrower view brings the thresholds
    /// nearer, as it does in Studio.
    pub(crate) fn of(camera: &Camera) -> Self {
        let scale = (camera.fov_y.to_radians() * 0.5).tan() / 35f32.to_radians().tan();
        let mut view = Self {
            eye: camera.position,
            ..Self::default()
        };
        for (i, t) in THRESHOLDS.iter().enumerate() {
            let at = t / scale.max(1e-6);
            view.coarser[i] = at * at;
            view.finer[i] = (at * (1.0 - MARGIN)).powi(2);
        }
        view
    }
}

impl Renderer {
    /// Opt in once per presented frame. Offline renders use fixed ranges.
    pub fn adapt_web_detail(&mut self) {
        let now = crate::Instant::now();
        if let Some(last) = self.detail.last.replace(now) {
            self.detail.governor.sample(
                now.saturating_duration_since(last).as_secs_f32(),
                self.draw_counts.main.triangles,
            );
        }
    }

    pub fn detail_distance_scale(&self) -> f32 {
        self.detail.governor.distance_scale()
    }
}

impl Detail {
    /// Visit adjacent equal-level spans in slot order. Group boundaries
    /// never split a draw and empty slots stay with their neighbours.
    pub(super) fn spans(
        &self,
        view: &DetailView,
        mesh: &GpuMesh,
        instances: Range<u32>,
        groups: Option<&Batch>,
        picked: impl Fn(u32) -> (u32, Aabb),
        mut emit: impl FnMut(usize, Range<u32>),
    ) -> u32 {
        let (mut start, mut level) = (instances.start, None);
        let mut cursor = start;
        let mut grouped = 0;
        let mut next_group = start;
        while cursor < instances.end {
            let n = cursor;
            cursor += 1;
            let group = groups.filter(|_| n == next_group).and_then(|batch| {
                let (stop, chunk) = batch.group(n, instances.end);
                next_group = stop;
                let (entries, bounds) = chunk?;
                let choice = self.group_level(view, mesh, entries, bounds)?;
                cursor = stop;
                grouped += 1;
                Some(choice)
            });
            let Some(now) = group.or_else(|| {
                let (entry, world) = picked(n);
                #[cfg(feature = "distance-proxy-lab")]
                if let Some(limit) = view.proxy_ratio_squared
                    && crate::mesh::proxy::distant(view.eye, world, limit)
                {
                    return Some(mesh.levels.len());
                }
                self.pick(view, entry, mesh, world)
            }) else {
                continue;
            };
            if let Some(was) = level
                && was != now
            {
                emit(was, start..n);
                start = n;
            }
            level = Some(now);
        }
        emit(level.unwrap_or(0), start..instances.end);
        grouped
    }

    pub(crate) fn clear(&mut self) {
        self.last = None;
        self.governor = Default::default();
        self.owners.clear();
        self.fidelity.clear();
        self.levels.clear();
    }

    /// Entry `i` is drawn as `part`.
    pub(crate) fn set(&mut self, i: usize, part: &PartInstance) {
        // A layer may come before its part: scene indices are reused.
        let owner = part.drawn_over.unwrap_or(i);
        let len = i.max(owner) + 1;
        if self.owners.len() < len {
            self.owners.resize(len, 0);
            self.fidelity.resize(len, Fidelity::Precise);
            self.levels.resize_with(len, || AtomicU8::new(UNSET));
        }
        self.owners[i] = owner as u32;
        self.fidelity[i] = part.fidelity;
    }

    fn allowed(&self, owner: usize, mesh: &GpuMesh) -> usize {
        match self.fidelity[owner] {
            Fidelity::Precise => 1,
            Fidelity::Automatic => mesh.high_quality,
            Fidelity::Performance => mesh.levels.len(),
        }
        .min(THRESHOLDS.len() + 1)
    }

    /// A spatial group can use one authored level only when both distance
    /// extrema force it, regardless of history. Otherwise descend to slots.
    pub(super) fn group_level(
        &self,
        view: &DetailView,
        mesh: &GpuMesh,
        entries: &[u32],
        bounds: Aabb,
    ) -> Option<usize> {
        if entries.len() < 4 || bounds.is_empty() {
            return None;
        }
        let owner = |i: u32| self.owners[i as usize] as usize;
        let allowed = self.allowed(owner(entries[0]), mesh);
        if entries[1..]
            .iter()
            .any(|&i| self.allowed(owner(i), mesh) != allowed)
        {
            return None;
        }
        if allowed == 1 {
            return Some(0);
        }
        let near = (view.eye.clamp(bounds.min, bounds.max) - view.eye).length_squared();
        let far = (bounds.min - view.eye)
            .abs()
            .max((bounds.max - view.eye).abs());
        // Adaptive scaling can spare large landmarks and apply to their
        // smaller neighbours. Bound both cases without assuming either.
        let scale = self.governor.distance_scale();
        let far = far.length_squared() / (scale * scale);
        let level = reached(&view.coarser, allowed, near);
        if level != reached(&view.finer, allowed, far) {
            return None;
        }
        // Crossing a boundary on a later frame must see the same history
        // as if every owner had been evaluated separately.
        for &i in entries {
            self.levels[owner(i)].store(level as u8, Ordering::Relaxed);
        }
        Some(level)
    }

    /// The level entry `i` draws `mesh` at seen from `view`, its box in
    /// the world `world` (`None` for an empty box, which draws nothing at
    /// any level).
    pub(crate) fn pick(
        &self,
        view: &DetailView,
        i: u32,
        mesh: &GpuMesh,
        world: Aabb,
    ) -> Option<usize> {
        if world.is_empty() {
            return None;
        }
        let owner = self.owners[i as usize] as usize;
        let allowed = self.allowed(owner, mesh);
        if allowed == 1 {
            return Some(0);
        }
        let d2 = (view.eye.clamp(world.min, world.max) - view.eye).length_squared();
        // Protect landmarks that occupy much of the screen. Use the
        // same adjusted range for a mesh and its decals and shadow.
        let scale = self.governor.distance_scale();
        let d2 = if scale < 1.0 && (world.max - world.min).length_squared() * 64. < d2 {
            d2 / (scale * scale)
        } else {
            d2
        };
        // Coarser as soon as a threshold is passed; finer only once the
        // camera is a margin nearer than it.
        let least = reached(&view.coarser, allowed, d2);
        let most = reached(&view.finer, allowed, d2);
        let last = self.levels[owner].load(Ordering::Relaxed);
        let level = match last {
            UNSET => least,
            last => usize::from(last).clamp(least, most),
        };
        self.levels[owner].store(level as u8, Ordering::Relaxed);
        Some(level)
    }
}

fn reached(limits: &[f32], allowed: usize, d2: f32) -> usize {
    limits[..allowed - 1].iter().filter(|&&l| d2 >= l).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(levels: usize, high_quality: usize) -> GpuMesh {
        GpuMesh {
            terrain: false,
            #[cfg(feature = "shadow-cache-lab")]
            animated_shadow: false,
            page: 0,
            vertices: 0..3,
            indices: 0..3 * levels as u32,
            levels: (0..levels as u32).map(|l| l * 3..l * 3 + 3).collect(),
            high_quality,
            #[cfg(feature = "distance-proxy-lab")]
            proxy: None,
            bounds: (Vec3::ZERO, Vec3::ZERO),
        }
    }

    /// A 2-stud box at the origin, and the view from `d` studs from its
    /// face.
    fn at(d: f32, fov: f32) -> (DetailView, Aabb) {
        let mut camera = Camera::look_at(Vec3::new(0.0, 0.0, 1.0 + d), Vec3::ZERO);
        camera.fov_y = fov;
        let b = Aabb {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        };
        (DetailView::of(&camera), b)
    }

    fn entry(fidelity: Fidelity) -> Detail {
        let mut detail = Detail::default();
        let part = PartInstance {
            fidelity,
            ..PartInstance::plain(DrawShape::Head, Vec3::ZERO, glam::Mat3::IDENTITY, Vec3::ONE)
        };
        detail.set(0, &part);
        detail
    }

    #[cfg(feature = "web-detail")]
    #[test]
    fn material_lod_preserves_order_and_protects_large_near_surfaces() {
        let (mut view, near) = at(12., 70.);
        let far = Aabb {
            min: Vec3::splat(100.),
            max: Vec3::splat(101.),
        };
        let floor = Aabb {
            min: Vec3::new(-10., -1., -500.),
            max: near.max,
        };
        let boxes = [near, far, far, floor, far, near];
        let spans = |view: DetailView, range| {
            let mut spans = Vec::new();
            view.material_spans(
                range,
                |at| boxes[at as usize],
                |distant, span| spans.push((distant, span)),
            );
            spans
        };
        assert_eq!(spans(view, 0..6), [(false, 0..6)]);
        view.material_distance_squared = Some(12. * 12.);
        assert_eq!(
            spans(view, 0..6),
            [
                (false, 0..1),
                (true, 1..3),
                (false, 3..4),
                (true, 4..5),
                (false, 5..6)
            ]
        );
        assert_eq!(spans(view, 2..3), [(true, 2..3)]);
        assert!(spans(view, 6..6).is_empty());
    }

    /// Studio's thresholds from the box, each fidelity's levels, and a
    /// narrower view bringing them nearer.
    #[test]
    fn levels_follow_studios_thresholds() {
        let m = mesh(5, 2);
        let mut d = entry(Fidelity::Performance);
        let level = |d: &mut Detail, studs, fov| {
            let (v, b) = at(studs, fov);
            d.levels[0].store(UNSET, Ordering::Relaxed);
            d.pick(&v, 0, &m, b)
        };
        let seen: Vec<_> = [249.0, 251.0, 501.0, 2001.0, 3001.0, 9000.0]
            .map(|s| level(&mut d, s, 70.0).unwrap())
            .into();
        assert_eq!(seen, [0, 1, 2, 3, 4, 4]);
        // At 20 degrees the first threshold is 250 * tan 35 / tan 10 out.
        assert_eq!(level(&mut d, 990.0, 20.0), Some(0));
        assert_eq!(level(&mut d, 995.0, 20.0), Some(1));
        let mut d = entry(Fidelity::Automatic);
        assert_eq!(level(&mut d, 9000.0, 70.0), Some(1));
        let mut d = entry(Fidelity::Precise);
        assert_eq!(level(&mut d, 9000.0, 70.0), Some(0));
    }

    /// Going out switches at the threshold; coming back, only a margin
    /// nearer.
    #[test]
    fn a_level_holds_within_the_margin() {
        let m = mesh(5, 5);
        let d = entry(Fidelity::Automatic);
        let level = |studs| {
            let (v, b) = at(studs, 70.0);
            d.pick(&v, 0, &m, b).unwrap()
        };
        assert_eq!(level(240.0), 0);
        assert_eq!(level(251.0), 1);
        assert_eq!(level(245.0), 1);
        assert_eq!(level(251.0), 1);
        assert_eq!(level(236.0), 0);
        // A jump past several thresholds goes straight there.
        assert_eq!(level(2500.0), 3);
    }

    #[test]
    fn adaptive_ranges_protect_close_large_and_precise_parts() {
        let m = mesh(3, 3);
        for fidelity in [Fidelity::Automatic, Fidelity::Precise] {
            let mut d = entry(fidelity);
            for _ in 0..120 {
                d.governor.sample(0.025, 500_000);
            }
            let (v, b) = at(190., 70.);
            assert_eq!(
                d.pick(&v, 0, &m, b),
                Some(usize::from(fidelity != Fidelity::Precise))
            );
            let landmark = Aabb {
                min: Vec3::splat(-20.),
                max: Vec3::splat(20.),
            };
            assert_eq!(d.pick(&v, 0, &m, landmark), Some(0));
            let (near, b) = at(100., 70.);
            assert_eq!(d.pick(&near, 0, &m, b), Some(0));
        }
    }

    /// A layer draws at its part's level, whatever its own history.
    #[test]
    fn layers_share_their_parts_level() {
        let m = mesh(5, 5);
        let mut d = entry(Fidelity::Automatic);
        let layer = PartInstance {
            drawn_over: Some(0),
            ..PartInstance::plain(DrawShape::Head, Vec3::ZERO, glam::Mat3::IDENTITY, Vec3::ONE)
        };
        d.set(1, &layer);
        let (v, b) = at(251.0, 70.0);
        assert_eq!(d.pick(&v, 0, &m, b), Some(1));
        let (v, b) = at(245.0, 70.0);
        assert_eq!(d.pick(&v, 1, &m, b), Some(1));
        assert_eq!(d.pick(&v, 1, &m, Aabb::EMPTY), None);
    }

    #[cfg(feature = "hlod-lab")]
    #[test]
    fn grouped_spans_preserve_slots_and_owner_history_across_camera_cuts() {
        let mesh = mesh(5, 3);
        let key = BatchKey {
            shape: DrawShape::Head,
            images: Default::default(),
            double_sided: false,
        };
        let mut batches = Batches::default();
        let mut scalar = Detail::default();
        let mut grouped = Detail::default();
        for i in 0..64 {
            let mut part = PartInstance::plain(
                key.shape,
                Vec3::new((i % 4) as f32, 0., 0.),
                glam::Mat3::IDENTITY,
                Vec3::ONE,
            );
            part.fidelity = match i {
                16..32 => Fidelity::Precise,
                32..48 => Fidelity::Automatic,
                _ => Fidelity::Performance,
            };
            if i >= 48 {
                part.drawn_over = Some(i - 48);
            }
            scalar.set(i, &part);
            grouped.set(i, &part);
            let instance = Instance::new(&part, (Vec3::splat(-1.), Vec3::ONE), [0; 3]);
            batches.occupy(0, key, i as u32, instance);
        }
        batches.vacate(0, 35);
        batches.refit();
        let (_, range, ..) = batches.draw(0);
        let clipped = range.start + 2..range.end - 1;
        let mut fast = 0;
        for step in [251., 245., 236., 3001., 2999., 180., 6000.] {
            if step == 180. {
                for _ in 0..120 {
                    for d in [&mut scalar, &mut grouped] {
                        d.governor.sample(0.025, 500_000);
                    }
                }
            }
            let (view, _) = at(step, 70.);
            let spans = |detail: &Detail, groups| {
                let mut spans = Vec::new();
                let count = detail.spans(
                    &view,
                    &mesh,
                    clipped.clone(),
                    groups,
                    |at| batches.picked(0, at),
                    |level, span| spans.push((level, span)),
                );
                (spans, count)
            };
            let (expected, _) = spans(&scalar, None);
            let (actual, count) = spans(&grouped, batches.group_source(0));
            assert_eq!(actual, expected, "camera at {step}");
            fast += count;
            for (a, b) in scalar.levels.iter().zip(&grouped.levels) {
                assert_eq!(a.load(Ordering::Relaxed), b.load(Ordering::Relaxed));
            }
        }
        assert!(fast > 7, "resolve more than the Precise group");
    }

    #[cfg(feature = "hlod-lab")]
    #[test]
    fn mixed_fidelity_threshold_and_landmark_groups_fall_back_to_exact_picks() {
        let mesh = mesh(5, 3);
        let mut d = entry(Fidelity::Performance);
        let mut part =
            PartInstance::plain(DrawShape::Head, Vec3::ZERO, glam::Mat3::IDENTITY, Vec3::ONE);
        part.fidelity = Fidelity::Automatic;
        d.set(1, &part);
        let (v, mut b) = at(251., 70.);
        assert_eq!(d.group_level(&v, &mesh, &[0, 0, 0, 1], b), None);
        b.max.z += 5.;
        assert_eq!(d.group_level(&v, &mesh, &[0; 4], b), None);
        for _ in 0..120 {
            d.governor.sample(0.025, 500_000);
        }
        let (v, _) = at(190., 70.);
        let landmark = Aabb {
            min: Vec3::splat(-20.),
            max: Vec3::splat(20.),
        };
        assert_eq!(d.group_level(&v, &mesh, &[0; 4], landmark), None);
    }
}
