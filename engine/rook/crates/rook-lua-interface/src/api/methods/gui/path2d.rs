//! Path2D's control points and Bezier queries: methods documented in
//! creator-docs Path2D, with curve math from the 2D paths guide
//! (docs/behavior/gui/path2d.md). A section is a line, a quadratic or a
//! cubic depending on which of its two handles are set. Path2D rendering
//! is not drawn yet.

use crate::interface_area::INTERFACE;
use glam::{DVec2, Vec2};
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{UDim, UDim2, Vector2};
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, borrow_clone};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;
use crate::types::LUDim2;
use crate::types::LVector2;
use crate::types::gui::udim::LPath2DControlPoint;

const MAX_CONTROL_POINTS: usize = 100;

/// Every Path2D's control points, by instance. Path2D's control points
/// are runtime state; rendering and place serialization are not written
/// yet.
#[derive(Debug, Default)]
pub(crate) struct Paths {
    points: FxHashMap<InstanceId, Vec<LPath2DControlPoint>>,
}

impl Paths {
    pub(crate) fn get(&self, path: InstanceId) -> &[LPath2DControlPoint] {
        self.points.get(&path).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.points.remove(&id);
    }
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Path2D", "GetBoundingRect") => get_bounding_rect,
        ("Path2D", "GetControlPoint") => get_control_point,
        ("Path2D", "GetControlPoints") => get_control_points,
        ("Path2D", "GetLength") => get_length,
        ("Path2D", "GetMaxControlPoints") => get_max_control_points,
        ("Path2D", "GetPositionOnCurve") => get_position_on_curve,
        ("Path2D", "GetPositionOnCurveArcLength") => get_position_on_curve_arc_length,
        ("Path2D", "GetTangentOnCurve") => get_tangent_on_curve,
        ("Path2D", "GetTangentOnCurveArcLength") => get_tangent_on_curve_arc_length,
        ("Path2D", "InsertControlPoint") => insert_control_point,
        ("Path2D", "RemoveControlPoint") => remove_control_point,
        ("Path2D", "SetControlPoints") => set_control_points,
        ("Path2D", "UpdateControlPoint") => update_control_point,
        _ => return None,
    })
}

fn get_max_control_points(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, MAX_CONTROL_POINTS as i32)
}

fn get_control_points(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let points = with_world(lua, |w| w.area[INTERFACE].paths.get(this).to_vec());
    let table = lua.create_table_with_capacity(points.len(), 0)?;
    for (index, point) in points.into_iter().enumerate() {
        table.raw_set(index + 1, point)?;
    }
    Outcome::ret(lua, table)
}

fn out_of_bounds(method: &str, index: i32) -> ScriptError {
    ScriptError(format!(
        "Path2D:{method}() at index {index} access out of bounds"
    ))
}

fn no_segments(method: &str) -> ScriptError {
    ScriptError(format!(
        "Path2D:{method}() attempting to query with zero segments"
    ))
}

fn index_arg(a: &Args) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(0)?.round()))
}

fn get_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    let point = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this);
        if index < 1 || index as usize > points.len() {
            return None;
        }
        Some(points[index as usize - 1])
    });
    let Some(point) = point else {
        return Err(out_of_bounds("GetControlPoint", index));
    };
    Outcome::ret(lua, point)
}

fn point_arg(a: &Args, i: usize) -> ApiResult<LPath2DControlPoint> {
    a.userdata::<LPath2DControlPoint>(i, "Path2DControlPoint")
}

fn warn(lua: &Lua, message: &str) {
    with_world(lua, |w| {
        w.push_log(MessageType::Warning, message.to_owned())
    });
}

fn control_points_changed(lua: &Lua, this: InstanceId) {
    fire(lua, &SignalKey::event(this, "ControlPointChanged"), &[]);
}

