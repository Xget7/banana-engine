//! Geometry shared by search, simplification and dynamic obstruction checks.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::sync::Arc;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Filter, Physics, Region, part_box, part_shape, workspace_parts};
use rook_types::{CFrame, PartShape};
use rustc_hash::FxHashSet;

use super::links::Link;
use super::mesh::DEFAULT_RADIUS;
use super::modifiers::{self, Modifier};
use super::search::Route;
use super::{Action, Agent};

pub(super) mod footprint;

pub(super) const STEP: f32 = 0.5;
const SUPPORT_REACH: f32 = 65.0;
const LINE_REACH: f32 = 1.0;
const FLAT_EPSILON: f32 = 1e-4;
pub(super) const TILE: f32 = 64.0;

#[derive(Clone, Copy, Debug)]
struct Rect {
    lo: Vec2,
    hi: Vec2,
}

impl Rect {
    fn contains(&self, p: Vec2) -> bool {
        self.lo.cmple(p).all() && p.cmple(self.hi).all()
    }

    // Intersect the line's x and z parameter intervals. Merely touching
    // the edge is allowed. A bounding rectangle over a diagonal would
    // wrongly report obstructions well away from the segment.
    fn intersects(&self, a: Vec2, b: Vec2) -> bool {
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        for axis in 0..2 {
            let d = b[axis] - a[axis];
            if d == 0.0 {
                if a[axis] <= self.lo[axis] || a[axis] >= self.hi[axis] {
                    return false;
                }
            } else {
                let t0 = (self.lo[axis] - a[axis]) / d;
                let t1 = (self.hi[axis] - a[axis]) / d;
                enter = enter.max(t0.min(t1));
                exit = exit.min(t0.max(t1));
            }
        }
        enter < exit
    }
}

// Project onto the block's local horizontal axes. Its world bounding
// box includes empty corners when the block is rotated.
fn project(axis: Vec2, p: Vec2) -> Vec2 {
    Vec2::new(axis.dot(p), axis.perp_dot(p))
}

fn coordinate_ulp(value: f32) -> f64 {
    let magnitude = value.abs();
    let next = magnitude.next_up();
    if next.is_finite() {
        f64::from(next - magnitude)
    } else {
        f64::from(magnitude) * f64::from(f32::EPSILON)
    }
}

#[cfg(test)]
pub(super) fn upright_contains(dom: &Dom, part: InstanceId, point: Vec2) -> Option<bool> {
    Some(footprint::Footprint::of(dom, part)?.contains_strict(point))
}

#[derive(Clone, Copy)]
struct Wall {
    axis: Vec2,
    area: Rect,
}

impl Wall {
    fn corners(&self, grow: f32) -> [Vec2; 4] {
        let (lo, hi) = (self.area.lo - grow, self.area.hi + grow);
        [lo, Vec2::new(hi.x, lo.y), Vec2::new(lo.x, hi.y), hi]
            .map(|q| self.axis * q.x + self.axis.perp() * q.y)
    }

    fn covers(&self, p: Vec2) -> bool {
        let q = project(self.axis, p);
        self.area.lo.cmplt(q).all() && q.cmplt(self.area.hi).all()
    }

    fn overlaps_cell(&self, lo: Vec2) -> bool {
        let hi = lo + Vec2::ONE;
        let turned =
            [lo, Vec2::new(hi.x, lo.y), Vec2::new(lo.x, hi.y), hi].map(|p| project(self.axis, p));
        let Rect { lo: a, hi: b } = self.area;
        let own = [a, Vec2::new(b.x, a.y), Vec2::new(a.x, b.y), b]
            .map(|q| self.axis * q.x + self.axis.perp() * q.y);
        let apart = |points: [Vec2; 4], lo: Vec2, hi: Vec2| {
            let least = points.into_iter().reduce(Vec2::min).unwrap_or(lo);
            let most = points.into_iter().reduce(Vec2::max).unwrap_or(hi);
            least.cmpge(hi).any() || most.cmple(lo).any()
        };
        !apart(turned, a, b) && !apart(own, lo, hi)
    }

    fn world(area: Rect) -> Self {
        Self {
            axis: Vec2::X,
            area,
        }
    }

    fn contains(&self, p: Vec2) -> bool {
        if self.axis == Vec2::X {
            self.area.contains(p)
        } else {
            self.area.contains(project(self.axis, p))
        }
    }

    fn intersects(&self, a: Vec2, b: Vec2) -> bool {
        if self.axis == Vec2::X {
            self.area.intersects(a, b)
        } else {
            self.area
                .intersects(project(self.axis, a), project(self.axis, b))
        }
    }
}

const WHOLE_STUD_SLACK: f32 = 1e-3;
const KEPT_STEP: f32 = 1.0 + 1e-3;
const OFF_EDGE: f32 = 1e-3;
const EDGE_TIE: f64 = 1e-3;
const CELL_SLACK: f32 = 1e-3;
const PULL_MARGIN: f32 = 0.5;
const CORNER_SLACK: f32 = 1e-3;

#[derive(Clone, Copy, Debug)]
struct Surface {
    axis: Vec2,
    area: Rect,
    top: f32,
    anchor: Vec2,
    local: Rect,
}

impl Surface {
    fn nearest(&self, p: Vec2) -> Vec2 {
        let (axis, anchor) = (self.axis.as_dvec2(), self.anchor.as_dvec2());
        let offset = p.as_dvec2() - anchor;
        let q = glam::DVec2::new(axis.dot(offset), axis.perp_dot(offset))
            .clamp(self.local.lo.as_dvec2(), self.local.hi.as_dvec2());
        (anchor + axis * q.x + axis.perp() * q.y).as_vec2()
    }

    fn edges(&self, p: Vec2) -> [(f64, Vec2, Vec2); 4] {
        let (axis, anchor) = (self.axis.as_dvec2(), self.anchor.as_dvec2());
        let offset = p.as_dvec2() - anchor;
        let q = glam::DVec2::new(axis.dot(offset), axis.perp_dot(offset));
        let (lo, hi) = (self.local.lo.as_dvec2(), self.local.hi.as_dvec2());
        let world = |side: glam::DVec2| axis * side.x + axis.perp() * side.y;
        [
            (q.y - lo.y, glam::DVec2::new(q.x, lo.y), glam::DVec2::NEG_Y),
            (q.x - lo.x, glam::DVec2::new(lo.x, q.y), glam::DVec2::NEG_X),
            (hi.y - q.y, glam::DVec2::new(q.x, hi.y), glam::DVec2::Y),
            (hi.x - q.x, glam::DVec2::new(hi.x, q.y), glam::DVec2::X),
        ]
        .map(|(depth, edge, out)| {
            (
                depth,
                (anchor + world(edge)).as_vec2(),
                world(out).as_vec2(),
            )
        })
    }

    fn contains(&self, p: Vec2) -> bool {
        if self.local.lo.x > self.local.hi.x || self.local.lo.y > self.local.hi.y {
            return false;
        }
        let ax = self.axis.x as f64;
        let ay = self.axis.y as f64;
        let px = p.x as f64 - self.anchor.x as f64;
        let py = p.y as f64 - self.anchor.y as f64;
        let q = glam::DVec2::new(ax * px + ay * py, ax * py - ay * px);
        if !q.x.is_finite() || !q.y.is_finite() {
            return false;
        }
        let ulp_x = coordinate_ulp(p.x.abs().max(self.anchor.x.abs()));
        let ulp_y = coordinate_ulp(p.y.abs().max(self.anchor.y.abs()));
        let ax = ax.abs();
        let ay = ay.abs();
        let axis_error = ((ax * ax + ay * ay) - 1.0).abs();
        let scale_x = f64::from(self.local.lo.x.abs().max(self.local.hi.x.abs())).max(q.x.abs());
        let scale_y = f64::from(self.local.lo.y.abs().max(self.local.hi.y.abs())).max(q.y.abs());
        let tolerance_x = 0.5 * (ax * ulp_x + ay * ulp_y)
            + axis_error * scale_x
            + coordinate_ulp(self.local.lo.x.abs().max(self.local.hi.x.abs()));
        let tolerance_y = 0.5 * (ax * ulp_y + ay * ulp_x)
            + axis_error * scale_y
            + coordinate_ulp(self.local.lo.y.abs().max(self.local.hi.y.abs()));
        q.x >= self.local.lo.x as f64 - tolerance_x
            && q.x <= self.local.hi.x as f64 + tolerance_x
            && q.y >= self.local.lo.y as f64 - tolerance_y
            && q.y <= self.local.hi.y as f64 + tolerance_y
    }

    fn contains_clear(&self, p: Vec2) -> bool {
        self.contains(p)
    }

    fn bias(&self, p: Vec2) -> Vec2 {
        let q = project(self.axis, p);
        let perp = Vec2::new(-self.axis.y, self.axis.x);
        let mut bias = Vec2::ZERO;
        if q.x == self.area.lo.x {
            bias += self.axis;
        } else if q.x == self.area.hi.x {
            bias -= self.axis;
        }
        if q.y == self.area.lo.y {
            bias += perp;
        } else if q.y == self.area.hi.y {
            bias -= perp;
        }
        bias
    }
}

fn measured_material_rank(material: &str) -> u8 {
    match material {
        "Wood" => 4,
        "Grass" => 3,
        "Plastic" => 2,
        "Concrete" => 1,
        _ => 0,
    }
}

fn material_order(material: &str) -> (u8, &str) {
    (measured_material_rank(material), material)
}

fn axis_aligned(surface: &Surface) -> bool {
    surface.axis.x == 0.0 || surface.axis.y == 0.0
}

fn overlaps_open_cell(surface: &Surface, cell: &Rect) -> bool {
    let corners = [
        cell.lo,
        Vec2::new(cell.hi.x, cell.lo.y),
        Vec2::new(cell.lo.x, cell.hi.y),
        cell.hi,
    ];
    let first = project(surface.axis, corners[0]);
    let mut lo = first;
    let mut hi = first;
    for corner in corners.into_iter().skip(1) {
        let projected = project(surface.axis, corner);
        lo = lo.min(projected);
        hi = hi.max(projected);
    }
    surface.area.lo.x < hi.x
        && lo.x < surface.area.hi.x
        && surface.area.lo.y < hi.y
        && lo.y < surface.area.hi.y
}

// Merge only coplanar strips with a common full edge. The union stays
// rectangular, so testing both endpoints covers the entire segment.
// Join the tiles before insetting the perimeter for the agent's footprint.
fn join_tiles(tiles: &mut Vec<Surface>, radius: f32) {
    for axis in 0..2 {
        let cross = 1 - axis;
        tiles.sort_unstable_by(|a, b| {
            a.top
                .total_cmp(&b.top)
                .then_with(|| a.axis.x.total_cmp(&b.axis.x))
                .then_with(|| a.axis.y.total_cmp(&b.axis.y))
                .then_with(|| a.area.lo[cross].total_cmp(&b.area.lo[cross]))
                .then_with(|| a.area.hi[cross].total_cmp(&b.area.hi[cross]))
                .then_with(|| a.area.lo[axis].total_cmp(&b.area.lo[axis]))
        });
        tiles.dedup_by(|next, prev| {
            if next.top != prev.top
                || next.axis != prev.axis
                || next.area.lo[cross] != prev.area.lo[cross]
                || next.area.hi[cross] != prev.area.hi[cross]
                || next.area.lo[axis] > prev.area.hi[axis]
            {
                return false;
            }
            let ax = prev.axis.x as f64;
            let ay = prev.axis.y as f64;
            let dx = next.anchor.x as f64 - prev.anchor.x as f64;
            let dy = next.anchor.y as f64 - prev.anchor.y as f64;
            let shift = Vec2::new((ax * dx + ay * dy) as f32, (ax * dy - ay * dx) as f32);
            prev.area.hi[axis] = prev.area.hi[axis].max(next.area.hi[axis]);
            prev.local.lo[axis] = prev.local.lo[axis].min(next.local.lo[axis] + shift[axis]);
            prev.local.hi[axis] = prev.local.hi[axis].max(next.local.hi[axis] + shift[axis]);
            true
        });
    }
    for tile in tiles {
        tile.area.lo += radius;
        tile.area.hi -= radius;
        tile.local.lo += radius;
        tile.local.hi -= radius;
    }
}

const COVERAGE_AXIS_EPSILON: f32 = 1e-5;

#[derive(Clone, Copy, Debug)]
struct CoverageRect {
    top: f32,
    lo: Vec2,
    hi: Vec2,
    merged: bool,
}

