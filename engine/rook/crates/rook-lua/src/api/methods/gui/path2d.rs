//! Path2D's control points and cubic Bezier queries: methods documented in
//! creator-docs Path2D, with curve math from the 2D paths guide
//! (docs/behavior/gui/path2d.md). Path2D rendering is not drawn yet.

use glam::Vec2;
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{UDim, UDim2, Vector2};
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::{Args, borrow_clone, type_name};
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
    let points = with_world(lua, |w| w.paths.get(this).to_vec());
    let table = lua.create_table_with_capacity(points.len(), 0)?;
    for (index, point) in points.into_iter().enumerate() {
        table.raw_set(index + 1, point)?;
    }
    Outcome::ret(lua, table)
}

fn index_arg(a: &Args) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(0)?))
}

fn get_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    let point = with_world(lua, |w| {
        let points = w.paths.get(this);
        if index < 1 || index as usize > points.len() {
            return None;
        }
        Some(points[index as usize - 1])
    });
    let Some(point) = point else {
        return Err(ScriptError("Control point index out of range".into()));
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
        let value = value?;
        let LuaValue::UserData(ud) = value else {
            return Err(ScriptError(format!(
                "Unable to cast {} to Path2DControlPoint",
                type_name(&value)
            )));
        };
        let Some(point) = borrow_clone::<LPath2DControlPoint>(&ud) else {
            return Err(ScriptError(
                "Unable to cast value to Path2DControlPoint".into(),
            ));
        };
        points.push(point);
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
            w.paths.points.remove(&this);
        } else {
            w.paths.points.insert(this, points);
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
        let len = w.paths.get(this).len();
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
        let points = w.paths.points.entry(this).or_default();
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
    let mut changed = false;
    with_world(lua, |w| {
        let len = w.paths.get(this).len();
        if index < 1 || index as usize > len {
            w.push_log(
                MessageType::Warning,
                "Path2D:RemoveControlPoint index out of bounds".into(),
            );
            return;
        }
        let points = w.paths.points.get_mut(&this).expect("checked length");
        points.remove(index as usize - 1);
        if points.is_empty() {
            w.paths.points.remove(&this);
        }
        changed = true;
    });
    if changed {
        control_points_changed(lua, this);
    }
    Outcome::ret(lua, ())
}

fn update_control_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a)?;
    let point = point_arg(a, 1)?;
    let mut changed = false;
    with_world(lua, |w| {
        let len = w.paths.get(this).len();
        if index < 1 || index as usize > len {
            w.push_log(
                MessageType::Warning,
                "Path2D:UpdateControlPoint index out of range".into(),
            );
            return;
        }
        let points = w.paths.points.get_mut(&this).expect("checked length");
        points[index as usize - 1] = point;
        changed = true;
    });
    if changed {
        control_points_changed(lua, this);
    }
    Outcome::ret(lua, ())
}