fn set_control_points(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let mut points = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        let point = match value? {
            LuaValue::UserData(ud) => borrow_clone::<LPath2DControlPoint>(&ud),
            _ => None,
        };
        points.push(point.ok_or_else(|| ScriptError("Variant cast failed".into()))?);
    }
    if points.len() > MAX_CONTROL_POINTS {
        warn(
            lua,
            &format!(
                "Path2D:SetControlPoints cannot have more than {MAX_CONTROL_POINTS} control points"
            ),
        );
        return Outcome::ret(lua, ());
    }
    with_world(lua, |w| {
        if points.is_empty() {
            w.area[INTERFACE].paths.points.remove(&this);
        } else {
            w.area[INTERFACE].paths.points.insert(this, points);
        }
    });
    control_points_changed(lua, this);
    Outcome::ret(lua, ())
}

fn insert_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    let point = point_arg(a, 1)?;
    let mut changed = false;
    with_world(lua, |w| {
        let len = w.area[INTERFACE].paths.get(this).len();
        if len >= MAX_CONTROL_POINTS {
            w.push_log(
                MessageType::Warning,
                format!(
                    "Path2D:InsertControlPoint cannot have more than {MAX_CONTROL_POINTS} control points"
                ),
            );
            return;
        }
        if index < 1 || index as usize > len + 1 {
            w.push_log(
                MessageType::Warning,
                "Path2D:InsertControlPoint index out of bounds".into(),
            );
            return;
        }
        let points = w.area[INTERFACE].paths.points.entry(this).or_default();
        points.insert(index as usize - 1, point);
        changed = true;
    });
    if changed {
        control_points_changed(lua, this);
    }
    Outcome::ret(lua, ())
}

fn remove_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    with_world(lua, |w| {
        if index < 1 || index as usize > w.area[INTERFACE].paths.get(this).len() {
            return Err(out_of_bounds("RemoveControlPoint", index));
        }
        let points = w.area[INTERFACE]
            .paths
            .points
            .get_mut(&this)
            .expect("checked length");
        points.remove(index as usize - 1);
        if points.is_empty() {
            w.area[INTERFACE].paths.points.remove(&this);
        }
        Ok(())
    })?;
    control_points_changed(lua, this);
    Outcome::ret(lua, ())
}

fn update_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    let point = point_arg(a, 1)?;
    with_world(lua, |w| {
        if index < 1 || index as usize > w.area[INTERFACE].paths.get(this).len() {
            return Err(out_of_bounds("UpdateControlPoint", index));
        }
        let points = w.area[INTERFACE]
            .paths
            .points
            .get_mut(&this)
            .expect("checked length");
        points[index as usize - 1] = point;
        Ok(())
    })?;
    control_points_changed(lua, this);
    Outcome::ret(lua, ())
}

/// The parent container's pixel size, for lengths, tangents and bounds.
/// The path can sit under any GuiObject or collector, even through
/// Folders; an unparented path resolves scale against 1.
fn container_size(w: &mut crate::runtime::world::World, path: InstanceId) -> Vec2 {
    container(w, path).map_or(Vec2::ONE, |(_, size)| size)
}

#[derive(Debug, Clone, Copy)]
struct Placement {
    origin: Vec2,
    rotation: f32,
    half: Vec2,
}

impl Placement {
    fn point(self, p: Vec2) -> Vec2 {
        self.origin + self.half + Vec2::from_angle(self.rotation).rotate(p - self.half)
    }

    fn cubic(self, c: Cubic) -> Cubic {
        Cubic {
            p0: self.point(c.p0),
            p1: self.point(c.p1),
            p2: self.point(c.p2),
            p3: self.point(c.p3),
            control: c.control.map(|p| self.point(p)),
        }
    }
}

fn last_placement(w: &crate::runtime::world::World, path: InstanceId) -> Placement {
    let Some(id) = container_node(w, path) else {
        return Placement {
            origin: Vec2::ZERO,
            rotation: 0.0,
            half: Vec2::ZERO,
        };
    };
    let mut origin = (w.dom.vector2_property(id, "AbsolutePosition")).map_or(Vec2::ZERO, |p| p.0);
    let rotation = (w.dom.float_property(id, "AbsoluteRotation")).unwrap_or(0.0);
    let screen = std::iter::successors(Some(id), |&node| w.dom.parent(node))
        .find(|&node| w.dom.is_a(node, "ScreenGui"));
    if let Some(screen) = screen {
        origin.y += if w.is_client {
            rook_gui::GUI_INSET
        } else {
            let covered = w.dom.vector2_property(screen, "AbsolutePosition");
            covered.map_or(0.0, |position| -position.0.y)
        };
    }
    Placement {
        origin,
        rotation: rotation.to_radians(),
        half: (w.dom.vector2_property(id, "AbsoluteSize")).map_or(Vec2::ZERO, |s| s.0 * 0.5),
    }
}