fn axis_aligned_world_rect(surface: &Surface) -> Option<Rect> {
    let ax = surface.axis.x;
    let ay = surface.axis.y;
    let (forward, sideways) =
        if ax.abs() <= COVERAGE_AXIS_EPSILON && ay.abs() >= 1.0 - COVERAGE_AXIS_EPSILON {
            let sign = if ay >= 0.0 { 1.0 } else { -1.0 };
            (Vec2::new(0.0, sign), Vec2::new(-sign, 0.0))
        } else if ay.abs() <= COVERAGE_AXIS_EPSILON && ax.abs() >= 1.0 - COVERAGE_AXIS_EPSILON {
            let sign = if ax >= 0.0 { 1.0 } else { -1.0 };
            (Vec2::new(sign, 0.0), Vec2::new(0.0, sign))
        } else {
            return None;
        };
    let point = |x: f32, y: f32| surface.anchor + forward * x + sideways * y;
    let corners = [
        point(surface.local.lo.x, surface.local.lo.y),
        point(surface.local.lo.x, surface.local.hi.y),
        point(surface.local.hi.x, surface.local.lo.y),
        point(surface.local.hi.x, surface.local.hi.y),
    ];
    let mut lo = corners[0];
    let mut hi = corners[0];
    for corner in corners.into_iter().skip(1) {
        lo = lo.min(corner);
        hi = hi.max(corner);
    }
    (lo.is_finite() && hi.is_finite() && lo.cmple(hi).all()).then_some(Rect { lo, hi })
}

fn raster_continuous(left_hi: f32, right_lo: f32) -> bool {
    if !left_hi.is_finite() || !right_lo.is_finite() {
        return false;
    }
    if right_lo <= left_hi {
        return true;
    }
    f64::from(right_lo).floor() <= f64::from(left_hi).ceil()
}

fn coverage_surface(top: f32, area: Rect) -> Surface {
    Surface {
        axis: Vec2::X,
        area,
        top,
        anchor: Vec2::ZERO,
        local: area,
    }
}