/// The parent container's pixel size, for lengths, tangents and bounds.
/// The path can sit under any GuiObject or collector, even through
/// Folders; an unparented path resolves scale against 1.
fn container_size(w: &mut crate::runtime::world::World, path: InstanceId) -> Vec2 {
    let mut node = w.dom.parent(path);
    while let Some(id) = node {
        if w.dom.get(id).is_none() {
            break;
        }
        let has_size = w.dom.get(id).is_some_and(|inst| {
            w.dom
                .database()
                .find_canonical_property(inst.class, "AbsoluteSize")
                .is_some()
        });
        if has_size || w.dom.is_a(id, "GuiBase2d") || w.dom.is_a(id, "LayerCollector") {
            w.gui.sync_for(&mut w.dom, id);
            if let Some(size) = w.dom.vector2_property(id, "AbsoluteSize") {
                return size.0;
            }
        }
        node = w.dom.parent(id);
    }
    Vec2::ONE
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

#[derive(Debug, Clone, Copy)]
struct Cubic {
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    p3: Vec2,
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

fn pixel_cubics(points: &[LPath2DControlPoint], closed: bool, size: Vec2) -> Vec<Cubic> {
    segments(points, closed)
        .into_iter()
        .map(|(a, b)| {
            let p0 = resolve_point(a.position, size);
            let p3 = resolve_point(b.position, size);
            let p1 = p0 + resolve_point(a.right, size);
            let p2 = p3 + resolve_point(b.left, size);
            Cubic { p0, p1, p2, p3 }
        })
        .collect()
}

fn udim_bezier(a: UDim, b: UDim, c: UDim, d: UDim, t: f32) -> UDim {
    let mt = 1.0 - t;
    let w0 = mt * mt * mt;
    let w1 = 3.0 * mt * mt * t;
    let w2 = 3.0 * mt * t * t;
    let w3 = t * t * t;
    let scale = a.scale * w0 + b.scale * w1 + c.scale * w2 + d.scale * w3;
    let offset = f64::from(a.offset) * f64::from(w0)
        + f64::from(b.offset) * f64::from(w1)
        + f64::from(c.offset) * f64::from(w2)
        + f64::from(d.offset) * f64::from(w3);
    UDim::new(scale, rook_types::int32(offset))
}

fn udim2_bezier(a: LPath2DControlPoint, b: LPath2DControlPoint, t: f32) -> UDim2 {
    let p1 = a.position + a.right;
    let p2 = b.position + b.left;
    UDim2 {
        x: udim_bezier(a.position.x, p1.x, p2.x, b.position.x, t),
        y: udim_bezier(a.position.y, p1.y, p2.y, b.position.y, t),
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

fn position_udim(points: &[LPath2DControlPoint], closed: bool, t: f32) -> Option<UDim2> {
    let segs = segments(points, closed);
    if segs.is_empty() {
        return None;
    }
    let (index, local) = parameter_at(t, segs.len());
    let (a, b) = segs[index];
    Some(udim2_bezier(a, b, local))
}

fn gauss_length(c: Cubic) -> f32 {
    partial_length(c, 1.0)
}

fn partial_length(c: Cubic, u: f32) -> f32 {
    // Map the quadrature nodes to [0, u]. Scaling the control points
    // would scale the entire length and assume constant traversal speed.
    let half = 0.5 * u;
    const X: [f32; 4] = [0.183_434_64, 0.525_532_4, 0.796_666_5, 0.960_289_86];
    const W: [f32; 4] = [0.362_683_78, 0.313_706_65, 0.222_381_03, 0.101_228_54];
    let mut sum = 0.0;
    for (x, w) in X.iter().zip(W.iter()) {
        sum += w * c.derivative(half - half * x).length();
        sum += w * c.derivative(half + half * x).length();
    }
    half * sum
}

fn arc_parameter(cubics: &[Cubic], t: f32) -> f32 {
    if cubics.is_empty() {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let lengths: Vec<f32> = cubics.iter().map(|&c| gauss_length(c)).collect();
    let total: f32 = lengths.iter().sum();
    if !total.is_finite() || total <= 0.0 {
        return t;
    }
    let target = t * total;
    let mut acc = 0.0;
    for (index, (&c, &length)) in cubics.iter().zip(lengths.iter()).enumerate() {
        if acc + length >= target || index + 1 == cubics.len() {
            let local = (target - acc).clamp(0.0, length);
            let mut lo = 0.0f32;
            let mut hi = 1.0f32;
            for _ in 0..32 {
                let mid = (lo + hi) * 0.5;
                let distance = partial_length(c, mid);
                if (distance - local).abs() <= 4.0 * f32::EPSILON * local {
                    return (index as f32 + mid) / cubics.len() as f32;
                }
                if distance < local {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let u = (lo + hi) * 0.5;
            return (index as f32 + u) / cubics.len() as f32;
        }
        acc += length;
    }
    t
}

fn get_length(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    let length: f32 = if cubics.is_empty() {
        0.0
    } else {
        cubics.into_iter().map(gauss_length).sum()
    };
    Outcome::ret(lua, length as f64)
}

fn get_bounding_rect(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let closed = closed_property(lua, this);
    let thickness = thickness_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let mut min = Vec2::ZERO;
    let mut max = Vec2::ZERO;
    let has_points = !points.is_empty();
    if has_points {
        let cubics = pixel_cubics(&points, closed, size);
        if let Some(first_cubic) = cubics.first() {
            let (lo, hi) = first_cubic.loose_bounds();
            min = lo;
            max = hi;
            for cubic in cubics.iter().skip(1) {
                let (lo, hi) = cubic.loose_bounds();
                min = min.min(lo);
                max = max.max(hi);
            }
        } else {
            let p = resolve_point(points[0].position, size);
            min = p;
            max = p;
        }
        let half = thickness * 0.5;
        min -= Vec2::splat(half);
        max += Vec2::splat(half);
    }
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
    let points = with_world(lua, |w| w.paths.get(this).to_vec());
    let Some(position) = position_udim(&points, closed, t) else {
        return Err(ScriptError(
            "Path2D must have at least 2 control points".into(),
        ));
    };
    Outcome::ret(lua, LUDim2(position))
}

fn get_position_on_curve_arc_length(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(ScriptError(
            "Path2D must have at least 2 control points".into(),
        ));
    }
    let parameter = arc_parameter(&cubics, t);
    let position = position_udim(&points, closed, parameter).expect("cubics nonempty");
    Outcome::ret(lua, LUDim2(position))
}

fn tangent_at(cubics: &[Cubic], t: f32) -> Vec2 {
    let (index, local) = parameter_at(t, cubics.len());
    cubics[index].derivative(local) * cubics.len() as f32
}

fn get_tangent_on_curve(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(ScriptError(
            "Path2D must have at least 2 control points".into(),
        ));
    }
    let tangent = tangent_at(&cubics, t.clamp(0.0, 1.0));
    Outcome::ret(lua, LVector2(Vector2::new(tangent.x, tangent.y)))
}

fn get_tangent_on_curve_arc_length(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = t_arg(a)?;
    let closed = closed_property(lua, this);
    let (points, size) = with_world(lua, |w| {
        let points = w.paths.get(this).to_vec();
        let size = container_size(w, this);
        (points, size)
    });
    let cubics = pixel_cubics(&points, closed, size);
    if cubics.is_empty() {
        return Err(ScriptError(
            "Path2D must have at least 2 control points".into(),
        ));
    }
    let parameter = arc_parameter(&cubics, t);
    let tangent = tangent_at(&cubics, parameter);
    Outcome::ret(lua, LVector2(Vector2::new(tangent.x, tangent.y)))
}