fn container_node(w: &crate::runtime::world::World, path: InstanceId) -> Option<InstanceId> {
    std::iter::successors(w.dom.parent(path), |&node| w.dom.parent(node))
        .take_while(|&node| w.dom.get(node).is_some())
        .find(|&node| w.dom.is_a(node, "GuiBase2d") || w.dom.is_a(node, "LayerCollector"))
}

fn container(w: &mut crate::runtime::world::World, path: InstanceId) -> Option<(InstanceId, Vec2)> {
    let id = container_node(w, path)?;
    w.gui.sync_for(&mut w.dom, id);
    Some((id, w.dom.vector2_property(id, "AbsoluteSize")?.0))
}

fn has_valid_parent(w: &crate::runtime::world::World, path: InstanceId) -> bool {
    container_node(w, path).is_some()
}

fn require_parent(lua: &Lua, this: InstanceId) -> ApiResult<()> {
    if with_world(lua, |w| has_valid_parent(w, this)) {
        Ok(())
    } else {
        Err(ScriptError(
            "Attempting to use Path2D with invalid parent".into(),
        ))
    }
}

fn closed_property(lua: &Lua, this: InstanceId) -> bool {
    with_world(lua, |w| w.dom.bool_property(this, "Closed") == Some(true))
}

fn thickness_property(lua: &Lua, this: InstanceId) -> f32 {
    let value = with_world(lua, |w| w.dom.float_property(this, "Thickness")).unwrap_or(1.0);
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        1.0
    }
}