fn merge_coverage_axis(rects: &mut Vec<CoverageRect>, axis: usize) -> bool {
    if rects.len() < 2 {
        return false;
    }
    let cross = 1 - axis;
    rects.sort_by(|a, b| {
        a.top
            .total_cmp(&b.top)
            .then_with(|| a.lo[cross].total_cmp(&b.lo[cross]))
            .then_with(|| a.hi[cross].total_cmp(&b.hi[cross]))
            .then_with(|| a.lo[axis].total_cmp(&b.lo[axis]))
            .then_with(|| a.hi[axis].total_cmp(&b.hi[axis]))
    });
    let mut merged_rects: Vec<CoverageRect> = Vec::with_capacity(rects.len());
    let mut changed = false;
    for rect in rects.iter().copied() {
        if let Some(last) = merged_rects.last_mut() {
            let aligned = last.top.total_cmp(&rect.top) == Ordering::Equal
                && last.lo[cross] == rect.lo[cross]
                && last.hi[cross] == rect.hi[cross];
            if aligned && raster_continuous(last.hi[axis], rect.lo[axis]) {
                last.hi[axis] = last.hi[axis].max(rect.hi[axis]);
                last.merged = true;
                changed = true;
                continue;
            }
        }
        merged_rects.push(rect);
    }
    *rects = merged_rects;
    changed
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Support {
    pub(super) top: f32,
    pub(super) material: &'static str,
    pub(super) shaped: Option<f32>,
}

impl Support {
    pub(super) fn height(&self) -> f32 {
        self.shaped.unwrap_or(self.top)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SnapshotPart {
    pub(super) id: InstanceId,
    cframe: CFrame,
    raw_size: Option<Vec3>,
    box_size: Option<Vec3>,
    pub(super) lo: Vec3,
    pub(super) hi: Vec3,
    has_box: bool,
    is_part: bool,
    shape: PartShape,
    pub(super) material: &'static str,
    surface: Option<Surface>,
    footprint: Option<footprint::Footprint>,
    moved: bool,
    settled: Vec3,
}

impl SnapshotPart {
    pub(super) fn capture_in(
        dom: &Dom,
        id: InstanceId,
        region: NavigationRegion,
        moved: bool,
    ) -> Option<Self> {
        let cframe = dom
            .cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        let raw_size = dom.vector3_property(id, "Size")?;
        if !raw_size.is_finite() || !cframe.position.is_finite() || !cframe.rotation.is_finite() {
            return None;
        }
        let size = raw_size.max(Vec3::splat(0.001));
        if !oriented_box_touches(cframe, size, region.min, region.max) {
            return None;
        }
        Some(Self {
            moved,
            ..Self::capture(dom, id)
        })
    }

    fn touches(&self, region: NavigationRegion) -> bool {
        self.box_size
            .is_some_and(|size| oriented_box_touches(self.cframe, size, region.min, region.max))
    }

    pub(super) fn capture(dom: &Dom, id: InstanceId) -> Self {
        let cframe = dom
            .cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        let raw_size = dom.vector3_property(id, "Size");
        let box_size = raw_size.filter(|size| {
            size.is_finite() && cframe.position.is_finite() && cframe.rotation.is_finite()
        });
        let has_box = box_size.is_some();
        let box_size = box_size.map(|size| size.max(Vec3::splat(0.001)));
        let (lo, hi) = box_size.map_or((Vec3::ZERO, Vec3::ZERO), |size| {
            let reach = cframe.box_reach(size);
            (cframe.position - reach, cframe.position + reach)
        });
        let is_part = dom.is_a(id, "Part");
        let shape = part_shape(dom, id);
        let material = dom.enum_item_property(id, "Material").unwrap_or("Plastic");
        let surface = has_box.then(|| horizontal_surface(dom, id, hi.y)).flatten();
        let footprint = footprint::Footprint::of(dom, id);
        Self {
            id,
            cframe,
            raw_size,
            box_size,
            lo,
            hi,
            has_box,
            is_part,
            shape,
            material,
            surface,
            footprint,
            moved: false,
            settled: cframe.position,
        }
    }

    fn upright_block(&self) -> bool {
        self.is_part
            && self.shape == PartShape::Block
            && self.cframe == { CFrame::from_position(self.cframe.position) }
    }

    fn piece(&self, lo: Vec3, hi: Vec3) -> Self {
        let center = (lo + hi) * 0.5;
        let size = hi - lo;
        let half = size.xz() * 0.5;
        let flat = Rect {
            lo: center.xz() - half,
            hi: center.xz() + half,
        };
        Self {
            cframe: CFrame::from_position(center),
            raw_size: Some(size),
            box_size: Some(size),
            lo,
            hi,
            surface: self.surface.map(|_| Surface {
                axis: Vec2::X,
                area: flat,
                top: hi.y,
                anchor: center.xz(),
                local: Rect {
                    lo: -half,
                    hi: half,
                },
            }),
            footprint: self
                .footprint
                .map(|_| footprint::Footprint::upright(center.xz(), half)),
            settled: center + (self.settled - self.cframe.position),
            ..*self
        }
    }

    fn without(&self, hole: &Self) -> Option<Vec<Self>> {
        let from = hole.lo.with_y((hole.lo.y + WHOLE_STUD_SLACK).floor());
        let apart = self.lo.cmpge(hole.hi).any() || from.cmpge(self.hi).any();
        if apart
            || self.hi.y <= from.y + modifiers::ENCLOSED
            || !self.upright_block()
            || !hole.upright_block()
        {
            return None;
        }
        let (mut lo, mut hi) = (self.lo, self.hi);
        let mut pieces = Vec::new();
        for axis in [1, 0, 2] {
            if lo[axis] < from[axis] {
                let mut top = hi;
                top[axis] = from[axis];
                pieces.push(self.piece(lo, top));
                lo[axis] = from[axis];
            }
            if hole.hi[axis] < hi[axis] {
                let mut bottom = lo;
                bottom[axis] = hole.hi[axis];
                pieces.push(self.piece(bottom, hi));
                hi[axis] = hole.hi[axis];
            }
        }
        Some(pieces)
    }

    pub(super) fn boxed(&self) -> Option<(Vec3, Vec3)> {
        self.has_box.then_some((self.lo, self.hi))
    }

    pub(super) fn cframe(&self) -> CFrame {
        self.cframe
    }

    pub(super) fn raw_size(&self) -> Option<Vec3> {
        self.raw_size
    }

    pub(super) fn is_part(&self) -> bool {
        self.is_part
    }

    pub(super) fn shape(&self) -> PartShape {
        self.shape
    }

    pub(super) fn upright_contains_point(&self, point: Vec2) -> Option<bool> {
        Some(self.footprint?.contains_strict(point))
    }

    pub(super) fn upright_reaches_point(&self, point: Vec2) -> Option<bool> {
        Some(self.footprint?.contains(point))
    }

    pub(super) fn is_level(&self) -> bool {
        self.surface.is_some()
    }

    fn walled(&self, height: f32) -> Self {
        let rise = Vec3::Y * height;
        let mut cframe = self.cframe;
        cframe.position += rise * 0.5;
        Self {
            cframe,
            raw_size: self.raw_size.map(|size| size + rise),
            box_size: self.box_size.map(|size| size + rise),
            hi: self.hi + rise,
            surface: None,
            ..*self
        }
    }

    fn drift(&self, old: &Self) -> f32 {
        (self.cframe.position - old.settled).length()
    }

    fn same_configuration(&self, other: &Self) -> bool {
        self.id == other.id
            && self.is_part == other.is_part
            && self.shape == other.shape
            && self.material == other.material
            && self.has_box == other.has_box
            && same_size(self.raw_size, other.raw_size)
            && rotation_bits(self.cframe.rotation) == rotation_bits(other.cframe.rotation)
    }
}

fn same_size(first: Option<Vec3>, second: Option<Vec3>) -> bool {
    match (first, second) {
        (Some(a), Some(b)) => {
            a.x.to_bits() == b.x.to_bits()
                && a.y.to_bits() == b.y.to_bits()
                && a.z.to_bits() == b.z.to_bits()
        }
        (None, None) => true,
        _ => false,
    }
}

fn rotation_bits(rotation: glam::Mat3) -> [u32; 9] {
    let columns = rotation.to_cols_array();
    let mut bits = [0; 9];
    for (slot, value) in bits.iter_mut().zip(columns) {
        *slot = value.to_bits();
    }
    bits
}

fn oriented_box_touches(cframe: CFrame, size: Vec3, min: Vec3, max: Vec3) -> bool {
    let center = cframe.position;
    let half = size * 0.5;
    let region_center = (min + max) * 0.5;
    let region_half = (max - min) * 0.5;
    let axes = [
        cframe.rotation.x_axis,
        cframe.rotation.y_axis,
        cframe.rotation.z_axis,
    ];
    let delta = center - region_center;
    let test = |axis: Vec3| {
        let length = axis.length();
        if !length.is_finite() || length <= 1e-8 {
            return true;
        }
        let direction = axis / length;
        let region_radius = region_half.abs().dot(direction.abs());
        let part_radius = half.x * direction.dot(axes[0]).abs()
            + half.y * direction.dot(axes[1]).abs()
            + half.z * direction.dot(axes[2]).abs();
        delta.dot(direction).abs() <= region_radius + part_radius
    };
    for axis in [Vec3::X, Vec3::Y, Vec3::Z, axes[0], axes[1], axes[2]] {
        if !test(axis) {
            return false;
        }
    }
    for part_axis in axes {
        for world_axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            if !test(part_axis.cross(world_axis)) {
                return false;
            }
        }
    }
    true
}

pub(super) fn lies_on(top: f32, floor: f32) -> bool {
    (0.0..=1.0).contains(&(top.ceil() - floor.ceil()))
}

pub(super) enum WorldChange {
    Structural,
    FirstMove,
    Translation(f32),
}

const REGION_HORIZONTAL_MARGIN: f32 = 65.0;
const REGION_BELOW_MARGIN: f32 = 68.0;
pub(super) const REGION_ABOVE_MARGIN: f32 = 133.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NavigationRegion {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
}

impl NavigationRegion {
    pub(super) fn intersection(self, other: Self) -> Option<Self> {
        let min = self.min.max(other.min);
        let max = self.max.min(other.max);
        min.cmple(max).all().then_some(Self { min, max })
    }

    fn touches(self, part: &SnapshotPart) -> bool {
        part.touches(self)
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

fn navigation_part(dom: &Dom, id: InstanceId) -> bool {
    dom.bool_property(id, "CanCollide") != Some(false)
        && !modifiers::passes_through(dom, id)
        && (dom.bool_property(id, "Anchored") == Some(true)
            || !dom.parent(id).is_some_and(|parent| {
                dom.is_a(parent, "Model")
                    && dom.find_first_child_of_class(parent, "Humanoid").is_some()
            }))
}

pub(super) fn query_region(
    dom: &Dom,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    links: &[Link],
) -> NavigationRegion {
    let horizontal = agent.radius + REGION_HORIZONTAL_MARGIN;
    let low = start.min(finish);
    let high = start.max(finish);
    let base = NavigationRegion {
        min: Vec3::new(
            low.x - horizontal,
            low.y - REGION_BELOW_MARGIN,
            low.z - horizontal,
        ),
        max: Vec3::new(
            high.x + horizontal,
            high.y + REGION_ABOVE_MARGIN + agent.height,
            high.z + horizontal,
        ),
    };
    let ends: Vec<NavigationRegion> = links
        .iter()
        .flat_map(Link::ends)
        .map(|end| NavigationRegion {
            min: end - Vec3::new(horizontal, REGION_BELOW_MARGIN, horizontal),
            max: end + Vec3::new(horizontal, REGION_ABOVE_MARGIN + agent.height, horizontal),
        })
        .collect();
    let mut region = ends.iter().copied().fold(base, NavigationRegion::union);
    for id in workspace_parts(dom) {
        if !navigation_part(dom, id) {
            continue;
        }
        let cframe = dom
            .cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        let Some(raw_size) = dom.vector3_property(id, "Size") else {
            continue;
        };
        if !raw_size.is_finite() || !cframe.position.is_finite() || !cframe.rotation.is_finite() {
            continue;
        }
        let size = raw_size.max(Vec3::splat(0.001));
        let mut near = std::iter::once(&base).chain(&ends);
        if !near.any(|area| oriented_box_touches(cframe, size, area.min, area.max)) {
            continue;
        }
        let reach = cframe.box_reach(size);
        let lo = cframe.position - reach;
        let hi = cframe.position + reach;
        region = region.union(NavigationRegion {
            min: Vec3::new(
                lo.x - horizontal,
                lo.y - REGION_BELOW_MARGIN,
                lo.z - horizontal,
            ),
            max: Vec3::new(
                hi.x + horizontal,
                hi.y + REGION_ABOVE_MARGIN + agent.height,
                hi.z + horizontal,
            ),
        });
    }
    region
}

#[derive(Clone, Debug, Default)]
pub(super) struct NavSnapshot {
    parts: Vec<SnapshotPart>,
    modifiers: Vec<Modifier>,
    links: Vec<Link>,
}

impl NavSnapshot {
    #[cfg(test)]
    pub(super) fn capture(dom: &Dom) -> Self {
        let mut ids = workspace_parts(dom);
        ids.retain(|&id| navigation_part(dom, id));
        ids.sort_unstable();
        let parts = ids
            .into_iter()
            .map(|id| SnapshotPart::capture(dom, id))
            .collect();
        Self::opened(
            parts,
            modifiers::capture(dom, None, &[]),
            super::links::capture(dom),
        )
    }

    pub(super) fn capture_region(
        dom: &Dom,
        region: NavigationRegion,
        moved: &FxHashSet<InstanceId>,
        links: Vec<Link>,
        kept: &[(InstanceId, modifiers::Built)],
    ) -> Self {
        let mut ids = workspace_parts(dom);
        ids.retain(|&id| navigation_part(dom, id));
        ids.sort_unstable();
        let parts = ids
            .into_iter()
            .filter_map(|id| SnapshotPart::capture_in(dom, id, region, moved.contains(&id)))
            .collect();
        Self::opened(parts, modifiers::capture(dom, Some(region), kept), links)
    }

    fn opened(mut parts: Vec<SnapshotPart>, modifiers: Vec<Modifier>, links: Vec<Link>) -> Self {
        if !modifiers.is_empty() {
            parts.retain(|part| {
                !modifiers
                    .iter()
                    .any(|modifier| modifier.passes(part.id) || modifier.encloses(part.lo, part.hi))
            });
            for hole in modifiers.iter().filter_map(Modifier::opening) {
                parts = parts
                    .into_iter()
                    .flat_map(|part| part.without(hole).unwrap_or_else(|| vec![part]))
                    .collect();
            }
        }
        Self {
            parts,
            modifiers,
            links,
        }
    }

    pub(super) fn parts(&self) -> &[SnapshotPart] {
        &self.parts
    }

    pub(super) fn modifiers(&self) -> &[Modifier] {
        &self.modifiers
    }

    pub(super) fn links(&self) -> &[Link] {
        &self.links
    }

    pub(super) fn label_at(&self, point: Vec3, agent: &Agent) -> Option<&Arc<str>> {
        self.modifiers
            .iter()
            .filter(|modifier| modifier.marks(point))
            .filter_map(Modifier::label)
            .find(|label| agent.rate(label).is_finite())
    }

    pub(super) fn rate_at(&self, point: Vec3, agent: &Agent) -> f32 {
        let material = || {
            self.parts
                .iter()
                .filter(|part| lies_on(part.hi.y, point.y))
                .filter(|part| part.upright_contains_point(point.xz()) == Some(true))
                .max_by(|a, b| a.hi.y.total_cmp(&b.hi.y))
                .map(|part| part.material)
        };
        let rate = match self.label_at(point, agent) {
            Some(label) => agent.rate(label),
            None => material().map_or(1.0, |material| agent.rate(material)),
        };
        if rate.is_finite() { rate } else { 1.0 }
    }

    pub(super) fn keep_to_allowed(
        &self,
        ends: [Vec3; 2],
        agent: &Agent,
    ) -> Option<(Self, [Vec3; 2], [Option<Vec3>; 2])> {
        if agent.costs.is_empty() {
            return None;
        }
        let surfaces: Vec<(Surface, bool)> = self
            .parts
            .iter()
            .filter_map(|part| Some((part.surface?, self.part_rate(part.id, agent).is_finite())))
            .collect();
        let under = |at: Vec2, height: f32| {
            surfaces
                .iter()
                .filter(|(surface, ..)| {
                    (height - surface.top.ceil()).abs() < SUPPORT_REACH && surface.contains(at)
                })
                .max_by(|a, b| a.0.top.total_cmp(&b.0.top))
        };
        let mut refused = None;
        let mut left = [None; 2];
        let mut side = 0;
        let [start, finish] = ends.map(|end| {
            let index = side;
            side += 1;
            let Some(&(ground, false)) = under(end.xz(), end.y) else {
                return Some(end);
            };
            refused = Some(ground.top);
            let floor = surfaces
                .iter()
                .filter(|(below, allowed)| {
                    *allowed && below.top < ground.top - FLAT_EPSILON && below.contains(end.xz())
                })
                .map(|(below, _)| below.top)
                .max_by(f32::total_cmp);
            if let Some(floor) = floor {
                let level = if ground.top - floor <= KEPT_STEP {
                    ground.top
                } else {
                    floor
                };
                let mut nearest: Option<(f64, Vec2, Vec2)> = None;
                for (depth, edge, out) in ground.edges(end.xz()) {
                    let beyond = edge + out * OFF_EDGE;
                    if under(beyond, end.y).is_some_and(|&(_, allowed)| allowed)
                        && nearest.is_none_or(|(best, ..)| depth < best - EDGE_TIE)
                    {
                        nearest = Some((depth, edge, beyond));
                    }
                }
                let (_, edge, beyond) = nearest?;
                left[index] = Some(Vec3::new(edge.x, level.ceil(), edge.y));
                let height = if level == floor { floor } else { end.y };
                return Some(Vec3::new(beyond.x, height, beyond.y));
            }
            surfaces
                .iter()
                .filter(|(surface, allowed)| {
                    *allowed && (surface.top.ceil() - ground.top.ceil()).abs() <= 1.0
                })
                .map(|(surface, _)| surface.nearest(end.xz()))
                .filter(|&at| under(at, end.y).is_some_and(|&(_, allowed)| allowed))
                .min_by(|a, b| {
                    a.distance_squared(end.xz())
                        .total_cmp(&b.distance_squared(end.xz()))
                })
                .map(|at| Vec3::new(at.x, end.y, at.y))
        });
        let moved = [start?, finish?];
        let ground = refused?;
        let stood = moved
            .iter()
            .filter_map(|end| under(end.xz(), end.y))
            .filter(|(_, allowed)| *allowed)
            .map(|(surface, _)| surface.top)
            .max_by(f32::total_cmp);
        let mut view = self.clone();
        view.parts.retain(|part| {
            self.part_rate(part.id, agent).is_finite()
                || part.surface.is_none_or(|refused| {
                    refused.top > ground + FLAT_EPSILON
                        || stood.is_none_or(|top| top <= refused.top + FLAT_EPSILON)
                })
        });
        Some((view, moved, left))
    }

    fn refused_material(&self, id: InstanceId, agent: &Agent) -> bool {
        !agent.costs.is_empty()
            && !self.part_rate(id, agent).is_finite()
            && !agent.rate(self.part_material(id)).is_finite()
    }

    fn patch_radius(&self, id: InstanceId, agent: &Agent) -> f32 {
        if self.refused_material(id, agent) && !agent.radius_explicit {
            DEFAULT_RADIUS
        } else {
            agent.radius
        }
    }

    pub(super) fn standing(&self, point: Vec3, agent: &Agent) -> Option<Route> {
        let (world, ground) = Geometry::read_supported_snapshot(self, point, point, agent, 0.0)?;
        let at = Vec3::new(point.x, ground, point.z);
        Some(Route {
            supports: vec![world.support(at)],
            points: vec![at],
            actions: vec![Action::Walk],
            cost: 0.0,
        })
    }

    fn regions(&self, agent: &Agent) -> Vec<(Modifier, f32)> {
        if agent.costs.is_empty() {
            return Vec::new();
        }
        self.modifiers
            .iter()
            .filter_map(|modifier| Some((modifier.clone(), agent.rate(modifier.label()?))))
            .collect()
    }

    pub(super) fn walled(&self, agent: &Agent) -> Cow<'_, Self> {
        let mut barred = self
            .modifiers
            .iter()
            .enumerate()
            .filter(|(index, modifier)| {
                modifier
                    .label()
                    .is_some_and(|label| !agent.rate(label).is_finite())
                    && !self.modifiers[..*index]
                        .iter()
                        .any(|earlier| !earlier.is_solid() && earlier.covers(modifier))
            })
            .map(|(_, modifier)| modifier)
            .map(Modifier::part)
            .peekable();
        if barred.peek().is_none() {
            return Cow::Borrowed(self);
        }
        let mut view = self.clone();
        for part in barred {
            view.parts.retain(|known| known.id != part.id);
            view.parts.push(part.walled(agent.height));
        }
        view.parts.sort_by_key(|part| part.id);
        Cow::Owned(view)
    }

    pub(super) fn parts_in_bounds(&self, min: Vec3, max: Vec3, limit: usize) -> Vec<&SnapshotPart> {
        let mut found = Vec::new();
        for part in &self.parts {
            let Some(size) = part.box_size else {
                continue;
            };
            if !oriented_box_touches(part.cframe, size, min, max) {
                continue;
            }
            found.push(part);
            if limit > 0 && found.len() >= limit {
                break;
            }
        }
        found
    }

    pub(super) fn bounds_of(&self, id: InstanceId) -> Option<(Vec3, Vec3)> {
        self.pieces(id)
            .iter()
            .map(|part| (part.lo, part.hi))
            .reduce(|(lo, hi), (other_lo, other_hi)| (lo.min(other_lo), hi.max(other_hi)))
    }

    pub(super) fn remove(&mut self, id: InstanceId) {
        self.parts.retain(|part| part.id != id);
    }

    pub(super) fn settle(&mut self, previous: &Self, threshold: f32) {
        for part in &mut self.parts {
            let kept = previous.pieces(part.id).iter().find(|old| {
                old.moved && part.same_configuration(old) && part.drift(old) < threshold
            });
            if let Some(old) = kept {
                part.settled = old.settled;
            }
        }
    }

    fn pieces(&self, id: InstanceId) -> &[SnapshotPart] {
        let from = self.parts.partition_point(|part| part.id < id);
        let count = self.parts[from..].partition_point(|part| part.id == id);
        &self.parts[from..from + count]
    }

    pub(super) fn since_region(&self, previous: &Self, region: NavigationRegion) -> WorldChange {
        let current_count = self
            .parts
            .iter()
            .filter(|part| part.touches(region))
            .count();
        let previous_count = previous
            .parts
            .iter()
            .filter(|part| part.touches(region))
            .count();
        if current_count != previous_count {
            return WorldChange::Structural;
        }
        let mut new_parts = self.parts.iter().filter(|part| part.touches(region));
        let mut old_parts = previous.parts.iter().filter(|part| part.touches(region));
        let mut maximum = 0.0f32;
        let mut first = false;
        for (current, old) in (&mut new_parts).zip(&mut old_parts) {
            if !current.same_configuration(old) {
                return WorldChange::Structural;
            }
            let delta = current.drift(old);
            if !delta.is_finite() {
                return WorldChange::Structural;
            }
            maximum = maximum.max(delta);
            first |= delta > 0.0 && !old.moved;
        }
        if first {
            return WorldChange::FirstMove;
        }
        WorldChange::Translation(maximum)
    }

    pub(super) fn merge_region(
        previous: &Self,
        current: &Self,
        region: NavigationRegion,
        overlap: NavigationRegion,
    ) -> Self {
        let mut parts: Vec<SnapshotPart> = previous
            .parts
            .iter()
            .filter(|part| region.touches(part))
            .copied()
            .chain(
                current
                    .parts
                    .iter()
                    .filter(|part| !overlap.touches(part))
                    .copied(),
            )
            .collect();
        parts.sort_by_key(|part| part.id);
        Self {
            parts,
            modifiers: current.modifiers.clone(),
            links: current.links.clone(),
        }
    }

    #[cfg(test)]
    pub(super) fn part(&self, id: InstanceId) -> Option<&SnapshotPart> {
        self.parts.iter().find(|part| part.id == id)
    }

    pub(super) fn part_material(&self, id: InstanceId) -> &'static str {
        self.parts
            .binary_search_by_key(&id, |part| part.id)
            .map_or("Plastic", |index| self.parts[index].material)
    }

    pub(super) fn part_rate(&self, id: InstanceId, agent: &Agent) -> f32 {
        if agent.costs.is_empty() {
            return 1.0;
        }
        let label = self
            .modifiers
            .iter()
            .filter(|modifier| modifier.paves(id))
            .find_map(Modifier::label);
        if let Some(label) = label {
            return agent.rate(label);
        }
        agent.rate(self.part_material(id))
    }
}

#[derive(Default)]
pub(super) struct Geometry {
    walls: Vec<Wall>,
    floors: Vec<Surface>,
    grounded_floors: Vec<Surface>,
    materials: Vec<(Surface, f32)>,
    regions: Vec<(Modifier, f32)>,
    supports: Vec<(Surface, &'static str)>,
    refused_corners: Vec<Vec2>,
}

fn horizontal_surface(dom: &Dom, part: InstanceId, top: f32) -> Option<Surface> {
    let cf = dom
        .cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    if !dom.is_a(part, "Part")
        || part_shape(dom, part) != PartShape::Block
        || cf.rotation.y_axis.xz().length_squared() > 1e-12
    {
        return None;
    }
    let size = dom.vector3_property(part, "Size")?;
    let axis = cf.rotation.x_axis.xz().normalize();
    let center = project(axis, cf.position.xz());
    let extent = size.xz() * 0.5;
    Some(Surface {
        axis,
        area: Rect {
            lo: center - extent,
            hi: center + extent,
        },
        top,
        anchor: cf.position.xz(),
        local: Rect {
            lo: -extent,
            hi: extent,
        },
    })
}

fn floor_surface(
    dom: &Dom,
    part: InstanceId,
    top: f32,
    agent: &Agent,
) -> Option<(Surface, &'static str)> {
    let material = dom
        .enum_item_property(part, "Material")
        .unwrap_or("Plastic");
    let cost = agent.costs.get(material).copied().unwrap_or(1.0);
    if !cost.is_finite() {
        return None;
    }
    Some((horizontal_surface(dom, part, top)?, material))
}

#[derive(Clone, Copy)]
struct EndpointSurface {
    surface: Surface,
    bottom: f32,
    supported: bool,
}

fn endpoint_support(blocks: &[EndpointSurface], p: Vec3, height: f32) -> Option<f32> {
    let point = p.xz();
    let mut covering = Vec::new();
    let mut bottoms = Vec::new();
    for &block in blocks {
        if !block.surface.contains(point) {
            continue;
        }
        covering.push(block);
        bottoms.push(block.bottom);
    }
    bottoms.sort_unstable_by(f32::total_cmp);
    let mut selected: Option<(f32, f32)> = None;
    for block in covering {
        if !block.supported {
            continue;
        }
        let surface = block.surface;
        let distance = (p.y - surface.top.ceil()).abs();
        if distance >= SUPPORT_REACH {
            continue;
        }
        let above = bottoms.partition_point(|&bottom| bottom <= surface.top + FLAT_EPSILON);
        if let Some(&bottom) = bottoms.get(above)
            && bottom.floor() - surface.top.ceil() < height
        {
            continue;
        }
        let better = match selected {
            None => true,
            Some((current_distance, current_top)) => {
                distance
                    .total_cmp(&current_distance)
                    .then_with(|| surface.top.total_cmp(&current_top))
                    == Ordering::Less
            }
        };
        if better {
            selected = Some((distance, surface.top));
        }
    }
    selected.map(|(_, top)| top)
}

#[cfg(test)]
fn nearest_support(surfaces: &[Surface], p: Vec3) -> Option<f32> {
    let mut selected: Option<(f32, f32)> = None;
    for surface in surfaces {
        if !surface.contains(p.xz()) {
            continue;
        }
        let distance = (p.y - surface.top.ceil()).abs();
        if distance >= SUPPORT_REACH {
            continue;
        }
        let better = match selected {
            None => true,
            Some((current_distance, current_top)) => {
                distance
                    .total_cmp(&current_distance)
                    .then_with(|| surface.top.total_cmp(&current_top))
                    == Ordering::Less
            }
        };
        if better {
            selected = Some((distance, surface.top));
        }
    }
    selected.map(|(_, top)| top)
}

impl Geometry {
    fn build(dom: &Dom, parts: &[InstanceId], ground: f32, agent: &Agent) -> Self {
        let mut geometry = Self::default();
        for &part in parts {
            let Some((lo, hi)) = part_box(dom, part) else {
                continue;
            };
            if (hi.y - ground).abs() <= STEP {
                let material = dom
                    .enum_item_property(part, "Material")
                    .unwrap_or("Plastic");
                let cost = agent.costs.get(material).copied().unwrap_or(1.0);
                if cost.is_finite() {
                    let Some((surface, material)) = floor_surface(dom, part, hi.y, agent) else {
                        continue;
                    };
                    geometry.floors.push(surface);
                    geometry.supports.push((surface, material));
                    if !agent.costs.is_empty() {
                        geometry.materials.push((surface, cost));
                    }
                    continue;
                }
            } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
                continue;
            }
            let world = Rect {
                lo: lo.xz() - agent.radius,
                hi: hi.xz() + agent.radius,
            };
            let wall = match footprint::Footprint::of(dom, part) {
                Some(footprint) if !footprint.axis_aligned() => Wall {
                    axis: footprint.axis(),
                    area: footprint.expanded_rect(agent.radius),
                },
                _ => Wall::world(world),
            };
            geometry.walls.push(wall);
        }
        geometry.grounded_floors = geometry.floors.clone();
        join_tiles(&mut geometry.floors, agent.radius);
        join_tiles(&mut geometry.grounded_floors, 0.0);
        geometry
            .materials
            .sort_by(|(a, _), (b, _)| b.top.total_cmp(&a.top));
        geometry
    }

    fn build_snapshot(
        world: &NavSnapshot,
        parts: &[&SnapshotPart],
        ground: f32,
        agent: &Agent,
    ) -> Self {
        let mut geometry = Self::default();
        for &part in parts {
            let Some((lo, hi)) = part.boxed() else {
                continue;
            };
            if (hi.y - ground).abs() <= STEP {
                let cost = world.part_rate(part.id, agent);
                if cost.is_finite() {
                    let Some(surface) = part.surface else {
                        continue;
                    };
                    geometry.floors.push(surface);
                    geometry.supports.push((surface, part.material));
                    if !agent.costs.is_empty() {
                        geometry.materials.push((surface, cost));
                    }
                    continue;
                }
            } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
                continue;
            }
            let radius = world.patch_radius(part.id, agent);
            let grown = Rect {
                lo: lo.xz() - radius,
                hi: hi.xz() + radius,
            };
            let wall = match part.footprint {
                Some(footprint) if !footprint.axis_aligned() => Wall {
                    axis: footprint.axis(),
                    area: footprint.expanded_rect(radius),
                },
                _ => Wall::world(grown),
            };
            if world.refused_material(part.id, agent) {
                geometry.refused_corners.extend(wall.corners(CORNER_SLACK));
            }
            geometry.walls.push(wall);
        }
        geometry.grounded_floors = geometry.floors.clone();
        join_tiles(&mut geometry.floors, agent.radius);
        join_tiles(&mut geometry.grounded_floors, 0.0);
        geometry
            .materials
            .sort_by(|(a, _), (b, _)| b.top.total_cmp(&a.top));
        geometry
    }

    fn eligible_floors(&self, radius: f32) -> impl Iterator<Item = Surface> + '_ {
        let required = 2.0 * radius;
        self.grounded_floors.iter().copied().filter(move |floor| {
            let size = floor.local.hi - floor.local.lo;
            radius > 0.0 && size.is_finite() && size.min_element() >= required
        })
    }

    pub(super) fn with_occlusion_coverage(mut self, radius: f32) -> Self {
        if self.grounded_floors.len() > 1 {
            let mut rects = Vec::new();
            for floor in self.eligible_floors(radius) {
                if let Some(area) = axis_aligned_world_rect(&floor) {
                    rects.push(CoverageRect {
                        top: floor.top,
                        lo: area.lo,
                        hi: area.hi,
                        merged: false,
                    });
                }
            }
            Self::extend_coverage(&mut self.floors, rects);
        }
        self
    }

    fn extend_coverage(floors: &mut Vec<Surface>, mut rects: Vec<CoverageRect>) {
        let mut changed = true;
        while changed {
            changed = merge_coverage_axis(&mut rects, 0);
            changed |= merge_coverage_axis(&mut rects, 1);
        }
        for rect in &rects {
            if !rect.merged {
                continue;
            }
            floors.push(coverage_surface(
                rect.top,
                Rect {
                    lo: rect.lo,
                    hi: rect.hi,
                },
            ));
        }
    }

    pub(super) fn read_snapshot(
        world: &NavSnapshot,
        points: &[Vec3],
        agent: &Agent,
        margin: f32,
    ) -> Self {
        let ground = points[0].y;
        let mut min = points[0];
        let mut max = points[0];
        for &p in points {
            min = min.min(p);
            max = max.max(p);
        }
        let reach = agent.radius + margin;
        min -= Vec3::new(reach, STEP + 0.01, reach);
        max += Vec3::new(reach, agent.height, reach);
        let size = max - min;
        let center = min + size * 0.5;
        if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
            return Self::default();
        }
        let region_min = center - size * 0.5;
        let region_max = center + size * 0.5;
        let parts = world.parts_in_bounds(region_min, region_max, 0);
        Self {
            regions: world.regions(agent),
            ..Self::build_snapshot(world, &parts, ground, agent)
        }
    }

    pub(super) fn read_supported_snapshot(
        world: &NavSnapshot,
        start: Vec3,
        finish: Vec3,
        agent: &Agent,
        margin: f32,
    ) -> Option<(Self, f32)> {
        if !start.is_finite() || !finish.is_finite() {
            return None;
        }
        let reach = agent.radius + margin;
        let mut min = start.min(finish);
        let mut max = start.max(finish);
        min -= Vec3::new(reach, SUPPORT_REACH + 1.0 + STEP, reach);
        max += Vec3::new(reach, SUPPORT_REACH + 1.0 + agent.height, reach);
        let size = max - min;
        let center = min + size * 0.5;
        if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
            return None;
        }
        let region_min = center - size * 0.5;
        let region_max = center + size * 0.5;
        let parts = world.parts_in_bounds(region_min, region_max, 0);
        let mut blocks = Vec::new();
        for part in parts {
            let Some((lo, _)) = part.boxed() else {
                continue;
            };
            let Some(surface) = part.surface else {
                continue;
            };
            let cost = world.part_rate(part.id, agent);
            blocks.push(EndpointSurface {
                surface,
                bottom: lo.y,
                supported: cost.is_finite(),
            });
        }
        let ground = endpoint_support(&blocks, start, agent.height)?;
        let finish_ground = endpoint_support(&blocks, finish, agent.height)?;
        if (ground - finish_ground).abs() > FLAT_EPSILON {
            return None;
        }
        let start_floor = Vec3::new(start.x, ground, start.z);
        let finish_floor = Vec3::new(finish.x, ground, finish.z);
        let geometry = Self::read_snapshot(world, &[start_floor, finish_floor], agent, margin);
        Some((geometry, ground))
    }

    pub(super) fn read(
        dom: &mut Dom,
        physics: &mut Physics,
        points: &[Vec3],
        agent: &Agent,
        margin: f32,
        openings: &[Modifier],
    ) -> Self {
        let ground = points[0].y;
        let mut min = points[0];
        let mut max = points[0];
        for &p in points {
            min = min.min(p);
            max = max.max(p);
        }
        let reach = agent.radius + margin;
        min -= Vec3::new(reach, STEP + 0.01, reach);
        max += Vec3::new(reach, agent.height, reach);
        let size = max - min;
        let center = min + size * 0.5;
        if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
            return Self::default();
        }
        let region = Region::Box {
            cframe: CFrame::from_position(center),
            size,
        };
        let filter = Filter {
            respect_can_collide: true,
            ..Filter::default()
        };
        let mut parts = physics.parts_in_bounds(dom, region, &filter, 0);
        if !openings.is_empty() {
            parts.retain(|&part| {
                !modifiers::passes_through(dom, part)
                    && !part_box(dom, part).is_some_and(|(lo, hi)| {
                        openings
                            .iter()
                            .any(|opening| opening.passes(part) || opening.encloses(lo, hi))
                    })
            });
        }
        Self::build(dom, &parts, ground, agent)
    }

    pub(super) fn covered(&self, point: Vec3) -> bool {
        self.walls.iter().any(|wall| wall.covers(point.xz()))
    }

    pub(super) fn occupied_cells(&self, point: Vec3, next: Option<Vec3>) -> (bool, bool) {
        let at = point.xz();
        let heading = next.map_or(Vec2::ZERO, |next| (next.xz() - at).normalize_or_zero());
        let own = (at + Vec2::splat(CELL_SLACK)).floor();
        let low = (at - Vec2::splat(CELL_SLACK)).floor();
        let (mut here, mut ahead) = (false, false);
        for cell in [own, low, Vec2::new(own.x, low.y), Vec2::new(low.x, own.y)] {
            if !self.walls.iter().any(|wall| wall.overlaps_cell(cell)) {
                continue;
            }
            let leads = (cell + Vec2::splat(0.5) - at).dot(heading) > CELL_SLACK;
            here |= cell == own || !leads;
            ahead |= leads;
        }
        (here, ahead)
    }

    pub(super) fn clear(&self, a: Vec3, b: Vec3) -> bool {
        let (a, b) = (a.xz(), b.xz());
        // A convex support must cover the entire sweep. Conservative for
        // tiled ground, but never interpolate across a gap between parts.
        self.floors
            .iter()
            .any(|floor| floor.contains_clear(a) && floor.contains_clear(b))
            && !self.walls.iter().any(|wall| wall.intersects(a, b))
    }

    pub(super) fn clear_wall_approach(
        &self,
        endpoint: Vec3,
        outside: Vec3,
        axis: usize,
        bounds: [f32; 2],
    ) -> bool {
        let (a, b) = (endpoint.xz(), outside.xz());
        self.floors
            .iter()
            .any(|floor| floor.contains_clear(a) && floor.contains_clear(b))
            && self.walls.iter().all(|wall| {
                !wall.intersects(a, b)
                    || (wall.axis == Vec2::X
                        && wall.area.lo[axis] == bounds[0]
                        && wall.area.hi[axis] == bounds[1]
                        && wall.contains(a)
                        && (b[axis] <= bounds[0] || b[axis] >= bounds[1]))
            })
    }

    pub(super) fn initial_contact(&self, a: Vec3, b: Vec3) -> bool {
        let (a, b) = (a.xz(), b.xz());
        if !self
            .floors
            .iter()
            .any(|floor| floor.contains_clear(a) && floor.contains_clear(b))
        {
            return true;
        }
        let seam = Vec2::new((a.x.min(b.x) / TILE).floor() * TILE + TILE, a.y);
        let beside_line = (a.y - (a.y / TILE).round() * TILE).abs() <= LINE_REACH;
        let crosses_junction = a.y == b.y && beside_line && seam.x < a.x.max(b.x);
        self.walls.iter().any(|wall| {
            wall.intersects(a, b)
                && !(crosses_junction
                    && wall.contains(seam)
                    && !wall.contains(a)
                    && !wall.contains(b))
        })
    }

    pub(super) fn cost(&self, p: Vec3) -> f32 {
        self.regions
            .iter()
            .find(|(modifier, _)| modifier.marks(p))
            .map(|(_, cost)| cost)
            .or_else(|| {
                self.materials
                    .iter()
                    .find(|(floor, _)| floor.contains(p.xz()))
                    .map(|(_, cost)| cost)
            })
            .copied()
            .unwrap_or(1.0)
    }

    pub(super) fn weighted(&self) -> bool {
        !self.materials.is_empty() || !self.regions.is_empty()
    }

    pub(super) fn refused_corners(&self) -> &[Vec2] {
        &self.refused_corners
    }

    pub(super) fn plain(&self, a: Vec3, b: Vec3) -> bool {
        let (a, b) = (a.xz(), b.xz());
        let near = |axis: Vec2, area: Rect| {
            let grown = Rect {
                lo: area.lo - PULL_MARGIN,
                hi: area.hi + PULL_MARGIN,
            };
            grown.intersects(project(axis, a), project(axis, b))
        };
        !self
            .materials
            .iter()
            .any(|(floor, cost)| *cost != 1.0 && near(floor.axis, floor.area))
            && !self.regions.iter().any(|(modifier, cost)| {
                let (lo, hi) = modifier.bounds();
                let area = Rect {
                    lo: lo.xz(),
                    hi: hi.xz(),
                };
                *cost != 1.0 && near(Vec2::X, area)
            })
    }

    pub(super) fn support_bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        let mut found = false;
        for (surface, _) in &self.supports {
            let perp = Vec2::new(-surface.axis.y, surface.axis.x);
            let corners = [
                Vec2::new(surface.area.lo.x, surface.area.lo.y),
                Vec2::new(surface.area.hi.x, surface.area.lo.y),
                Vec2::new(surface.area.lo.x, surface.area.hi.y),
                Vec2::new(surface.area.hi.x, surface.area.hi.y),
            ];
            for q in corners {
                let p = surface.axis * q.x + perp * q.y;
                if !p.is_finite() {
                    continue;
                }
                lo = lo.min(p);
                hi = hi.max(p);
                found = true;
            }
        }
        found.then_some((lo, hi))
    }

    pub(super) fn support(&self, p: Vec3) -> Option<Support> {
        let point = p.xz();
        let mut selected: Option<(&(Surface, &'static str), Vec2)> = None;
        for candidate in &self.supports {
            let (surface, material) = *candidate;
            if !surface.contains(point) {
                continue;
            }
            let bias = surface.bias(point);
            let better = match selected {
                None => true,
                Some((current, current_bias)) => {
                    let (current_surface, current_material) = *current;
                    match surface.top.total_cmp(&current_surface.top) {
                        Ordering::Greater => true,
                        Ordering::Less => false,
                        Ordering::Equal => {
                            bias.x
                                .total_cmp(&current_bias.x)
                                .then_with(|| bias.y.total_cmp(&current_bias.y))
                                .then_with(|| surface.axis.x.total_cmp(&current_surface.axis.x))
                                .then_with(|| surface.axis.y.total_cmp(&current_surface.axis.y))
                                .then_with(|| {
                                    surface.area.lo.x.total_cmp(&current_surface.area.lo.x)
                                })
                                .then_with(|| {
                                    surface.area.lo.y.total_cmp(&current_surface.area.lo.y)
                                })
                                .then_with(|| {
                                    surface.area.hi.x.total_cmp(&current_surface.area.hi.x)
                                })
                                .then_with(|| {
                                    surface.area.hi.y.total_cmp(&current_surface.area.hi.y)
                                })
                                .then_with(|| material.cmp(current_material))
                                == Ordering::Greater
                        }
                    }
                }
            };
            if better {
                selected = Some((candidate, bias));
            }
        }
        let selected = selected?;
        let (candidate, _) = selected;
        let (surface, material) = *candidate;
        let mut chosen = material;
        if axis_aligned(&surface) {
            let cell = Rect {
                lo: Vec2::new(point.x.floor(), point.y.floor()),
                hi: Vec2::new(point.x.floor() + 1.0, point.y.floor() + 1.0),
            };
            let mut preferred = material_order(chosen);
            for candidate in &self.supports {
                let (candidate_surface, candidate_material) = *candidate;
                if candidate_surface.top.total_cmp(&surface.top) != Ordering::Equal
                    || !axis_aligned(&candidate_surface)
                    || !overlaps_open_cell(&candidate_surface, &cell)
                {
                    continue;
                }
                let order = material_order(candidate_material);
                if order > preferred {
                    preferred = order;
                    chosen = candidate_material;
                }
            }
        }
        Some(Support {
            top: surface.top,
            material: chosen,
            shaped: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(axis: Vec2, lo: Vec2, hi: Vec2, top: f32) -> Surface {
        Surface {
            axis,
            area: Rect { lo, hi },
            top,
            anchor: Vec2::ZERO,
            local: Rect { lo, hi },
        }
    }

    fn geometry(supports: Vec<(&'static str, Surface)>) -> Geometry {
        Geometry {
            supports: supports
                .into_iter()
                .map(|(material, surface)| (surface, material))
                .collect(),
            ..Geometry::default()
        }
    }

    fn label(world: &Geometry, p: Vec3) -> &'static str {
        world.support(p).unwrap().material
    }

    fn split_x(seam: f32, left: &'static str, right: &'static str) -> Vec<(&'static str, Surface)> {
        vec![
            (
                left,
                surface(
                    Vec2::X,
                    Vec2::new(seam - 30.0, -15.0),
                    Vec2::new(seam, 15.0),
                    10.0,
                ),
            ),
            (
                right,
                surface(
                    Vec2::X,
                    Vec2::new(seam, -15.0),
                    Vec2::new(seam + 30.0, 15.0),
                    10.0,
                ),
            ),
        ]
    }

    fn split_z(
        seam: f32,
        negative: &'static str,
        positive: &'static str,
    ) -> Vec<(&'static str, Surface)> {
        vec![
            (
                negative,
                surface(
                    Vec2::X,
                    Vec2::new(-15.0, seam - 30.0),
                    Vec2::new(15.0, seam),
                    10.0,
                ),
            ),
            (
                positive,
                surface(
                    Vec2::X,
                    Vec2::new(-15.0, seam),
                    Vec2::new(15.0, seam + 30.0),
                    10.0,
                ),
            ),
        ]
    }

    #[test]
    fn support_tie_takes_positive_x_side_in_either_order() {
        let negative = surface(Vec2::X, Vec2::new(-30.0, -15.0), Vec2::new(0.0, 15.0), 10.0);
        let positive = surface(Vec2::X, Vec2::new(0.0, -15.0), Vec2::new(30.0, 15.0), 10.0);
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![("negative", negative), ("positive", positive)]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![("positive", positive), ("negative", negative)]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_takes_positive_z_side_in_either_order() {
        let negative = surface(Vec2::X, Vec2::new(-15.0, -30.0), Vec2::new(15.0, 0.0), 10.0);
        let positive = surface(Vec2::X, Vec2::new(-15.0, 0.0), Vec2::new(15.0, 30.0), 10.0);
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![("negative", negative), ("positive", positive)]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![("positive", positive), ("negative", negative)]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_uses_world_side_with_reversed_axis() {
        let negative_world_x = surface(
            Vec2::NEG_X,
            Vec2::new(0.0, -15.0),
            Vec2::new(30.0, 15.0),
            10.0,
        );
        let positive_world_x = surface(
            Vec2::NEG_X,
            Vec2::new(-30.0, -15.0),
            Vec2::new(0.0, 15.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![
                    ("negative", negative_world_x),
                    ("positive", positive_world_x)
                ]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![
                    ("positive", positive_world_x),
                    ("negative", negative_world_x)
                ]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_at_corner_takes_positive_quadrant_in_any_order() {
        let tiles = [
            (
                "minus_minus",
                surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(0.0, 0.0), 10.0),
            ),
            (
                "minus_plus",
                surface(Vec2::X, Vec2::new(-30.0, 0.0), Vec2::new(0.0, 30.0), 10.0),
            ),
            (
                "plus_minus",
                surface(Vec2::X, Vec2::new(0.0, -30.0), Vec2::new(30.0, 0.0), 10.0),
            ),
            (
                "plus_plus",
                surface(Vec2::X, Vec2::new(0.0, 0.0), Vec2::new(30.0, 30.0), 10.0),
            ),
        ];
        let p = Vec3::new(0.0, 10.0, 0.0);
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            let supports = order
                .into_iter()
                .map(|i| tiles[i])
                .collect::<Vec<(&'static str, Surface)>>();
            assert_eq!(label(&geometry(supports), p), "plus_plus");
        }
    }

    #[test]
    fn support_still_prefers_the_highest_tied_surface() {
        let lower = surface(Vec2::X, Vec2::new(0.0, -30.0), Vec2::new(30.0, 30.0), 10.0);
        let higher = surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(0.0, 30.0), 11.0);
        let p = Vec3::new(0.0, 11.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("lower", lower), ("higher", higher)]), p),
            "higher"
        );
        assert_eq!(
            label(&geometry(vec![("higher", higher), ("lower", lower)]), p),
            "higher"
        );
    }

    #[test]
    fn support_tie_with_same_bounds_is_order_independent() {
        let same = surface(
            Vec2::X,
            Vec2::new(-30.0, -30.0),
            Vec2::new(30.0, 30.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("Wood", same), ("Grass", same)]), p),
            label(&geometry(vec![("Grass", same), ("Wood", same)]), p)
        );
    }

    #[test]
    fn support_tie_with_overlapping_bounds_is_order_independent() {
        let first = surface(
            Vec2::X,
            Vec2::new(-30.0, -30.0),
            Vec2::new(30.0, 30.0),
            10.0,
        );
        let second = surface(
            Vec2::X,
            Vec2::new(-20.0, -20.0),
            Vec2::new(20.0, 20.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("first", first), ("second", second)]), p),
            label(&geometry(vec![("second", second), ("first", first)]), p)
        );
    }
    #[test]
    fn support_shared_half_integer_cell_prefers_measured_material_order() {
        let materials = ["Wood", "Grass", "Plastic", "Concrete"];
        for high_index in 0..materials.len() {
            let high = materials[high_index];
            for &low in &materials[high_index + 1..] {
                for (left, right) in [(high, low), (low, high)] {
                    let forward = split_x(106.5, left, right);
                    let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                    for supports in [forward, reverse] {
                        for x in [106.0, 106.25, 106.5, 106.75] {
                            let p = Vec3::new(x, 10.0, 0.0);
                            assert_eq!(label(&geometry(supports.clone()), p), high);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_half_integer_cell_prefers_material_across_z_and_negative_seams() {
        for (seam, zs) in [
            (106.5, [106.0, 106.25, 106.5, 106.75]),
            (-64.5, [-65.0, -64.75, -64.5, -64.25]),
        ] {
            for (negative, positive) in [("Concrete", "Wood"), ("Wood", "Concrete")] {
                let forward = split_z(seam, negative, positive);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for z in zs {
                        let p = Vec3::new(0.0, 10.0, z);
                        assert_eq!(label(&geometry(supports.clone()), p), "Wood");
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_negative_x_cell_prefers_wood_in_either_order() {
        for seam in [-64.5, -0.5] {
            for (left, right) in [("Concrete", "Wood"), ("Wood", "Concrete")] {
                let forward = split_x(seam, left, right);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for x in [seam - 0.5, seam - 0.25, seam, seam + 0.25] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), "Wood");
                    }
                }
            }
        }
    }

    #[test]
    fn support_integral_seam_keeps_positive_side_bias_against_precedence() {
        for seam in [0.0, 256.0, -64.0] {
            for (left, right) in [("Wood", "Concrete"), ("Concrete", "Wood")] {
                let forward = split_x(seam, left, right);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for x in [seam - 1.0, seam - 0.75, seam - 0.25] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), left);
                    }
                    for x in [seam, seam + 0.25, seam + 0.75, seam + 1.0] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), right);
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_half_integer_cell_same_material_stays_same() {
        for material in ["Wood", "Concrete"] {
            let forward = split_x(106.5, material, material);
            let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
            for supports in [forward, reverse] {
                for x in [105.75, 106.0, 106.25, 106.5, 106.75, 107.0] {
                    let p = Vec3::new(x, 10.0, 0.0);
                    assert_eq!(label(&geometry(supports.clone()), p), material);
                }
            }
        }
    }

    #[test]
    fn support_shared_cell_unmeasured_materials_fall_back_deterministically() {
        let forward = split_x(106.5, "Steel", "Granite");
        let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
        let point = Vec3::new(106.75, 10.0, 0.0);
        assert_eq!(
            label(&geometry(forward), point),
            label(&geometry(reverse), point)
        );
    }

    #[test]
    fn support_shared_cell_respects_different_surface_heights() {
        let lower = surface(
            Vec2::X,
            Vec2::new(70.0, -15.0),
            Vec2::new(106.5, 15.0),
            10.0,
        );
        let higher = surface(
            Vec2::X,
            Vec2::new(106.5, -15.0),
            Vec2::new(140.0, 15.0),
            11.0,
        );
        for supports in [
            vec![("Wood", lower), ("Concrete", higher)],
            vec![("Concrete", higher), ("Wood", lower)],
        ] {
            assert_eq!(
                label(&geometry(supports.clone()), Vec3::new(106.25, 10.0, 0.0)),
                "Wood"
            );
            assert_eq!(
                label(&geometry(supports.clone()), Vec3::new(106.75, 11.0, 0.0)),
                "Concrete"
            );
        }
    }

    #[test]
    fn projection_bound_is_strict_around_ceiling_support_top() {
        let base = Rect {
            lo: Vec2::new(-30.0, -30.0),
            hi: Vec2::new(30.0, 30.0),
        };
        let fractional = [surface(Vec2::X, base.lo, base.hi, 2000.25)];
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 2065.75, 0.0)),
            Some(2000.25)
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 2066.0, 0.0)),
            None
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 1936.25, 0.0)),
            Some(2000.25)
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 1936.0, 0.0)),
            None
        );
        let integral = [surface(Vec2::X, base.lo, base.hi, 2001.0)];
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 2065.75, 0.0)),
            Some(2001.0)
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 2066.0, 0.0)),
            None
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 1936.25, 0.0)),
            Some(2001.0)
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 1936.0, 0.0)),
            None
        );
    }

    #[test]
    fn stacked_selection_compares_projected_heights_and_breaks_ties_downward() {
        let lower = surface(Vec2::X, Vec2::splat(-30.0), Vec2::splat(30.0), 40.25);
        for (top, midpoint) in [(60.25, 51.0), (61.25, 51.5)] {
            let higher = surface(Vec2::X, Vec2::splat(-30.0), Vec2::splat(30.0), top);
            for surfaces in [[lower, higher], [higher, lower]] {
                let choose = |y| nearest_support(&surfaces, Vec3::new(0.0, y, 0.0));
                assert_eq!(choose(midpoint - 0.25), Some(40.25));
                assert_eq!(choose(midpoint), Some(40.25));
                assert_eq!(choose(midpoint + 0.01), Some(top));
            }
        }
    }

    #[test]
    fn projection_uses_the_nearest_floor_under_a_stack() {
        let base = Rect {
            lo: Vec2::new(-30.0, -30.0),
            hi: Vec2::new(30.0, 30.0),
        };
        let lower = surface(Vec2::X, base.lo, base.hi, 40.0);
        let higher = surface(Vec2::X, base.lo, base.hi, 60.0);
        for surfaces in [[lower, higher], [higher, lower]] {
            assert_eq!(
                nearest_support(&surfaces, Vec3::new(0.0, 40.0, 0.0)),
                Some(40.0)
            );
            assert_eq!(
                nearest_support(&surfaces, Vec3::new(0.0, 60.0, 0.0)),
                Some(60.0)
            );
        }
    }

    fn endpoint_block(top: f32, bottom: f32) -> EndpointSurface {
        EndpointSurface {
            surface: surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(30.0, 30.0), top),
            bottom,
            supported: true,
        }
    }

    #[test]
    fn endpoint_headroom_skips_each_blocked_level_to_the_nearest_clear_floor() {
        let lower = endpoint_block(2000.25, 1999.25);
        let middle = endpoint_block(2004.25, 2003.25);
        let upper = endpoint_block(2008.25, 2006.25);
        let point = Vec3::new(0.0, 2000.5, 0.0);
        for blocks in [
            [lower, middle, upper],
            [upper, middle, lower],
            [middle, upper, lower],
        ] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), Some(2008.25));
        }
        let near = endpoint_block(2004.25, 2003.25);
        let far = endpoint_block(2010.25, 2009.25);
        for blocks in [[lower, near, far], [far, near, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 3.0), Some(2004.25));
        }
    }

    #[test]
    fn endpoint_headroom_keeps_reach_and_ignores_flush_walls() {
        let lower = endpoint_block(2000.25, 1999.25);
        let wall = endpoint_block(2008.25, 2000.25);
        let point = Vec3::new(0.0, 2000.5, 0.0);
        for blocks in [[lower, wall], [wall, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), Some(2000.25));
        }
        let slab = EndpointSurface {
            supported: false,
            ..endpoint_block(2004.25, 2003.25)
        };
        let distant = endpoint_block(2070.25, 2069.25);
        for blocks in [vec![lower, slab, distant], vec![distant, slab, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), None);
        }
    }

    #[test]
    fn endpoint_headroom_isolates_points_and_handles_dense_stacks() {
        let slab = surface(
            Vec2::X,
            Vec2::new(-10.0, -10.0),
            Vec2::new(10.0, 10.0),
            2004.25,
        );
        let mut blocks = vec![
            endpoint_block(2000.25, 1999.25),
            EndpointSurface {
                surface: slab,
                bottom: 2003.25,
                supported: true,
            },
        ];
        let covered = Vec3::new(0.0, 2000.5, 0.0);
        let clear = Vec3::new(20.0, 2000.5, 0.0);
        assert_eq!(endpoint_support(&blocks, covered, 5.0), Some(2004.25));
        assert_eq!(endpoint_support(&blocks, clear, 5.0), Some(2000.25));
        blocks.truncate(1);
        blocks.extend((0..20_000).map(|_| endpoint_block(2000.25, 1999.25)));
        assert_eq!(endpoint_support(&blocks, covered, 5.0), Some(2000.25));
    }

    use glam::Vec3;
    use rook_physics::part_box;
    use rook_types::{Value, Vector3};

    fn test_part(dom: &mut Dom, class: &str, size: Vec3, cf: CFrame) -> InstanceId {
        let id = dom.create_by_name(class).unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(cf))
            .unwrap();
        id
    }

    fn test_floor(dom: &mut Dom) -> InstanceId {
        test_part(
            dom,
            "Part",
            Vec3::new(400.0, 1.0, 400.0),
            CFrame::from_position(Vec3::new(0.0, -0.5, 0.0)),
        )
    }

    fn rotated_block(dom: &mut Dom, center: Vec3, size: Vec3, yaw: f32) -> InstanceId {
        let cf = CFrame {
            position: center,
            rotation: CFrame::angles(0.0, yaw, 0.0).rotation,
        };
        test_part(dom, "Part", size, cf)
    }

    fn build_walls(dom: &Dom, parts: &[InstanceId], radius: f32) -> Geometry {
        let agent = Agent {
            radius,
            ..Agent::default()
        };
        Geometry::build(dom, parts, 0.0, &agent)
    }

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    #[test]
    fn upright_contains_tests_translation_rotation_and_boundaries() {
        let mut dom = Dom::new();
        let center = Vec3::new(160.0, 2020.25, 160.0);
        let id = rotated_block(
            &mut dom,
            center,
            Vec3::new(8.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_4,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 160.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 155.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(155.0, 155.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 154.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(157.171_57, 157.171_57)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(157.3, 157.3)),
            Some(true)
        );

        let mut dom = Dom::new();
        let center = Vec3::new(10.0, 20.0, -5.0);
        let id = rotated_block(&mut dom, center, Vec3::new(8.0, 40.0, 8.0), 0.6);
        let axis = CFrame::angles(0.0, 0.6, 0.0)
            .rotation
            .x_axis
            .xz()
            .normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let world = |x: f32, y: f32| Vec2::new(10.0, -5.0) + axis * x + perp * y;
        assert_eq!(upright_contains(&dom, id, world(0.0, 0.0)), Some(true));
        assert_eq!(upright_contains(&dom, id, world(3.9, -3.9)), Some(true));
        assert_eq!(upright_contains(&dom, id, world(4.1, 0.0)), Some(false));
        assert_eq!(upright_contains(&dom, id, world(6.0, 6.0)), Some(false));

        let mut dom = Dom::new();
        let id = rotated_block(
            &mut dom,
            Vec3::new(10.0, 20.0, -5.0),
            Vec3::new(2.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_2,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(13.5, -4.5)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(14.5, -5.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(10.0, -3.5)),
            Some(false)
        );

        let mut dom = Dom::new();
        let id = rotated_block(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(2.0, 40.0, 8.0),
            0.0,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.9998, 0.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.99995, 0.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.9997, 0.0)),
            Some(true)
        );
        assert_eq!(upright_contains(&dom, id, Vec2::new(1.0, 0.0)), Some(false));
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.0, 3.9998)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.0, 3.99995)),
            Some(false)
        );
        assert_eq!(upright_contains(&dom, id, Vec2::new(0.0, 4.0)), Some(false));
    }

    #[test]
    fn upright_contains_rejects_unsupported_shapes_and_poses() {
        let identity = CFrame::from_position(Vec3::new(0.0, 20.0, 0.0));
        let point = Vec2::new(0.0, 0.0);
        let mut dom = Dom::new();
        let ball = test_part(&mut dom, "Part", Vec3::new(8.0, 8.0, 8.0), identity);
        dom.set_property_by_name(ball, "Shape", Value::Enum(0))
            .unwrap();
        assert_eq!(upright_contains(&dom, ball, point), None);
        let mut dom = Dom::new();
        let wedge = test_part(&mut dom, "WedgePart", Vec3::new(8.0, 8.0, 8.0), identity);
        assert_eq!(upright_contains(&dom, wedge, point), None);
        let mut dom = Dom::new();
        let tilted = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 8.0, 8.0),
            CFrame {
                position: Vec3::new(0.0, 20.0, 0.0),
                rotation: CFrame::angles(0.2, std::f32::consts::FRAC_PI_4, 0.0).rotation,
            },
        );
        assert_eq!(upright_contains(&dom, tilted, point), None);
        let mut dom = Dom::new();
        let zero = rotated_block(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(0.0, 40.0, 8.0),
            0.0,
        );
        assert_eq!(upright_contains(&dom, zero, point), None);
        let mut dom = Dom::new();
        let mesh = test_part(&mut dom, "MeshPart", Vec3::new(8.0, 8.0, 8.0), identity);
        assert_eq!(upright_contains(&dom, mesh, point), None);
    }

    #[test]
    fn oriented_wall_blocks_crossings_and_clears_rotated_corners() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let blocker = rotated_block(
            &mut dom,
            Vec3::new(160.0, 20.0, 160.0),
            Vec3::new(8.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_4,
        );
        let world = build_walls(&dom, &[floor, blocker], 2.0);
        assert!(!world.clear(at(160.0, 160.0), at(160.0, 160.0)));
        assert!(!world.clear(at(160.0, 155.0), at(160.0, 155.0)));
        assert!(world.clear(at(155.0, 155.0), at(155.0, 155.0)));
        assert!(world.clear(at(170.0, 155.0), at(170.0, 155.0)));
        assert!(world.clear(at(155.0, 155.0), at(155.5, 154.8)));
        assert!(!world.clear(at(155.0, 155.0), at(170.0, 155.0)));
        assert!(!world.clear(at(156.4645, 156.4645), at(156.4645, 156.4645)));
        assert!(world.clear(at(155.686_65, 155.686_65), at(155.686_65, 155.686_65)));
        assert!(!world.initial_contact(at(155.0, 155.0), at(155.5, 154.8)));
        assert!(world.initial_contact(at(155.0, 155.0), at(170.0, 155.0)));
    }

    #[test]
    fn oriented_wall_tracks_translation_and_arbitrary_yaw() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let center = Vec2::new(25.0, -10.0);
        let cf = CFrame {
            position: Vec3::new(center.x, 20.0, center.y),
            rotation: CFrame::angles(0.0, 0.6, 0.0).rotation,
        };
        let blocker = test_part(&mut dom, "Part", Vec3::new(8.0, 40.0, 8.0), cf);
        let world = build_walls(&dom, &[floor, blocker], 2.0);
        let axis = cf.rotation.x_axis.xz().normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let local = |x: f32, y: f32| {
            let p = center + axis * x + perp * y;
            at(p.x, p.y)
        };
        assert!(!world.clear(local(0.0, 0.0), local(0.0, 0.0)));
        assert!(!world.clear(local(3.9, 3.9), local(3.9, 3.9)));
        assert!(!world.clear(local(5.9, 0.0), local(5.9, 0.0)));
        assert!(world.clear(local(6.1, 0.0), local(6.1, 0.0)));
        assert!(world.clear(local(7.0, -7.0), local(7.0, 7.0)));
        assert!(!world.clear(local(-8.0, 0.0), local(8.0, 0.0)));
        assert!(world.clear(local(6.5, 6.5), local(7.0, 6.5)));
        assert!(world.initial_contact(local(-8.0, 0.0), local(8.0, 0.0)));
        assert!(!world.initial_contact(local(7.0, -7.0), local(7.0, 7.0)));
    }

    #[test]
    fn oriented_wall_radius_controls_clearance() {
        let c = std::f32::consts::FRAC_PI_4.cos();
        for (radius, offset, expected_clear) in [
            (1.0, 5.5, true),
            (2.0, 5.5, false),
            (2.0, 6.5, true),
            (3.0, 6.5, false),
        ] {
            let mut dom = Dom::new();
            let floor = test_floor(&mut dom);
            let blocker = rotated_block(
                &mut dom,
                Vec3::new(0.0, 20.0, 0.0),
                Vec3::new(8.0, 40.0, 8.0),
                std::f32::consts::FRAC_PI_4,
            );
            let world = build_walls(&dom, &[floor, blocker], radius);
            let p = at(-offset * c, -offset * c);
            assert_eq!(
                world.clear(p, p),
                expected_clear,
                "radius {radius} offset {offset}"
            );
        }
    }

    #[test]
    fn axis_aligned_walls_keep_world_aabb_bounds() {
        for yaw in [
            0.0,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
            3.0 * std::f32::consts::FRAC_PI_2,
        ] {
            let mut dom = Dom::new();
            let floor = test_floor(&mut dom);
            let blocker = rotated_block(
                &mut dom,
                Vec3::new(10.0, 20.0, -5.0),
                Vec3::new(2.0, 40.0, 8.0),
                yaw,
            );
            let world = build_walls(&dom, &[floor, blocker], 2.0);
            assert_eq!(world.walls.len(), 1, "yaw {yaw}");
            let (lo, hi) = part_box(&dom, blocker).unwrap();
            assert_eq!(world.walls[0].axis, Vec2::X, "yaw {yaw}");
            assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0, "yaw {yaw}");
            assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0, "yaw {yaw}");
        }
    }

    #[test]
    fn unsupported_shapes_keep_conservative_world_aabb_walls() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let ball = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 8.0, 8.0),
            CFrame::from_position(Vec3::new(10.0, 4.0, -5.0)),
        );
        dom.set_property_by_name(ball, "Shape", Value::Enum(0))
            .unwrap();
        let world = build_walls(&dom, &[floor, ball], 2.0);
        let (lo, hi) = part_box(&dom, ball).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        assert!(!world.clear(at(15.5, 0.5), at(15.5, 0.5)));

        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let wedge = test_part(
            &mut dom,
            "WedgePart",
            Vec3::new(8.0, 40.0, 8.0),
            CFrame::from_position(Vec3::new(10.0, 20.0, -5.0)),
        );
        let world = build_walls(&dom, &[floor, wedge], 2.0);
        let (lo, hi) = part_box(&dom, wedge).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        assert!(!world.clear(at(15.5, 0.5), at(15.5, 0.5)));

        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let tilted = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 40.0, 8.0),
            CFrame {
                position: Vec3::new(10.0, 20.0, -5.0),
                rotation: CFrame::angles(0.2, std::f32::consts::FRAC_PI_4, 0.0).rotation,
            },
        );
        let world = build_walls(&dom, &[floor, tilted], 2.0);
        let (lo, hi) = part_box(&dom, tilted).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        let corner = at(hi.x + 2.0 - 0.1, hi.z + 2.0 - 0.1);
        assert!(!world.clear(corner, corner));
    }

    #[test]
    fn rotated_floor_clearance_tracks_radius_across_yaw() {
        for degrees in [0.0f32, 15.0, 30.0, 45.0, -45.0, 60.0, 90.0] {
            let yaw = degrees.to_radians();
            let mut dom = Dom::new();
            let floor = rotated_block(
                &mut dom,
                Vec3::new(0.0, -0.5, 0.0),
                Vec3::new(40.0, 1.0, 6.0),
                yaw,
            );
            let world = build_walls(&dom, &[floor], 1.0);
            let axis = CFrame::angles(0.0, yaw, 0.0)
                .rotation
                .x_axis
                .xz()
                .normalize();
            let perp = Vec2::new(-axis.y, axis.x);
            let local = |x: f32, z: f32| {
                let p = axis * x + perp * z;
                at(p.x, p.y)
            };
            for (x, z) in [
                (10.0, 0.0),
                (10.0, 1.9),
                (10.0, 2.0),
                (10.0, -2.0),
                (19.0, 0.0),
                (19.0, 2.0),
                (19.0, -2.0),
            ] {
                let p = local(x, z);
                assert!(world.clear(p, p), "yaw {degrees} local ({x}, {z})");
            }
            for (x, z) in [
                (10.0, 2.001),
                (10.0, 2.01),
                (10.0, 2.1),
                (10.0, 2.9),
                (10.0, -2.001),
                (10.0, -2.01),
                (10.0, -2.9),
                (19.001, 0.0),
                (19.01, 0.0),
                (19.9, 0.0),
                (20.01, 0.0),
                (0.0, 3.01),
            ] {
                let p = local(x, z);
                assert!(!world.clear(p, p), "yaw {degrees} local ({x}, {z})");
            }
            assert!(world.clear(local(-10.0, 1.9), local(10.0, 1.9)));
            assert!(!world.clear(local(-10.0, 1.9), local(10.0, 2.01)));
        }
    }

    #[test]
    fn translated_rotated_floor_rejects_under_clearance_and_inverted_insets() {
        for (center, offsets) in [
            (Vec2::new(100_000.0, 100_000.0), &[0.04f32, 0.05, -0.04][..]),
            (
                Vec2::new(1_000_000.0, 1_000_000.0),
                &[0.25f32, 0.5, 0.75, -0.25][..],
            ),
        ] {
            for degrees in [15.0f32, 30.0, 45.0, -45.0, 60.0] {
                let yaw = degrees.to_radians();
                let axis = CFrame::angles(0.0, yaw, 0.0)
                    .rotation
                    .x_axis
                    .xz()
                    .normalize();
                let perp = Vec2::new(-axis.y, axis.x);
                let local = |x: f32, z: f32| {
                    let p = center + axis * x + perp * z;
                    at(p.x, p.y)
                };

                let mut dom = Dom::new();
                let floor = rotated_block(
                    &mut dom,
                    Vec3::new(center.x, -0.5, center.y),
                    Vec3::new(40.0, 1.0, 6.0),
                    yaw,
                );
                let world = build_walls(&dom, &[floor], 1.0);
                assert!(world.clear(local(10.0, 0.0), local(10.0, 0.0)));
                assert!(world.clear(local(10.0, 2.0), local(10.0, 2.0)));
                for (index, offset) in offsets.iter().copied().enumerate() {
                    let z = offset.signum() * (2.0 + offset.abs());
                    let p = local(10.0, z);
                    assert!(
                        !world.clear(p, p),
                        "center {center:?} yaw {degrees} under clearance offset {offset}"
                    );
                    if index == 0 {
                        assert!(
                            !world.clear(local(10.0, 2.0), p),
                            "center {center:?} yaw {degrees} under-clearance sweep"
                        );
                    }
                }

                let mut dom = Dom::new();
                let narrow = rotated_block(
                    &mut dom,
                    Vec3::new(center.x, -0.5, center.y),
                    Vec3::new(40.0, 1.0, 1.9),
                    yaw,
                );
                let world = build_walls(&dom, &[narrow], 1.0);
                for x in [0.0, 10.0] {
                    let p = local(x, 0.0);
                    assert!(
                        !world.clear(p, p),
                        "center {center:?} yaw {degrees} inverted inset x {x}"
                    );
                }
            }
        }
    }

    #[test]
    fn translated_rotated_floor_tiles_merge_adjacent_and_keep_gaps() {
        let center = Vec2::new(1_000_000.0, 1_000_000.0);
        for degrees in [15.0f32, 30.0, 45.0, -45.0, 60.0] {
            let yaw = degrees.to_radians();
            let axis = CFrame::angles(0.0, yaw, 0.0)
                .rotation
                .x_axis
                .xz()
                .normalize();
            let perp = Vec2::new(-axis.y, axis.x);
            let area_center = project(axis, center);
            let tile = |min_x: f32, max_x: f32| {
                let mid = (min_x + max_x) * 0.5;
                let half = (max_x - min_x) * 0.5;
                Surface {
                    axis,
                    area: Rect {
                        lo: Vec2::new(area_center.x + min_x, area_center.y - 3.0),
                        hi: Vec2::new(area_center.x + max_x, area_center.y + 3.0),
                    },
                    top: 0.0,
                    anchor: center + axis * mid,
                    local: Rect {
                        lo: Vec2::new(-half, -3.0),
                        hi: Vec2::new(half, 3.0),
                    },
                }
            };
            let local = |x: f32, z: f32| {
                let p = center + axis * x + perp * z;
                at(p.x, p.y)
            };
            let mut joined = vec![tile(-20.0, 0.0), tile(0.0, 20.0)];
            join_tiles(&mut joined, 1.0);
            assert_eq!(joined.len(), 1, "yaw {degrees}");
            let world = Geometry {
                floors: joined,
                ..Geometry::default()
            };
            let left = local(-15.0, 1.5);
            let right = local(15.0, 1.5);
            assert!(world.clear(left, right), "yaw {degrees}");
            let right_outside = local(19.5, 0.0);
            assert!(!world.clear(right_outside, right_outside), "yaw {degrees}");
            let left_outside = local(-19.5, 0.0);
            assert!(!world.clear(left_outside, left_outside), "yaw {degrees}");

            let mut gapped = vec![tile(-20.0, 0.0), tile(0.5, 20.5)];
            join_tiles(&mut gapped, 0.0);
            assert_eq!(gapped.len(), 2, "yaw {degrees}");
            let world = Geometry {
                floors: gapped,
                ..Geometry::default()
            };
            let first = local(-10.0, 0.0);
            let second = local(10.0, 0.0);
            let gap = local(0.25, 0.0);
            assert!(world.clear(first, first), "yaw {degrees}");
            assert!(world.clear(second, second), "yaw {degrees}");
            assert!(!world.clear(gap, gap), "yaw {degrees} gap");
            assert!(!world.clear(first, second), "yaw {degrees} gap sweep");
        }
    }

    #[test]
    fn joined_rotated_floor_tiles_merge_only_when_adjacent() {
        for degrees in [0.0f32, 15.0, 30.0, 45.0, -45.0, 60.0, 90.0] {
            let yaw = degrees.to_radians();
            let axis = CFrame::angles(0.0, yaw, 0.0)
                .rotation
                .x_axis
                .xz()
                .normalize();
            let perp = Vec2::new(-axis.y, axis.x);
            let to_world = |x: f32, z: f32| {
                let p = axis * x + perp * z;
                at(p.x, p.y)
            };
            let tile = |lo: f32, hi: f32| Surface {
                axis,
                area: Rect {
                    lo: Vec2::new(lo, -3.0),
                    hi: Vec2::new(hi, 3.0),
                },
                top: 0.0,
                anchor: Vec2::ZERO,
                local: Rect {
                    lo: Vec2::new(lo, -3.0),
                    hi: Vec2::new(hi, 3.0),
                },
            };
            let mut joined = vec![tile(0.0, 20.0), tile(-20.0, 0.0)];
            join_tiles(&mut joined, 1.0);
            assert_eq!(joined.len(), 1, "yaw {degrees}");
            assert_eq!(joined[0].area.lo, Vec2::new(-19.0, -2.0));
            assert_eq!(joined[0].area.hi, Vec2::new(19.0, 2.0));
            let world = Geometry {
                floors: joined,
                ..Geometry::default()
            };
            assert!(world.clear(to_world(0.0, 1.9), to_world(0.0, 1.9)));
            assert!(world.clear(to_world(-10.0, 1.9), to_world(10.0, 1.9)));
            assert!(!world.clear(to_world(0.0, 2.01), to_world(0.0, 2.01)));

            let mut gapped = vec![tile(0.005, 20.0), tile(-20.0, -0.005)];
            join_tiles(&mut gapped, 1.0);
            assert_eq!(gapped.len(), 2, "yaw {degrees}");
            let world = Geometry {
                floors: gapped,
                ..Geometry::default()
            };
            for (x, z) in [
                (0.0, 0.0),
                (0.5, 0.0),
                (-0.5, 0.0),
                (0.0, 1.9),
                (0.5, 1.9),
                (-0.5, 1.9),
            ] {
                let p = to_world(x, z);
                assert!(!world.clear(p, p), "yaw {degrees} gap ({x}, {z})");
            }
            assert!(!world.clear(to_world(-5.0, 0.0), to_world(5.0, 0.0)));
            assert!(world.clear(to_world(-10.0, 1.9), to_world(-10.0, 1.9)));
            assert!(world.clear(to_world(10.0, 1.9), to_world(10.0, 1.9)));
        }
    }

    #[test]
    fn occlusion_coverage_bridges_only_coplanar_aligned_matching_subcell_supports() {
        fn two_floors(
            left_center: Vec3,
            left_size: Vec3,
            right_center: Vec3,
            right_size: Vec3,
            reverse: bool,
            radius: f32,
        ) -> Geometry {
            let mut dom = Dom::new();
            let left = test_part(
                &mut dom,
                "Part",
                left_size,
                CFrame::from_position(left_center),
            );
            let right = test_part(
                &mut dom,
                "Part",
                right_size,
                CFrame::from_position(right_center),
            );
            let parts: [InstanceId; 2] = if reverse {
                [right, left]
            } else {
                [left, right]
            };
            build_walls(&dom, &parts, radius).with_occlusion_coverage(radius)
        }

        for reverse in [false, true] {
            let world = two_floors(
                Vec3::new(-8.0, -0.5, 0.0),
                Vec3::new(16.0, 1.0, 6.0),
                Vec3::new(8.5, -0.5, 0.0),
                Vec3::new(16.0, 1.0, 6.0),
                reverse,
                1.0,
            );
            assert!(world.clear(at(-8.0, 0.0), at(8.5, 0.0)));
            assert!(world.clear(at(-15.0, 0.0), at(15.0, 0.0)));
            assert!(world.clear(at(0.25, 0.0), at(0.25, 0.0)));

            let world = two_floors(
                Vec3::new(0.0, -0.5, -8.0),
                Vec3::new(6.0, 1.0, 16.0),
                Vec3::new(0.0, -0.5, 8.5),
                Vec3::new(6.0, 1.0, 16.0),
                reverse,
                1.0,
            );
            assert!(world.clear(at(0.0, -8.0), at(0.0, 8.5)));
            assert!(world.clear(at(0.0, 0.25), at(0.0, 0.25)));
        }

        let signed = two_floors(
            Vec3::new(-40.25, -0.5, -80.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(-23.25, -0.5, -80.0),
            Vec3::new(16.0, 1.0, 6.0),
            false,
            1.0,
        );
        assert!(signed.clear(at(-40.25, -80.0), at(-23.25, -80.0)));
        assert!(signed.clear(at(-31.75, -80.0), at(-31.75, -80.0)));

        let signed_z = two_floors(
            Vec3::new(200.0, -0.5, -40.25),
            Vec3::new(6.0, 1.0, 16.0),
            Vec3::new(200.0, -0.5, -23.25),
            Vec3::new(6.0, 1.0, 16.0),
            true,
            1.0,
        );
        assert!(signed_z.clear(at(200.0, -40.25), at(200.0, -23.25)));
        assert!(signed_z.clear(at(200.0, -31.75), at(200.0, -31.75)));

        let full_cell = two_floors(
            Vec3::new(-8.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(9.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            false,
            1.0,
        );
        assert!(full_cell.clear(at(-8.0, 0.0), at(-8.0, 0.0)));
        assert!(full_cell.clear(at(9.0, 0.0), at(9.0, 0.0)));
        assert!(!full_cell.clear(at(-8.0, 0.0), at(9.0, 0.0)));
        assert!(!full_cell.clear(at(0.5, 0.0), at(0.5, 0.0)));

        let signed_full_cell = two_floors(
            Vec3::new(-40.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(-23.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            false,
            1.0,
        );
        assert!(!signed_full_cell.clear(at(-40.0, 0.0), at(-23.0, 0.0)));
        assert!(!signed_full_cell.clear(at(-31.5, 0.0), at(-31.5, 0.0)));

        let signed_z_full = two_floors(
            Vec3::new(200.0, -0.5, -40.0),
            Vec3::new(6.0, 1.0, 16.0),
            Vec3::new(200.0, -0.5, -23.0),
            Vec3::new(6.0, 1.0, 16.0),
            false,
            1.0,
        );
        assert!(!signed_z_full.clear(at(200.0, -40.0), at(200.0, -23.0)));
        assert!(!signed_z_full.clear(at(200.0, -31.5), at(200.0, -31.5)));

        let uneven_depth = two_floors(
            Vec3::new(-8.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(8.5, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 4.0),
            false,
            1.0,
        );
        assert!(uneven_depth.clear(at(-8.0, 0.0), at(-8.0, 0.0)));
        assert!(uneven_depth.clear(at(8.5, 0.0), at(8.5, 0.0)));
        assert!(!uneven_depth.clear(at(-8.0, 0.0), at(8.5, 0.0)));
        assert!(!uneven_depth.clear(at(0.25, 0.0), at(0.25, 0.0)));

        let offset_extent = two_floors(
            Vec3::new(-8.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(8.5, -0.5, 0.5),
            Vec3::new(16.0, 1.0, 6.0),
            false,
            1.0,
        );
        assert!(!offset_extent.clear(at(-8.0, 0.0), at(8.5, 0.5)));
        assert!(!offset_extent.clear(at(0.25, 0.25), at(0.25, 0.25)));

        let not_coplanar = two_floors(
            Vec3::new(-8.0, -0.5, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            Vec3::new(8.5, -0.25, 0.0),
            Vec3::new(16.0, 1.0, 6.0),
            false,
            1.0,
        );
        assert!(!not_coplanar.clear(at(-8.0, 0.0), at(8.5, 0.0)));
        assert!(!not_coplanar.clear(at(0.25, 0.0), at(0.25, 0.0)));

        let yaw = std::f32::consts::FRAC_PI_4;
        let axis = CFrame::angles(0.0, yaw, 0.0)
            .rotation
            .x_axis
            .xz()
            .normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let local = |x: f32, z: f32| {
            let p = axis * x + perp * z;
            at(p.x, p.y)
        };
        let mut dom = Dom::new();
        let left_center = axis * -10.0;
        let right_center = axis * 10.5;
        let left = rotated_block(
            &mut dom,
            Vec3::new(left_center.x, -0.5, left_center.y),
            Vec3::new(20.0, 1.0, 6.0),
            yaw,
        );
        let right = rotated_block(
            &mut dom,
            Vec3::new(right_center.x, -0.5, right_center.y),
            Vec3::new(20.0, 1.0, 6.0),
            yaw,
        );
        let rotated = build_walls(&dom, &[left, right], 1.0).with_occlusion_coverage(1.0);
        assert!(rotated.clear(local(-10.0, 0.0), local(-10.0, 0.0)));
        assert!(rotated.clear(local(10.0, 0.0), local(10.0, 0.0)));
        assert!(!rotated.clear(local(-10.0, 0.0), local(10.0, 0.0)));
        assert!(!rotated.clear(local(0.25, 0.0), local(0.25, 0.0)));
    }
}