fn segments(
    points: &[LPath2DControlPoint],
    closed: bool,
) -> Vec<(LPath2DControlPoint, LPath2DControlPoint)> {
    if points.len() < 2 {
        return Vec::new();
    }
    let mut out: Vec<_> = points.windows(2).map(|w| (w[0], w[1])).collect();
    if closed && points.len() >= 3 {
        out.push((points[points.len() - 1], points[0]));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cubic {
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    p3: Vec2,
    control: Option<Vec2>,
}

impl Cubic {
    fn at(self, t: f32) -> Vec2 {
        let mt = 1.0 - t;
        self.p0 * (mt * mt * mt)
            + self.p1 * (3.0 * mt * mt * t)
            + self.p2 * (3.0 * mt * t * t)
            + self.p3 * (t * t * t)
    }

    fn derivative(self, t: f32) -> Vec2 {
        let mt = 1.0 - t;
        (self.p1 - self.p0) * (3.0 * mt * mt)
            + (self.p2 - self.p1) * (6.0 * mt * t)
            + (self.p3 - self.p2) * (3.0 * t * t)
    }

    fn loose_bounds(self) -> (Vec2, Vec2) {
        let mut min = self.p0.min(self.p3);
        let mut max = self.p0.max(self.p3);
        for axis in [0u8, 1] {
            let (a, b, c, d) = (
                self.p0.to_array()[usize::from(axis)],
                self.p1.to_array()[usize::from(axis)],
                self.p2.to_array()[usize::from(axis)],
                self.p3.to_array()[usize::from(axis)],
            );
            let qa = 3.0 * (-a + 3.0 * b - 3.0 * c + d);
            let qb = 6.0 * (a - 2.0 * b + c);
            let qc = 3.0 * (b - a);
            let mut consider = |t: f32| {
                if (0.0..=1.0).contains(&t) {
                    let p = self.at(t);
                    min = min.min(p);
                    max = max.max(p);
                }
            };
            if qa.abs() < 1e-9 {
                if qb.abs() > 1e-9 {
                    consider(-qc / qb);
                }
            } else {
                let disc = qb * qb - 4.0 * qa * qc;
                if disc >= 0.0 {
                    let root = disc.sqrt();
                    consider((-qb - root) / (2.0 * qa));
                    consider((-qb + root) / (2.0 * qa));
                }
            }
        }
        (min, max)
    }
}

fn resolve_point(udim: UDim2, size: Vec2) -> Vec2 {
    Vec2::new(udim.x.resolve(size.x), udim.y.resolve(size.y))
}

fn zero(udim: UDim2) -> bool {
    udim.x.scale == 0.0 && udim.x.offset == 0 && udim.y.scale == 0.0 && udim.y.offset == 0
}

fn straight(a: LPath2DControlPoint, b: LPath2DControlPoint) -> bool {
    zero(a.right) && zero(b.left)
}

/// A section with exactly one nonzero handle is a quadratic Bezier in
/// Studio, controlled by the handled endpoint plus that tangent:
/// `P0 + first.RightTangent` or `P1 + second.LeftTangent`. Returns the
/// control point in UDim space, where the quadratic weights are applied
/// before each axis is normalized or truncated.
fn quadratic_control(a: LPath2DControlPoint, b: LPath2DControlPoint) -> Option<UDim2> {
    match (zero(a.right), zero(b.left)) {
        (false, true) => Some(a.position + a.right),
        (true, false) => Some(b.position + b.left),
        _ => None,
    }
}

fn line_cubic(p0: Vec2, p3: Vec2) -> Cubic {
    let step = (p3 - p0) / 3.0;
    Cubic {
        p0,
        p1: p0 + step,
        p2: p0 + step * 2.0,
        p3,
        control: None,
    }
}

/// The exact cubic form of a quadratic: `P1 = P0 + 2/3 (C - P0)` and
/// `P2 = P3 + 2/3 (C - P3)` reproduce its position and derivative at every
/// parameter, so length, bounds and arc mapping stay cubic-only.
fn elevate_quadratic(p0: Vec2, control: Vec2, p3: Vec2) -> Cubic {
    let k = 2.0 / 3.0;
    Cubic {
        p0,
        p1: p0 + (control - p0) * k,
        p2: p3 + (control - p3) * k,
        p3,
        control: Some(control),
    }
}

fn pixel_cubics(points: &[LPath2DControlPoint], closed: bool, size: Vec2) -> Vec<Cubic> {
    segments(points, closed)
        .into_iter()
        .map(|(a, b)| {
            let p0 = resolve_point(a.position, size);
            let p3 = resolve_point(b.position, size);
            if straight(a, b) {
                return line_cubic(p0, p3);
            }
            let p1 = p0 + resolve_point(a.right, size);
            let p2 = p3 + resolve_point(b.left, size);
            if zero(a.right) || zero(b.left) {
                let control = if zero(b.left) { p1 } else { p2 };
                return elevate_quadratic(p0, control, p3);
            }
            Cubic {
                p0,
                p1,
                p2,
                p3,
                control: None,
            }
        })
        .collect()
}

/// One UDim component kept in floating point until the result is
/// converted. In a sized parent each component is normalized to scale
/// before the Bezier weights are applied, so offsets only stay offsets
/// (and are truncated) when that axis has no size to divide them by.
#[derive(Debug, Clone, Copy)]
struct UDimValue {
    scale: f64,
    offset: f64,
}

impl UDimValue {
    /// Studio returns GetPositionOnCurve as pure scale UDim2s inside a
    /// sized parent, adding each offset divided by that axis's
    /// AbsoluteSize; with a zero-size axis it keeps the scale and the
    /// truncated offset (measured on 2026-12-20).
    fn axis(udim: UDim, size: f32) -> Self {
        if size == 0.0 {
            Self {
                scale: f64::from(udim.scale),
                offset: f64::from(udim.offset),
            }
        } else {
            Self {
                scale: f64::from(udim.scale) + f64::from(udim.offset) / f64::from(size),
                offset: 0.0,
            }
        }
    }

    fn to_udim(self) -> UDim {
        UDim::new(self.scale as f32, rook_types::int32(self.offset))
    }
}

fn udim_bezier(a: UDimValue, b: UDimValue, c: UDimValue, d: UDimValue, t: f32) -> UDimValue {
    let t = f64::from(t);
    let mt = 1.0 - t;
    let w0 = mt * mt * mt;
    let w1 = 3.0 * mt * mt * t;
    let w2 = 3.0 * mt * t * t;
    let w3 = t * t * t;
    UDimValue {
        scale: a.scale * w0 + b.scale * w1 + c.scale * w2 + d.scale * w3,
        offset: a.offset * w0 + b.offset * w1 + c.offset * w2 + d.offset * w3,
    }
}

fn udim_lerp(a: UDimValue, b: UDimValue, t: f32) -> UDimValue {
    let t = f64::from(t);
    UDimValue {
        scale: a.scale + (b.scale - a.scale) * t,
        offset: a.offset + (b.offset - a.offset) * t,
    }
}

fn udim_quadratic(a: UDimValue, control: UDimValue, b: UDimValue, t: f32) -> UDimValue {
    let t = f64::from(t);
    let mt = 1.0 - t;
    let w0 = mt * mt;
    let w1 = 2.0 * mt * t;
    let w2 = t * t;
    UDimValue {
        scale: a.scale * w0 + control.scale * w1 + b.scale * w2,
        offset: a.offset * w0 + control.offset * w1 + b.offset * w2,
    }
}

fn udim2_bezier(a: LPath2DControlPoint, b: LPath2DControlPoint, t: f32, size: Vec2) -> UDim2 {
    let (ax, ay) = (
        UDimValue::axis(a.position.x, size.x),
        UDimValue::axis(a.position.y, size.y),
    );
    let (bx, by) = (
        UDimValue::axis(b.position.x, size.x),
        UDimValue::axis(b.position.y, size.y),
    );
    if straight(a, b) {
        return UDim2 {
            x: udim_lerp(ax, bx, t).to_udim(),
            y: udim_lerp(ay, by, t).to_udim(),
        };
    }
    if let Some(control) = quadratic_control(a, b) {
        return UDim2 {
            x: udim_quadratic(ax, UDimValue::axis(control.x, size.x), bx, t).to_udim(),
            y: udim_quadratic(ay, UDimValue::axis(control.y, size.y), by, t).to_udim(),
        };
    }
    let p1 = a.position + a.right;
    let p2 = b.position + b.left;
    UDim2 {
        x: udim_bezier(
            ax,
            UDimValue::axis(p1.x, size.x),
            UDimValue::axis(p2.x, size.x),
            bx,
            t,
        )
        .to_udim(),
        y: udim_bezier(
            ay,
            UDimValue::axis(p1.y, size.y),
            UDimValue::axis(p2.y, size.y),
            by,
            t,
        )
        .to_udim(),
    }
}

fn parameter_at(t: f32, segment_count: usize) -> (usize, f32) {
    if segment_count == 0 {
        return (0, 0.0);
    }
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        return (segment_count - 1, 1.0);
    }
    let u = t * segment_count as f32;
    let index = (u.floor() as usize).min(segment_count - 1);
    (index, (u - index as f32).clamp(0.0, 1.0))
}

fn position_udim(
    points: &[LPath2DControlPoint],
    closed: bool,
    at: impl FnOnce(usize) -> (usize, f32),
    size: Vec2,
) -> Option<UDim2> {
    let segs = segments(points, closed);
    if segs.is_empty() {
        return None;
    }
    let (index, local) = at(segs.len());
    let (a, b) = segs[index];
    Some(udim2_bezier(a, b, local, size))
}

const GAUSS_NODES: [f64; 4] = [
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];
const GAUSS_WEIGHTS: [f64; 4] = [
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_5,
    0.101_228_536_290_376_3,
];
const LENGTH_TOLERANCE: f64 = 1e-9;
const LENGTH_DEPTH: u32 = 12;

fn speed(c: Cubic, t: f64) -> f64 {
    let (p0, p1, p2, p3) = (
        (f64::from(c.p0.x), f64::from(c.p0.y)),
        (f64::from(c.p1.x), f64::from(c.p1.y)),
        (f64::from(c.p2.x), f64::from(c.p2.y)),
        (f64::from(c.p3.x), f64::from(c.p3.y)),
    );
    let mt = 1.0 - t;
    let dx = (p1.0 - p0.0) * (3.0 * mt * mt)
        + (p2.0 - p1.0) * (6.0 * mt * t)
        + (p3.0 - p2.0) * (3.0 * t * t);
    let dy = (p1.1 - p0.1) * (3.0 * mt * mt)
        + (p2.1 - p1.1) * (6.0 * mt * t)
        + (p3.1 - p2.1) * (3.0 * t * t);
    dx.hypot(dy)
}

fn gauss_interval(c: Cubic, a: f64, b: f64) -> f64 {
    let half = 0.5 * (b - a);
    let mid = 0.5 * (a + b);
    let mut sum = 0.0;
    for (&x, &w) in GAUSS_NODES.iter().zip(GAUSS_WEIGHTS.iter()) {
        sum += w * speed(c, mid - half * x);
        sum += w * speed(c, mid + half * x);
    }
    half * sum
}

fn integrate(c: Cubic, a: f64, b: f64, whole: f64, depth: u32) -> f64 {
    let mid = 0.5 * (a + b);
    let left = gauss_interval(c, a, mid);
    let right = gauss_interval(c, mid, b);
    let split = left + right;
    if depth == 0 || (split - whole).abs() <= LENGTH_TOLERANCE * (1.0 + split.abs()) {
        return split;
    }
    integrate(c, a, mid, left, depth - 1) + integrate(c, mid, b, right, depth - 1)
}

const FLATNESS: f64 = 1e-5;
const FLATTEN_DEPTH: u32 = 16;

fn exact_point(c: Cubic, t: f64) -> DVec2 {
    let mt = 1.0 - t;
    match c.control {
        Some(control) => {
            c.p0.as_dvec2() * (mt * mt)
                + control.as_dvec2() * (2.0 * mt * t)
                + c.p3.as_dvec2() * (t * t)
        }
        None => {
            c.p0.as_dvec2() * (mt * mt * mt)
                + c.p1.as_dvec2() * (3.0 * mt * mt * t)
                + c.p2.as_dvec2() * (3.0 * mt * t * t)
                + c.p3.as_dvec2() * (t * t * t)
        }
    }
}

fn halved_length(c: Cubic, (a, start): (f64, DVec2), (b, end): (f64, DVec2), depth: u32) -> f64 {
    let m = (a + b) * 0.5;
    let middle = exact_point(c, m);
    let halves = start.distance(middle) + middle.distance(end);
    let excess = halves - start.distance(end);
    if depth == 0 || excess <= FLATNESS {
        return halves + excess / 3.0;
    }
    halved_length(c, (a, start), (m, middle), depth - 1)
        + halved_length(c, (m, middle), (b, end), depth - 1)
}

fn section_length(c: Cubic) -> f64 {
    let ends = (exact_point(c, 0.0), exact_point(c, 1.0));
    halved_length(c, (0.0, ends.0), (1.0, ends.1), FLATTEN_DEPTH)
}

fn partial_length(c: Cubic, u: f64) -> f64 {
    let whole = gauss_interval(c, 0.0, u);
    integrate(c, 0.0, u, whole, LENGTH_DEPTH)
}

fn arc_bisect(c: Cubic, distance: f64) -> f64 {
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for _ in 0..32 {
        let mid = (lo + hi) * 0.5;
        let reached = partial_length(c, mid);
        if (reached - distance).abs() <= 4.0 * f64::from(f32::EPSILON) * distance {
            return mid;
        }
        if reached < distance {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

const ARC_STEPS: u32 = 32;

fn arc_steps(c: Cubic, distance: f64) -> Option<f64> {
    let h = distance / f64::from(ARC_STEPS);
    let rate = |u: f64| 1.0 / speed(c, u);
    let mut u = 0.0;
    for _ in 0..ARC_STEPS {
        let k1 = rate(u);
        let k2 = rate(u + h / 2.0 * k1);
        let k3 = rate(u + h / 2.0 * k2);
        let k4 = rate(u + h * k3);
        u += h * (k1 + 2.0 * k2 + 2.0 * k3 + k4) / 6.0;
    }
    u.is_finite().then_some(u)
}

fn arc_parameter(cubics: &[Cubic], t: f32) -> (usize, f32) {
    let t = t.clamp(0.0, 1.0);
    let lengths: Vec<f64> = cubics.iter().map(|&c| section_length(c)).collect();
    let total: f64 = lengths.iter().sum();
    if t <= 0.0 || !total.is_finite() || total <= 0.0 {
        return parameter_at(t, cubics.len());
    }
    let mut left = f64::from(t) * total;
    for (index, (&c, &length)) in cubics.iter().zip(&lengths).enumerate() {
        if left <= length || index + 1 == cubics.len() {
            let distance = left.min(length);
            if c == line_cubic(c.p0, c.p3) {
                return (index, (distance / length) as f32);
            }
            let u = arc_steps(c, distance).unwrap_or_else(|| arc_bisect(c, distance));
            return (index, u as f32);
        }
        left -= length;
    }
    parameter_at(t, cubics.len())
}

fn get_length(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    let length: f64 = if cubics.is_empty() {
        0.0
    } else {
        require_parent(lua, this)?;
        cubics.into_iter().map(section_length).sum()
    };
    Outcome::ret(lua, length)
}

fn get_bounding_rect(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let closed = closed_property(lua, this);
    let thickness = thickness_property(lua, this);
    let (points, size, placement) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let mut placement = last_placement(w, this);
        let size = container_size(w, this);
        if placement.half == Vec2::ZERO {
            placement = last_placement(w, this);
        }
        (points, size, placement)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if !cubics.is_empty() {
        require_parent(lua, this)?;
    }
    let bounds = if cubics.is_empty() {
        points.first().map(|point| {
            let p = placement.point(resolve_point(point.position, size));
            (p, p)
        })
    } else {
        cubics
            .iter()
            .map(|&cubic| placement.cubic(cubic).loose_bounds())
            .reduce(|(min, max), (lo, hi)| (min.min(lo), max.max(hi)))
    };
    let (min, max) = bounds.map_or((Vec2::MIN, Vec2::MAX), |(min, max)| {
        let around = if thickness > 0.0 {
            Vec2::splat(thickness / 2.0 + 0.5)
        } else {
            Vec2::ZERO
        };
        (min - around, max + around)
    });
    Outcome::ret(
        lua,
        crate::types::LRect(rbx_types::Rect::new(
            rbx_types::Vector2::new(min.x, min.y),
            rbx_types::Vector2::new(max.x, max.y),
        )),
    )
}

fn t_arg(a: &Args) -> ApiResult<f32> {
    Ok(a.number(0)? as f32)
}

fn get_position_on_curve(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let Some(position) = position_udim(&points, closed, |count| parameter_at(t, count), size)
    else {
        return Err(no_segments("GetPositionOnCurve"));
    };
    require_parent(lua, this)?;
    Outcome::ret(lua, LUDim2(position))
}

fn get_position_on_curve_arc_length(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(no_segments("GetPositionOnCurveArcLength"));
    }
    require_parent(lua, this)?;
    let parameter = arc_parameter(&cubics, t);
    let position = position_udim(&points, closed, |_| parameter, size).expect("cubics nonempty");
    Outcome::ret(lua, LUDim2(position))
}

fn tangent_at(cubics: &[Cubic], (index, local): (usize, f32)) -> Vec2 {
    cubics[index].derivative(local)
}

fn get_tangent_on_curve(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(no_segments("GetTangentOnCurve"));
    }
    require_parent(lua, this)?;
    let tangent = tangent_at(&cubics, parameter_at(t, cubics.len()));
    Outcome::ret(lua, LVector2(Vector2::new(tangent.x, tangent.y)))
}

fn get_tangent_on_curve_arc_length(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.area[INTERFACE].paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(no_segments("GetTangentOnCurveArcLength"));
    }
    require_parent(lua, this)?;
    let parameter = arc_parameter(&cubics, t);
    let tangent = tangent_at(&cubics, parameter);
    Outcome::ret(lua, LVector2(Vector2::new(tangent.x, tangent.y)))
}
