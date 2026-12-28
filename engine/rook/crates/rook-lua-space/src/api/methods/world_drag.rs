use glam::{Mat3, Quat, Vec3};
use mlua::{Function, IntoLua, Lua, Value as LuaValue};
use rbx_types::Ray;
use rook_dom::InstanceId;
use rook_types::{CFrame, Value, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::api::signal::LConnection;
use crate::runtime::ctx::args::{Args, borrow_clone};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{ConnectionId, SignalKey};
use crate::runtime::threads::fire;
use crate::runtime::world::{Handler, MessageType, World};
use crate::space_area::SPACE;
use crate::types::{LCFrame, LRay};

#[derive(Debug, Clone)]
struct Constraint {
    connection: ConnectionId,
    priority: i32,
    function: Function,
}

#[derive(Debug, Clone)]
struct ActiveDrag {
    detector: InstanceId,
    target: InstanceId,
    reference: CFrame,
    start_pivot: CFrame,
    start_hit: Vec3,
    grab_local: Vec3,
    last_ray: Ray,
    view_frame: CFrame,
    drag_frame: CFrame,
    anchored: Vec<InstanceId>,
    physical_target: Option<CFrame>,
}

#[derive(Debug, Clone)]
struct DraggerDrag {
    mouse_part: InstanceId,
    parts: Vec<InstanceId>,
    grab_local: Vec3,
    down_point: Vec3,
    base: Vec<(InstanceId, CFrame)>,
    active: bool,
    surface: Mat3,
    resting_on: Option<InstanceId>,
    held: Vec<(InstanceId, bool)>,
    column: Option<FxHashSet<InstanceId>>,
    last_hit: Option<(Vec3, Vec3)>,
    dropped_at_origin: bool,
    refused: bool,
    placed: bool,
}

impl DraggerDrag {
    fn contains(&self, id: InstanceId) -> bool {
        self.mouse_part == id || self.parts.contains(&id)
    }
}

/// What [`WorldDrag::forget`] found in the state of a freed instance:
/// parts to unanchor, parts whose joints to reseat and joints to enable.
#[derive(Debug, Default)]
pub(crate) struct Forgotten {
    pub anchored: Vec<InstanceId>,
    pub reseat: Vec<InstanceId>,
    pub joints: Vec<InstanceId>,
}

#[derive(Debug, Default)]
pub(crate) struct WorldDrag {
    style_fns: FxHashMap<InstanceId, Function>,
    permission_fns: FxHashMap<InstanceId, Function>,
    constraints: FxHashMap<InstanceId, Vec<Constraint>>,
    active: FxHashMap<InstanceId, ActiveDrag>,
    draggers: FxHashMap<InstanceId, DraggerDrag>,
    released: FxHashSet<InstanceId>,
}

impl WorldDrag {
    pub(crate) fn forget(&mut self, id: InstanceId) -> Forgotten {
        self.style_fns.remove(&id);
        self.permission_fns.remove(&id);
        self.constraints.remove(&id);
        self.released.remove(&id);
        let mut forgotten = Forgotten::default();
        self.active.retain(|_, active| {
            if active.detector == id || active.target == id {
                forgotten.anchored.extend(active.anchored.iter().copied());
                false
            } else {
                true
            }
        });
        let mut cancelled = Vec::new();
        self.draggers.retain(|&dragger, drag| {
            if dragger == id || drag.contains(id) {
                cancelled.push(drag.clone());
                false
            } else {
                true
            }
        });
        for drag in cancelled {
            forgotten
                .reseat
                .extend(drag.base.iter().map(|(part, _)| *part));
            forgotten
                .joints
                .extend(drag.held.into_iter().map(|(joint, _)| joint));
        }
        forgotten
    }

    pub(crate) fn forget_connection(&mut self, id: ConnectionId) {
        for list in self.constraints.values_mut() {
            list.retain(|c| c.connection != id);
        }
        self.constraints.retain(|_, list| !list.is_empty());
    }
}

fn live_instance(dom: &rook_dom::Dom, id: InstanceId) -> bool {
    dom.get(id).is_some() && !dom.is_destroyed(id)
}

fn vector3(v: Vec3) -> rook_types::Vector3 {
    Vector3(v)
}

fn value_vector(v: Vec3) -> Value {
    Value::Vector3(Vector3(v))
}

fn rbx_vector(v: rbx_types::Vector3) -> Vec3 {
    let v: Vector3 = v.into();
    v.0
}

fn unit_axis(v: Vec3) -> Option<Vec3> {
    let len = v.length();
    (len.is_finite() && len > 1e-6).then(|| v / len)
}

fn orient_axis(old: Mat3, axis: Vec3) -> Option<Mat3> {
    let x = unit_axis(axis)?;
    let y =
        unit_axis(old.y_axis - x * old.y_axis.dot(x)).or_else(|| unit_axis(old.z_axis.cross(x)))?;
    Some(Mat3::from_cols(x, y, x.cross(y).normalize()))
}

fn orient_secondary(old: Mat3, secondary: Vec3) -> Option<Mat3> {
    let x = old.x_axis;
    let y = unit_axis(secondary - x * secondary.dot(x))?;
    Some(Mat3::from_cols(x, y, x.cross(y).normalize()))
}

fn orientation_degrees(rotation: Mat3) -> Vector3 {
    let (rx, ry, rz) = CFrame {
        position: Vec3::ZERO,
        rotation,
    }
    .to_orientation();
    let d = |a: f32| a.to_degrees() + 0.0;
    Vector3::new(d(rx), d(ry), d(rz))
}

fn axis_cframe(dom: &rook_dom::Dom, detector: InstanceId) -> CFrame {
    let orientation = dom
        .vector3_property(detector, "Orientation")
        .unwrap_or(Vec3::ZERO);
    let r = |d: f32| d.to_radians();
    let mut frame = CFrame::from_orientation(r(orientation.x), r(orientation.y), r(orientation.z));
    let settled = |v: f32| if v.abs() < 1e-6 { 0.0 } else { v };
    frame.rotation = Mat3::from_cols(
        frame.rotation.x_axis.to_array().map(settled).into(),
        frame.rotation.y_axis.to_array().map(settled).into(),
        frame.rotation.z_axis.to_array().map(settled).into(),
    );
    frame
}

pub(crate) fn reference_frame(w: &World, detector: InstanceId) -> CFrame {
    let dom = &w.dom;
    if let Some(reference) = dom.ref_property(detector, "ReferenceInstance")
        && live_instance(dom, reference)
    {
        if dom.is_a(reference, "Attachment") {
            let local = dom
                .cframe_property(reference, "CFrame")
                .unwrap_or(CFrame::IDENTITY);
            let base = dom
                .parent(reference)
                .filter(|&p| dom.is_a(p, "BasePart"))
                .and_then(|p| dom.cframe_property(p, "CFrame"))
                .unwrap_or(CFrame::IDENTITY);
            return base * local;
        }
        if dom.is_a(reference, "PVInstance") {
            return crate::api::model_bounds::pivot_of(w, reference);
        }
    }
    if let Some(parent) = dom.parent(detector)
        && live_instance(dom, parent)
        && (dom.is_a(parent, "BasePart") || dom.is_a(parent, "Model"))
    {
        return crate::api::model_bounds::pivot_of(w, parent);
    }
    CFrame::IDENTITY
}

fn target_parts(w: &World, target: InstanceId) -> Vec<InstanceId> {
    if w.dom.is_a(target, "BasePart") {
        vec![target]
    } else {
        w.dom
            .descendants(target)
            .into_iter()
            .filter(|&d| w.dom.is_a(d, "BasePart"))
            .collect()
    }
}

fn target_is_anchored(w: &World, target: InstanceId) -> bool {
    let parts = target_parts(w, target);
    !parts.is_empty()
        && parts
            .iter()
            .all(|&p| w.dom.bool_property(p, "Anchored") == Some(true))
}

fn drag_style(dom: &rook_dom::Dom, detector: InstanceId) -> &'static str {
    match dom.enum_item_property(detector, "DragStyle") {
        Some("TranslateLine") => "TranslateLine",
        Some("TranslatePlaneOrLine") => "TranslatePlaneOrLine",
        Some("TranslateLineOrPlane") => "TranslateLineOrPlane",
        Some("TranslateViewPlane") => "TranslateViewPlane",
        Some("RotateAxis") => "RotateAxis",
        Some("RotateTrackball") => "RotateTrackball",
        Some("Scriptable") => "Scriptable",
        Some("BestForDevice") => "BestForDevice",
        _ => "TranslatePlane",
    }
}

fn response_style(dom: &rook_dom::Dom, detector: InstanceId) -> &'static str {
    match dom.enum_item_property(detector, "ResponseStyle") {
        Some("Physical") => "Physical",
        Some("Custom") => "Custom",
        _ => "Geometric",
    }
}

fn permission_policy(dom: &rook_dom::Dom, detector: InstanceId) -> &'static str {
    match dom.enum_item_property(detector, "PermissionPolicy") {
        Some("Nobody") => "Nobody",
        Some("Scriptable") => "Scriptable",
        _ => "Everybody",
    }
}

fn lua_cframe(value: &LuaValue) -> Option<CFrame> {
    match value {
        LuaValue::UserData(ud) => borrow_clone::<LCFrame>(ud).map(|c| c.0),
        _ => None,
    }
}

fn log_error(lua: &Lua, message: String) {
    with_world(lua, |w| w.push_log(MessageType::Error, message));
}

fn call_permission(lua: &Lua, function: &Function, player: InstanceId, part: InstanceId) -> bool {
    let (Ok(player), Ok(part)) = (push_instance(lua, player), push_instance(lua, part)) else {
        return false;
    };
    match function.call::<LuaValue>((player, part)) {
        Ok(LuaValue::Boolean(allowed)) => allowed,
        Ok(LuaValue::Nil) => false,
        Ok(other) => {
            log_error(
                lua,
                format!(
                    "DragDetector permission policy function returned {}, expected boolean",
                    crate::runtime::ctx::args::type_name(&other)
                ),
            );
            false
        }
        Err(e) => {
            log_error(lua, e.to_string());
            false
        }
    }
}

fn call_style(lua: &Lua, function: &Function, ray: Ray) -> Option<CFrame> {
    match function.call::<LuaValue>(LRay(ray)) {
        Ok(LuaValue::Nil) => None,
        Ok(value) => {
            if let Some(c) = lua_cframe(&value) {
                Some(c)
            } else {
                log_error(
                    lua,
                    format!(
                        "DragDetector drag style function returned {}, expected CFrame or nil",
                        crate::runtime::ctx::args::type_name(&value)
                    ),
                );
                None
            }
        }
        Err(e) => {
            log_error(lua, e.to_string());
            None
        }
    }
}

fn call_constraints(lua: &Lua, constraints: &[Constraint], mut proposed: CFrame) -> CFrame {
    for constraint in constraints {
        match constraint.function.call::<LuaValue>(LCFrame(proposed)) {
            Ok(value) => {
                if let Some(c) = lua_cframe(&value) {
                    proposed = c;
                } else if !value.is_nil() {
                    log_error(
                        lua,
                        format!(
                            "DragDetector constraint function returned {}, expected CFrame",
                            crate::runtime::ctx::args::type_name(&value)
                        ),
                    );
                }
            }
            Err(e) => log_error(lua, e.to_string()),
        }
    }
    proposed
}

#[derive(Clone, Copy)]
struct StyleConfig {
    style: &'static str,
    reference: CFrame,
    start_hit: Vec3,
    drag_frame: CFrame,
    basis: Mat3,
    axis: Vec3,
}

fn local_ray_point(reference: CFrame, point: Vec3) -> Vec3 {
    (reference.inverse() * vector3(point)).0
}

fn local_ray_direction(reference: CFrame, direction: Vec3) -> Vec3 {
    reference.rotation.transpose() * direction
}

fn ray_plane(origin: Vec3, dir: Vec3, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let denom = dir.dot(normal);
    (denom.abs() > 1e-6).then(|| {
        let t = (point - origin).dot(normal) / denom;
        origin + dir * t
    })
}

fn line_parameter(origin: Vec3, dir: Vec3, anchor: Vec3, axis: Vec3) -> f32 {
    let w0 = anchor - origin;
    let b = axis.dot(dir);
    let denom = 1.0 - b * b;
    if denom.abs() <= 1e-6 {
        0.0
    } else {
        let d = axis.dot(w0);
        let e = dir.dot(w0);
        (b * e - d) / denom
    }
}

fn propose(
    config: StyleConfig,
    style_override: Option<&str>,
    modifier: bool,
    ray: Ray,
    view_frame: CFrame,
) -> Option<CFrame> {
    let world_origin = rbx_vector(ray.origin);
    let world_dir = unit_axis(rbx_vector(ray.direction))?;
    let o = local_ray_point(config.reference, world_origin);
    let d = unit_axis(local_ray_direction(config.reference, world_dir))?;
    let anchor_local = local_ray_point(config.reference, config.start_hit);
    let axis = unit_axis(config.axis).unwrap_or(Vec3::Y);
    let style = style_override.unwrap_or(config.style);
    let keep = config.drag_frame;
    match style {
        "TranslateLine" => {
            let t = line_parameter(o, d, anchor_local, axis);
            Some(CFrame {
                position: keep.position + axis * t,
                rotation: keep.rotation,
            })
        }
        "TranslatePlaneOrLine" => {
            let style = if modifier {
                "TranslateLine"
            } else {
                "TranslatePlane"
            };
            propose(config, Some(style), false, ray, view_frame)
        }
        "TranslateLineOrPlane" => {
            let style = if modifier {
                "TranslatePlane"
            } else {
                "TranslateLine"
            };
            propose(config, Some(style), false, ray, view_frame)
        }
        "TranslateViewPlane" => {
            let normal = view_frame.look_vector().0;
            let hit = ray_plane(world_origin, world_dir, config.start_hit, normal)?;
            let delta_world = hit - config.start_hit;
            let delta_local = config.reference.rotation.transpose() * delta_world;
            Some(CFrame {
                position: keep.position + delta_local,
                rotation: keep.rotation,
            })
        }
        "RotateAxis" => {
            let pivot = keep.position;
            let start_vec = {
                let s = anchor_local - pivot;
                let p = s - axis * s.dot(axis);
                unit_axis(p).unwrap_or(config.basis.y_axis)
            };
            let cur_point = ray_plane(o, d, pivot, axis).unwrap_or(anchor_local);
            let p = cur_point - pivot;
            let cur_vec = unit_axis(p - axis * p.dot(axis))?;
            let angle = axis
                .dot(start_vec.cross(cur_vec))
                .atan2(start_vec.dot(cur_vec));
            let turn = Mat3::from_axis_angle(axis, angle);
            Some(CFrame {
                position: keep.position,
                rotation: turn * keep.rotation,
            })
        }
        "RotateTrackball" => {
            let normal = view_frame.look_vector().0;
            let pivot = keep.position;
            let pivot_world = (config.reference * vector3(pivot)).0;
            let start_vec = config.start_hit - pivot_world;
            let hit = ray_plane(world_origin, world_dir, pivot_world, normal)?;
            let cur_vec = hit - pivot_world;
            let start_unit = unit_axis(start_vec)?;
            let cur_unit = unit_axis(cur_vec)?;
            let cross = start_unit.cross(cur_unit);
            let angle = start_unit.dot(cur_unit).clamp(-1.0, 1.0).acos();
            let world_axis = unit_axis(cross).unwrap_or(normal);
            let local_axis = config.reference.rotation.transpose() * world_axis;
            let turn = Mat3::from_axis_angle(local_axis, angle);
            Some(CFrame {
                position: keep.position,
                rotation: turn * keep.rotation,
            })
        }
        "Scriptable" => None,
        _ => {
            let hit = ray_plane(o, d, anchor_local, axis)?;
            Some(CFrame {
                position: keep.position + (hit - anchor_local),
                rotation: keep.rotation,
            })
        }
    }
}

#[derive(Clone, Copy)]
struct Limits {
    min: Vec3,
    max: Vec3,
    min_angle: f32,
    max_angle: f32,
}

fn apply_limits(config: StyleConfig, limits: Limits, proposed: CFrame, style: &str) -> CFrame {
    let mut result = proposed;
    let clamp = |v: f32, lo: f32, hi: f32| if hi > lo { v.clamp(lo, hi) } else { v };
    result.position = Vec3::new(
        clamp(result.position.x, limits.min.x, limits.max.x),
        clamp(result.position.y, limits.min.y, limits.max.y),
        clamp(result.position.z, limits.min.z, limits.max.z),
    );
    if style == "RotateAxis" && limits.max_angle > limits.min_angle {
        let axis = unit_axis(config.axis).unwrap_or(Vec3::Y);
        let delta = result.rotation * config.drag_frame.rotation.transpose();
        let basis = unit_axis(delta * config.basis.y_axis)
            .or_else(|| unit_axis(delta * config.basis.z_axis))
            .unwrap_or(config.basis.y_axis);
        let angle = axis
            .dot(config.basis.y_axis.cross(basis))
            .atan2(config.basis.y_axis.dot(basis))
            .to_degrees();
        let clamped = angle.clamp(limits.min_angle, limits.max_angle);
        let turn = Mat3::from_axis_angle(axis, clamped.to_radians());
        result.rotation = turn * config.drag_frame.rotation;
    }
    result
}

fn fire_player_event(lua: &Lua, detector: InstanceId, event: &'static str, player: InstanceId) {
    if let Ok(player) = push_instance(lua, player) {
        fire(
            lua,
            &SignalKey::event(detector, event),
            &[LuaValue::UserData(player)],
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn start(
    lua: &Lua,
    player: InstanceId,
    detector: InstanceId,
    clicked_part: InstanceId,
    ray: Ray,
    view_frame: CFrame,
    hit_frame: CFrame,
    mode_switch: bool,
) -> bool {
    let prepare = with_world(lua, |w| {
        let dom = &w.dom;
        if !live_instance(dom, detector)
            || !live_instance(dom, clicked_part)
            || !live_instance(dom, player)
            || dom.class_name(detector) != "DragDetector"
        {
            return None;
        }
        let target = dom.parent(detector)?;
        if !live_instance(dom, target)
            || !(dom.is_a(target, "BasePart") || dom.is_a(target, "Model"))
        {
            return None;
        }
        if dom.bool_property(detector, "Enabled") == Some(false) {
            return None;
        }
        if w.area[SPACE].world_drags.active.contains_key(&player)
            || w.area[SPACE]
                .world_drags
                .active
                .values()
                .any(|a| a.detector == detector)
        {
            return None;
        }
        let policy = permission_policy(dom, detector);
        if policy == "Nobody" {
            return None;
        }
        let permission = if policy == "Scriptable" {
            w.area[SPACE]
                .world_drags
                .permission_fns
                .get(&detector)
                .cloned()
        } else {
            None
        };
        Some((target, policy, permission))
    });
    let Some((target, policy, permission)) = prepare else {
        return false;
    };
    if policy == "Scriptable" {
        let Some(function) = permission else {
            return false;
        };
        if !call_permission(lua, &function, player, clicked_part) {
            return false;
        }
    }
    let setup = with_world(lua, |w| {
        let dom = &w.dom;
        if !live_instance(dom, detector)
            || !live_instance(dom, target)
            || dom.bool_property(detector, "Enabled") == Some(false)
            || w.area[SPACE].world_drags.active.contains_key(&player)
            || w.area[SPACE]
                .world_drags
                .active
                .values()
                .any(|a| a.detector == detector)
        {
            return None;
        }
        let response = response_style(dom, detector);
        let mut anchored = Vec::new();
        if response == "Geometric" {
            let unanchored: Vec<InstanceId> = target_parts(w, target)
                .into_iter()
                .filter(|&part| dom.bool_property(part, "Anchored") != Some(true))
                .collect();
            for part in unanchored {
                if w.dom
                    .set_property_by_name(part, "Anchored", Value::Bool(true))
                    .is_ok()
                {
                    anchored.push(part);
                }
            }
        }
        let reference = reference_frame(w, detector);
        let start_pivot = crate::api::model_bounds::pivot_of(w, target);
        let drag_frame = reference.inverse() * start_pivot;
        let start_hit = hit_frame.position;
        let grab_local = (start_pivot.inverse() * vector3(start_hit)).0;
        let active = ActiveDrag {
            detector,
            target,
            reference,
            start_pivot,
            start_hit,
            grab_local,
            last_ray: ray,
            view_frame,
            drag_frame,
            anchored,
            physical_target: None,
        };
        w.area[SPACE].world_drags.active.insert(player, active);
        let _ = w
            .dom
            .set_property_by_name(detector, "DragFrame", Value::CFrame(drag_frame));
        Some(())
    });
    if setup.is_none() {
        return false;
    }
    let args = (|| -> Option<Vec<LuaValue>> {
        Some(vec![
            LuaValue::UserData(push_instance(lua, player).ok()?),
            LRay(ray).into_lua(lua).ok()?,
            LCFrame(view_frame).into_lua(lua).ok()?,
            LCFrame(hit_frame).into_lua(lua).ok()?,
            LuaValue::UserData(push_instance(lua, clicked_part).ok()?),
            LuaValue::Nil,
            LuaValue::Boolean(mode_switch),
        ])
    })();
    if let Some(args) = args {
        fire(lua, &SignalKey::event(detector, "DragStart"), &args);
    }
    true
}

pub(crate) fn continue_drag(
    lua: &Lua,
    player: InstanceId,
    detector: InstanceId,
    ray: Ray,
    view_frame: CFrame,
    mode_switch: bool,
) -> bool {
    let snapshot = with_world(lua, |w| {
        let Some(active) = w.area[SPACE]
            .world_drags
            .active
            .get(&player)
            .filter(|a| a.detector == detector)
            .cloned()
        else {
            return Err((false, false));
        };
        let dom = &w.dom;
        let detector_live = live_instance(dom, detector);
        let player_live = live_instance(dom, player);
        let alive = detector_live
            && live_instance(dom, active.target)
            && dom.bool_property(detector, "Enabled") != Some(false);
        if !alive {
            let mut active = active;
            w.area[SPACE].world_drags.active.remove(&player);
            for part in active.anchored.drain(..) {
                let _ = w
                    .dom
                    .set_property_by_name(part, "Anchored", Value::Bool(false));
            }
            return Err((detector_live, player_live));
        }
        let style = drag_style(dom, detector);
        let response = response_style(dom, detector);
        let basis = axis_cframe(dom, detector).rotation;
        let axis = dom
            .vector3_property(detector, "Axis")
            .filter(|v| v.length() > 1e-6)
            .unwrap_or(basis.x_axis);
        let style_fn = if style == "Scriptable" {
            w.area[SPACE].world_drags.style_fns.get(&detector).cloned()
        } else {
            None
        };
        let mut constraints = w.area[SPACE]
            .world_drags
            .constraints
            .get(&detector)
            .cloned()
            .unwrap_or_default();
        constraints.sort_by_key(|a| std::cmp::Reverse(a.priority));
        let config = StyleConfig {
            style,
            reference: active.reference,
            start_hit: active.start_hit,
            drag_frame: active.drag_frame,
            basis,
            axis,
        };
        let limits = Limits {
            min: dom
                .vector3_property(detector, "MinDragTranslation")
                .unwrap_or(Vec3::ZERO),
            max: dom
                .vector3_property(detector, "MaxDragTranslation")
                .unwrap_or(Vec3::ZERO),
            min_angle: dom.float_property(detector, "MinDragAngle").unwrap_or(0.0),
            max_angle: dom.float_property(detector, "MaxDragAngle").unwrap_or(0.0),
        };
        Ok((
            active,
            response,
            style,
            config,
            limits,
            style_fn,
            constraints,
        ))
    });
    let (mut active, response, style, config, limits, style_fn, constraints) = match snapshot {
        Ok(v) => v,
        Err((had_detector, player_live)) => {
            if had_detector && player_live {
                fire_player_event(lua, detector, "DragEnd", player);
            }
            return false;
        }
    };
    active.last_ray = ray;
    active.view_frame = view_frame;
    let proposed = match style {
        "Scriptable" => match style_fn {
            Some(function) => call_style(lua, &function, ray)
                .map(|world_pivot| active.reference.inverse() * world_pivot),
            None => None,
        },
        "BestForDevice" => propose(
            config,
            Some("TranslatePlaneOrLine"),
            mode_switch,
            ray,
            view_frame,
        ),
        "TranslatePlaneOrLine" | "TranslateLineOrPlane" => {
            propose(config, None, mode_switch, ray, view_frame)
        }
        _ => propose(config, None, mode_switch, ray, view_frame),
    };
    let proposed = proposed.map(|p| {
        let constrained = call_constraints(lua, &constraints, p);
        apply_limits(config, limits, constrained, style)
    });
    let apply = with_world(lua, |w| {
        let mut current = w.area[SPACE]
            .world_drags
            .active
            .get(&player)
            .filter(|a| a.detector == detector)?
            .clone();
        current.last_ray = ray;
        current.view_frame = view_frame;
        if let Some(frame) = proposed {
            current.drag_frame = frame;
            let _ = w
                .dom
                .set_property_by_name(detector, "DragFrame", Value::CFrame(frame));
            let world_pivot = current.reference * frame;
            match response {
                "Custom" => {}
                "Physical" => {
                    if target_is_anchored(w, current.target) {
                        let _ = super::physics::models::set_pivot(w, current.target, world_pivot);
                    } else {
                        current.physical_target = Some(world_pivot);
                    }
                }
                _ => {
                    let _ = super::physics::models::set_pivot(w, current.target, world_pivot);
                }
            }
        }
        w.area[SPACE].world_drags.active.insert(player, current);
        Some(())
    });
    if apply.is_none() {
        return false;
    }
    let args = (|| -> Option<Vec<LuaValue>> {
        Some(vec![
            LuaValue::UserData(push_instance(lua, player).ok()?),
            LRay(ray).into_lua(lua).ok()?,
            LCFrame(view_frame).into_lua(lua).ok()?,
            LuaValue::Nil,
            LuaValue::Boolean(mode_switch),
        ])
    })();
    if let Some(args) = args {
        fire(lua, &SignalKey::event(detector, "DragContinue"), &args);
    }
    true
}

pub(crate) fn end(lua: &Lua, player: InstanceId, detector: Option<InstanceId>) -> bool {
    let active = with_world(lua, |w| {
        let detector = detector.or_else(|| {
            w.area[SPACE]
                .world_drags
                .active
                .get(&player)
                .map(|a| a.detector)
        })?;
        let active = w.area[SPACE]
            .world_drags
            .active
            .get(&player)
            .filter(|a| a.detector == detector)?
            .clone();
        w.area[SPACE].world_drags.active.remove(&player);
        for part in &active.anchored {
            let _ = w
                .dom
                .set_property_by_name(*part, "Anchored", Value::Bool(false));
        }
        let detector_live = live_instance(&w.dom, active.detector);
        let player_live = live_instance(&w.dom, player);
        Some((active, detector_live, player_live))
    });
    let Some((active, detector_live, player_live)) = active else {
        return false;
    };
    if detector_live && player_live {
        fire_player_event(lua, active.detector, "DragEnd", player);
    }
    true
}

pub(crate) fn cancel_player(lua: &Lua, player: InstanceId) -> bool {
    end(lua, player, None)
}

pub(crate) fn step_physical(lua: &Lua, dt: f64) {
    let targets = with_world(lua, |w| {
        w.area[SPACE]
            .world_drags
            .active
            .iter()
            .filter(|(_, a)| a.physical_target.is_some())
            .map(|(&p, _)| p)
            .collect::<Vec<_>>()
    });
    for player in targets {
        let info = with_world(lua, |w| {
            let active = w.area[SPACE].world_drags.active.get(&player)?.clone();
            let target_pivot = active.physical_target?;
            if response_style(&w.dom, active.detector) != "Physical"
                || target_is_anchored(w, active.target)
            {
                return None;
            }
            let current = crate::api::model_bounds::pivot_of(w, active.target);
            let detector = active.detector;
            let responsiveness = w
                .dom
                .float_property(detector, "Responsiveness")
                .unwrap_or(10.0)
                .max(0.01);
            let max_force = w
                .dom
                .float_property(detector, "MaxForce")
                .unwrap_or(10_000_000.0)
                .max(0.0);
            let max_torque = w
                .dom
                .float_property(detector, "MaxTorque")
                .unwrap_or(10_000.0)
                .max(0.0);
            let center = w
                .dom
                .bool_property(detector, "ApplyAtCenterOfMass")
                .unwrap_or(false);
            let parts = target_parts(w, active.target);
            let root = if w.dom.is_a(active.target, "BasePart") {
                Some(active.target)
            } else {
                w.dom
                    .ref_property(active.target, "PrimaryPart")
                    .or_else(|| parts.first().copied())
            }?;
            Some((
                active,
                target_pivot,
                current,
                responsiveness,
                max_force,
                max_torque,
                center,
                root,
            ))
        });
        let Some((
            active,
            target_pivot,
            current,
            responsiveness,
            max_force,
            max_torque,
            center,
            root,
        )) = info
        else {
            continue;
        };
        let dt = dt.max(1.0 / 240.0) as f32;
        with_world(lua, |w| {
            let w = &mut *w;
            let Some(asm) = rook_physics::assembly::Assembly::of(&w.dom, root) else {
                return;
            };
            if asm.anchored {
                return;
            }
            let mass = asm.mass(&w.dom, &w.physics).max(0.001);
            let linear = w
                .dom
                .vector3_property(root, "AssemblyLinearVelocity")
                .unwrap_or(Vec3::ZERO);
            let desired = (target_pivot.position - current.position) * responsiveness;
            let mut impulse = (desired - linear) * mass;
            let cap = max_force * dt;
            if impulse.length() > cap && impulse.length() > 1e-6 {
                impulse *= cap / impulse.length();
            }
            let angular = w
                .dom
                .vector3_property(root, "AssemblyAngularVelocity")
                .unwrap_or(Vec3::ZERO);
            let delta = target_pivot.rotation * current.rotation.transpose();
            let quat = glam::Quat::from_mat3(&delta);
            let (axis, angle) = quat.to_axis_angle();
            let error = if angle.is_finite() && angle > 1e-6 {
                axis * angle
            } else {
                Vec3::ZERO
            };
            let desired_angular = error * responsiveness;
            let mut torque = (desired_angular - angular) * mass;
            let cap = max_torque * dt;
            if torque.length() > cap && torque.length() > 1e-6 {
                torque *= cap / torque.length();
            }
            if impulse.length_squared() > 0.0 {
                if center {
                    w.physics.apply_impulse(
                        &mut w.dom,
                        root,
                        rook_physics::assembly::Impulse::Linear(impulse),
                    );
                } else {
                    let point = (current * vector3(active.grab_local)).0;
                    w.physics.apply_impulse(
                        &mut w.dom,
                        root,
                        rook_physics::assembly::Impulse::AtPosition(impulse, point),
                    );
                }
            }
            if torque.length_squared() > 0.0 {
                w.physics.apply_impulse(
                    &mut w.dom,
                    root,
                    rook_physics::assembly::Impulse::Angular(torque),
                );
            }
        });
    }
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("DragDetector", "AddConstraintFunction") => add_constraint_function,
        ("DragDetector", "GetReferenceFrame") => get_reference_frame,
        ("DragDetector", "RestartDrag") => restart_drag,
        ("DragDetector", "SetDragStyleFunction") => set_drag_style_function,
        ("DragDetector", "SetPermissionPolicyFunction") => set_permission_policy_function,
        ("Dragger", "AxisRotate") => dragger_axis_rotate,
        ("Dragger", "MouseDown") => dragger_mouse_down,
        ("Dragger", "MouseMove") => dragger_mouse_move,
        ("Dragger", "MouseUp") => dragger_mouse_up,
        _ => return None,
    })
}

fn add_constraint_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let priority = rook_types::int32(a.number(0)?);
    let function = a.function(1)?;
    let connection = with_world(lua, |w| {
        let key = SignalKey::event(this, "DragDetectorConstraint");
        let connection = w
            .signals
            .connect(key, Handler::Call(function.clone()), false);
        let list = w.area[SPACE]
            .world_drags
            .constraints
            .entry(this)
            .or_default();
        list.push(Constraint {
            connection,
            priority,
            function,
        });
        connection
    });
    Outcome::ret(lua, LConnection(connection))
}

fn get_reference_frame(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let frame = with_world(lua, |w| reference_frame(w, this));
    Outcome::ret(lua, LCFrame(frame))
}

fn set_drag_style_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let function = a.nullable_function(0)?;
    with_world(lua, |w| match function {
        Some(function) => {
            w.area[SPACE].world_drags.style_fns.insert(this, function);
        }
        None => {
            w.area[SPACE].world_drags.style_fns.remove(&this);
        }
    });
    Outcome::ret(lua, ())
}

fn set_permission_policy_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let function = a.nullable_function(0)?;
    with_world(lua, |w| match function {
        Some(function) => {
            w.area[SPACE]
                .world_drags
                .permission_fns
                .insert(this, function);
        }
        None => {
            w.area[SPACE].world_drags.permission_fns.remove(&this);
        }
    });
    Outcome::ret(lua, ())
}

fn restart_drag(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let start = with_world(lua, |w| w.dom.journal().end());
    with_world(lua, |w| {
        let Some(player) = w.area[SPACE]
            .world_drags
            .active
            .iter()
            .find(|(_, a)| a.detector == this)
            .map(|(&p, _)| p)
        else {
            return;
        };
        let Some(mut active) = w.area[SPACE].world_drags.active.remove(&player) else {
            return;
        };
        if !live_instance(&w.dom, this) || !live_instance(&w.dom, active.target) {
            return;
        }
        let reference = reference_frame(w, this);
        let start_pivot = crate::api::model_bounds::pivot_of(w, active.target);
        let basis = axis_cframe(&w.dom, this).rotation;
        let axis = w
            .dom
            .vector3_property(this, "Axis")
            .filter(|v| v.length() > 1e-6)
            .unwrap_or(basis.x_axis);
        let style = drag_style(&w.dom, this);
        let origin = rbx_vector(active.last_ray.origin);
        let dir = unit_axis(rbx_vector(active.last_ray.direction)).unwrap_or(Vec3::NEG_Z);
        let pivot_world = start_pivot.position;
        let start_hit = if style == "TranslateLine" {
            pivot_world
        } else if style == "TranslateViewPlane" {
            let normal = active.view_frame.look_vector().0;
            ray_plane(origin, dir, pivot_world, normal).unwrap_or(pivot_world)
        } else {
            ray_plane(origin, dir, pivot_world, axis).unwrap_or(pivot_world)
        };
        let drag_frame = reference.inverse() * start_pivot;
        active.reference = reference;
        active.start_pivot = start_pivot;
        active.start_hit = start_hit;
        active.grab_local = (start_pivot.inverse() * vector3(start_hit)).0;
        active.drag_frame = drag_frame;
        active.physical_target = None;
        let _ = w
            .dom
            .set_property_by_name(this, "DragFrame", Value::CFrame(drag_frame));
        w.area[SPACE].world_drags.active.insert(player, active);
    });
    crate::runtime::threads::dispatch(lua, start);
    Outcome::ret(lua, ())
}

pub(crate) fn handle_property_set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), rook_dom::DomError>> {
    if !w.dom.is_a(id, "DragDetector") {
        return None;
    }
    let Value::Vector3(input) = value else {
        return None;
    };
    let vector = input.0;
    let rotation = axis_cframe(&w.dom, id).rotation;
    match name {
        "Axis" => {
            let Some(rotation) = orient_axis(rotation, vector) else {
                return Some(Ok(()));
            };
            let orientation = orientation_degrees(rotation);
            Some(
                w.dom
                    .set_property_by_name(id, "Axis", value_vector(rotation.x_axis))
                    .and_then(|()| {
                        w.dom
                            .set_property_by_name(id, "Orientation", Value::Vector3(orientation))
                    })
                    .and_then(|()| {
                        w.dom.set_property_by_name(
                            id,
                            "SecondaryAxis",
                            value_vector(rotation.y_axis),
                        )
                    }),
            )
        }
        "Orientation" => {
            let r = |d: f32| d.to_radians();
            let rotation = CFrame::from_orientation(r(vector.x), r(vector.y), r(vector.z)).rotation;
            Some(
                w.dom
                    .set_property_by_name(id, "Orientation", value.clone())
                    .and_then(|()| {
                        w.dom
                            .set_property_by_name(id, "Axis", value_vector(rotation.x_axis))
                    })
                    .and_then(|()| {
                        w.dom.set_property_by_name(
                            id,
                            "SecondaryAxis",
                            value_vector(rotation.y_axis),
                        )
                    }),
            )
        }
        "SecondaryAxis" => {
            let Some(rotation) = orient_secondary(rotation, vector) else {
                return Some(Ok(()));
            };
            let orientation = orientation_degrees(rotation);
            Some(
                w.dom
                    .set_property_by_name(id, "SecondaryAxis", value_vector(rotation.y_axis))
                    .and_then(|()| {
                        w.dom
                            .set_property_by_name(id, "Axis", value_vector(rotation.x_axis))
                    })
                    .and_then(|()| {
                        w.dom
                            .set_property_by_name(id, "Orientation", Value::Vector3(orientation))
                    }),
            )
        }
        "WorldAxis" | "WorldSecondaryAxis" => {
            let reference = reference_frame(w, id);
            let local = reference.rotation.transpose() * vector;
            let local_name = if name == "WorldAxis" {
                "Axis"
            } else {
                "SecondaryAxis"
            };
            handle_property_set(w, id, local_name, &value_vector(local))
        }
        _ => None,
    }
}

pub(crate) fn derived_property(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    if !w.dom.is_a(id, "DragDetector") {
        return None;
    }
    match name {
        "WorldAxis" | "WorldSecondaryAxis" => {
            let reference = reference_frame(w, id);
            let (source, default) = if name == "WorldAxis" {
                ("Axis", Vec3::Y)
            } else {
                ("SecondaryAxis", Vec3::X)
            };
            let local = w.dom.vector3_property(id, source).unwrap_or(default);
            Some(value_vector(reference.rotation * local))
        }
        _ => None,
    }
}

/// A part's world axis-aligned bounds: its CFrame's box reach around its
/// center.
fn part_bounds(dom: &rook_dom::Dom, part: InstanceId) -> Option<(Vec3, Vec3)> {
    let c = dom.cframe_property(part, "CFrame")?;
    let size = dom.vector3_property(part, "Size")?;
    let reach = c.box_reach(size);
    Some((c.position - reach, c.position + reach))
}

fn boxes_overlap(a: (CFrame, Vec3), b: (CFrame, Vec3)) -> bool {
    const TOUCH: f32 = 1e-3;
    let sides = |c: CFrame| [c.rotation.x_axis, c.rotation.y_axis, c.rotation.z_axis];
    let (first, second) = (sides(a.0), sides(b.0));
    let edges = first
        .iter()
        .flat_map(|&u| second.iter().map(move |&v| u.cross(v)));
    let apart = b.0.position - a.0.position;
    first
        .iter()
        .chain(&second)
        .copied()
        .chain(edges)
        .filter_map(Vec3::try_normalize)
        .all(|axis| {
            let reach =
                |(c, size): (CFrame, Vec3)| (c.rotation.transpose() * axis).abs().dot(size * 0.5);
            apart.dot(axis).abs() < reach(a) + reach(b) - TOUCH
        })
}

/// The move grid and whether positions snap to it, from the Studio
/// service when the place has one.
fn dragger_grid(w: &World) -> (f32, bool) {
    let service = w.dom.find_service("DraggerService");
    let increment = service
        .and_then(|s| w.dom.float_property(s, "LinearSnapIncrement"))
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0);
    let enabled = service
        .and_then(|s| w.dom.bool_property(s, "LinearSnapEnabled"))
        .unwrap_or(true);
    (increment, enabled)
}

fn dragger_collisions(w: &World) -> bool {
    w.dom
        .find_service("DraggerService")
        .and_then(|s| w.dom.bool_property(s, "CollisionsEnabled"))
        .unwrap_or(true)
}

/// Whether any candidate part bounds overlap a part that is not dragged.
fn dragger_collides(
    w: &mut World,
    frames: &[(InstanceId, CFrame)],
    dragged: &FxHashSet<InstanceId>,
    solid_only: bool,
) -> bool {
    if rise_over_parts(w, frames, dragged, solid_only).is_some() {
        return true;
    }
    frames.iter().any(|&(part, c)| {
        w.dom
            .vector3_property(part, "Size")
            .is_some_and(|size| w.physics.solid_terrain_meets_box(&mut w.dom, c, size))
    })
}

fn rise_over_parts(
    w: &World,
    frames: &[(InstanceId, CFrame)],
    dragged: &FxHashSet<InstanceId>,
    solid_only: bool,
) -> Option<f32> {
    let workspace = w.dom.find_service("Workspace")?;
    let moved: Vec<(CFrame, Vec3)> = frames
        .iter()
        .filter_map(|&(part, c)| Some((c, w.dom.vector3_property(part, "Size")?)))
        .collect();
    if moved.is_empty() {
        return None;
    }
    let mut rise: Option<f32> = None;
    for part in w.dom.descendants(workspace) {
        if dragged.contains(&part)
            || !live_instance(&w.dom, part)
            || !w.dom.is_a(part, "BasePart")
            || w.dom.is_a(part, "Terrain")
            || !rook_physics::in_workspace_world(&w.dom, workspace, part)
            || solid_only && w.dom.bool_property(part, "CanCollide") == Some(false)
        {
            continue;
        }
        let (Some(c), Some(size)) = (
            w.dom.cframe_property(part, "CFrame"),
            w.dom.vector3_property(part, "Size"),
        ) else {
            continue;
        };
        let top = c.position.y + c.box_reach(size).y;
        for &(at, moved_size) in &moved {
            if boxes_overlap((at, moved_size), (c, size)) {
                let by = top - (at.position.y - at.box_reach(moved_size).y);
                rise = Some(rise.map_or(by, |rise| rise.max(by)));
            }
        }
    }
    rise
}

fn raised_clear(
    w: &mut World,
    mut frames: Vec<(InstanceId, CFrame)>,
    dragged: &FxHashSet<InstanceId>,
    grid: f32,
) -> Option<Vec<(InstanceId, CFrame)>> {
    for _ in 0..DRAG_LIFTS {
        if !dragger_collides(w, &frames, dragged, false) {
            return Some(frames);
        }
        let rise = rise_over_parts(w, &frames, dragged, false).unwrap_or(grid);
        frames = shifted(&frames, Vec3::Y * rise);
    }
    None
}

const FACE_TIE: f32 = 8.0 * f32::EPSILON;
const DRAG_REACH: f32 = 15_000.0;
const DRAG_LIFTS: u32 = 64;

fn surface_frame(part: Mat3, normal: Vec3) -> Mat3 {
    let local = (part.transpose() * normal).abs();
    let top_or_bottom = local.y >= local.x && local.y >= local.z;
    let guide = if top_or_bottom {
        part.z_axis
    } else {
        part.y_axis
    };
    let back = (guide - normal * guide.dot(normal)).normalize_or_zero();
    Mat3::from_cols(back.cross(normal), back, normal)
}

fn aligned(rotation: Mat3, normal: Vec3) -> Mat3 {
    let axes = [rotation.x_axis, rotation.y_axis, rotation.z_axis];
    let faces = [-axes[0], -axes[1], -axes[2], axes[0], axes[1], axes[2]];
    let best = faces
        .iter()
        .fold(f32::MIN, |best, face| best.max(face.dot(normal)));
    let nearest = faces
        .into_iter()
        .find(|face| face.dot(normal) >= best - FACE_TIE)
        .unwrap_or(normal);
    Mat3::from_quat(Quat::from_rotation_arc(nearest, normal)) * rotation
}

fn snapped(
    w: &World,
    part: (InstanceId, Mat3),
    position: Vec3,
    anchor: Vec3,
    surface: Mat3,
    grid: f32,
    halves_down: bool,
) -> Vec3 {
    let half = w
        .dom
        .vector3_property(part.0, "Size")
        .map_or(Vec3::ZERO, |size| size * 0.5);
    [surface.x_axis, surface.y_axis]
        .into_iter()
        .fold(position, |moved, axis| {
            let reach = (part.1.transpose() * axis).abs().dot(half);
            let at = (position - anchor).dot(axis) - reach;
            let steps = at / grid;
            let line = if halves_down {
                let low = steps.floor();
                if steps - low > 0.5 { low + 1.0 } else { low }
            } else {
                steps.round()
            };
            moved + axis * (line * grid - at)
        })
}

fn above(at: Vec3, (point, normal): (Vec3, Vec3)) -> bool {
    normal.y.abs() <= 1e-3 || (at - point).dot(normal) * normal.y >= 0.0
}

fn rested_on(
    w: &World,
    support: InstanceId,
    frames: &[(InstanceId, CFrame)],
) -> Option<Vec<(InstanceId, CFrame)>> {
    let workspace = w.dom.find_service("Workspace")?;
    let &[(part, c)] = frames else {
        return None;
    };
    if !live_instance(&w.dom, support)
        || !rook_physics::in_workspace_world(&w.dom, workspace, support)
    {
        return None;
    }
    let (min, max) = part_bounds(&w.dom, support)?;
    let half = w.dom.vector3_property(part, "Size")? * 0.5;
    let reach = c.rotation.x_axis.abs() * half.x
        + c.rotation.y_axis.abs() * half.y
        + c.rotation.z_axis.abs() * half.z;
    let (low, high) = (c.position - reach, c.position + reach);
    let under = low.x < max.x && high.x > min.x && low.z < max.z && high.z > min.z;
    under.then(|| shifted(frames, Vec3::Y * (max.y - low.y)))
}

fn dragger_hit(
    w: &mut World,
    ray: Ray,
    dragged: &FxHashSet<InstanceId>,
) -> Option<(InstanceId, Vec3, Vec3)> {
    let direction = unit_axis(rbx_vector(ray.direction))?;
    let mut instances = dragged.clone();
    if dragged.len() > 1 {
        instances.extend(w.physics.unseen_parts(&w.dom));
    }
    let filter = rook_physics::Filter {
        instances,
        ..Default::default()
    };
    w.physics
        .raycast(
            &mut w.dom,
            rbx_vector(ray.origin),
            direction * DRAG_REACH,
            &filter,
        )
        .map(|hit| (hit.part, hit.position, hit.normal))
}

fn round_half_toward(value: f32, direction: f32) -> f32 {
    let below = value.floor();
    if (value - below - 0.5).abs() < 1e-3 {
        below + if direction < -1e-3 { 0.0 } else { 1.0 }
    } else {
        value.round()
    }
}

fn group_snapped_across(
    w: &World,
    (part, c): (InstanceId, CFrame),
    target: Vec3,
    hit: Vec3,
    grid: f32,
) -> Vec3 {
    let Some(size) = w.dom.vector3_property(part, "Size") else {
        return target;
    };
    let now = w.dom.cframe_property(part, "CFrame").unwrap_or(c).position;
    let axis = |target_axis: Vec3| {
        let reach = (c.rotation.transpose() * target_axis).abs().dot(size * 0.5);
        let point = hit.dot(target_axis) / grid;
        let point = (point + 1e-4_f32.copysign(point)).round() * grid;
        let face = round_half_toward((point + reach) / grid, point - now.dot(target_axis));
        face * grid - reach
    };
    Vec3::new(axis(Vec3::X), target.y, axis(Vec3::Z))
}

fn toward_origin(at: f32, grid: f32) -> f32 {
    let steps = at / grid;
    if steps.abs() <= 0.5 + 1e-4 {
        return at;
    }
    at - (steps + 1e-4_f32.copysign(steps)).round() * grid
}

fn height_over_parts_below(
    w: &mut World,
    (part, c): (InstanceId, CFrame),
    target: Vec3,
    rotation: Mat3,
    dragged: &FxHashSet<InstanceId>,
    column: &mut Option<FxHashSet<InstanceId>>,
) -> f32 {
    let Some(size) = w.dom.vector3_property(part, "Size") else {
        return target.y;
    };
    let half = Mat3::from_cols(
        rotation.x_axis.abs(),
        rotation.y_axis.abs(),
        rotation.z_axis.abs(),
    ) * (size * 0.5);
    let start_top = c.position.y + half.y;
    let min = Vec3::new(target.x - half.x, f32::MIN, target.z - half.z);
    let max = Vec3::new(target.x + half.x, start_top, target.z + half.z);
    w.physics.sync(&mut w.dom);
    let mut found = FxHashSet::default();
    let height = w
        .physics
        .parts_by_box(&w.dom, min, max)
        .into_iter()
        .filter(|other| !dragged.contains(other))
        .filter(|other| column.as_ref().is_none_or(|kept| kept.contains(other)))
        .filter_map(|other| Some((other, part_bounds(&w.dom, other)?)))
        .filter(|&(_, (min, max))| {
            min.y < start_top - 1e-3
                && min.x < target.x + half.x - 1e-3
                && max.x > target.x - half.x + 1e-3
                && min.z < target.z + half.z - 1e-3
                && max.z > target.z - half.z + 1e-3
        })
        .fold(target.y, |height, (other, (_, max))| {
            found.insert(other);
            height.max(max.y + half.y)
        });
    *column = Some(found);
    height
}

fn rest_height(w: &World, parts: &[(InstanceId, CFrame)], grab: Vec3, normal: Vec3) -> f32 {
    parts
        .iter()
        .filter_map(|(part, c)| {
            let half = w.dom.vector3_property(*part, "Size")? * 0.5;
            let along = (c.rotation.transpose() * normal).abs();
            Some(along.dot(half) - (c.position - grab).dot(normal))
        })
        .fold(f32::NEG_INFINITY, f32::max)
}

fn shifted(parts: &[(InstanceId, CFrame)], by: Vec3) -> Vec<(InstanceId, CFrame)> {
    parts
        .iter()
        .map(|&(part, c)| {
            let position = c.position + by;
            (part, CFrame { position, ..c })
        })
        .collect()
}

fn place(w: &mut World, frames: &[(InstanceId, CFrame)]) {
    let start = w.dom.journal().end();
    for &(part, c) in frames {
        let _ = w.dom.set_property_by_name(part, "CFrame", Value::CFrame(c));
    }
    w.dom.journal_mut().mark_motion(start);
}

fn ray_point_distance(origin: Vec3, direction: Vec3, point: Vec3) -> f32 {
    let Some(dir) = unit_axis(direction) else {
        return (point - origin).length();
    };
    let t = (point - origin).dot(dir).max(0.0);
    (origin + dir * t - point).length()
}

/// Disable the joints that tie dragged parts to the rest of the geometry,
/// returning each joint with the value to put back.
fn unjoin(w: &mut World, parts: &FxHashSet<InstanceId>) -> Vec<(InstanceId, bool)> {
    let mut held: Vec<(InstanceId, bool)> = Vec::new();
    for &part in parts {
        if !live_instance(&w.dom, part) {
            continue;
        }
        for joint in rook_physics::joints::breakable_joints(&w.dom, part) {
            if parts.contains(&joint.part0) == parts.contains(&joint.part1)
                || held.iter().any(|(id, _)| *id == joint.id)
            {
                continue;
            }
            let enabled = w.dom.bool_property(joint.id, "Enabled").unwrap_or(true);
            if w.dom
                .set_property_by_name(joint.id, "Enabled", Value::Bool(false))
                .is_ok()
            {
                held.push((joint.id, enabled));
            }
        }
    }
    held
}

/// Put the joints back where the parts now are.
fn release_dragger(w: &mut World, drag: &DraggerDrag) {
    for (joint, enabled) in &drag.held {
        if live_instance(&w.dom, *joint) {
            let _ = w
                .dom
                .set_property_by_name(*joint, "Enabled", Value::Bool(*enabled));
        }
    }
    for (part, _) in &drag.base {
        if live_instance(&w.dom, *part) {
            let _ = rook_physics::joints::reseat(&mut w.dom, *part);
        }
    }
}

fn dragger_mouse_down(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let mouse_part = a.instance(0)?;
    let point = a.vector3(1)?.0;
    let parts = a.instances(2)?;
    with_world(lua, |w| -> Result<(), ScriptError> {
        if w.area[SPACE].world_drags.draggers.contains_key(&this) {
            return Err(ScriptError(
                "Call to LuaDragger::mouseDown when already dragging".into(),
            ));
        }
        if !parts.contains(&mouse_part) {
            return Err(ScriptError(
                "Mouse part needs to be in the list of drag parts when you call Dragger::MouseDown"
                    .into(),
            ));
        }
        let workspace = w.dom.find_service("Workspace");
        let mut unique = Vec::new();
        for part in parts {
            let draggable = live_instance(&w.dom, part)
                && w.dom.is_a(part, "BasePart")
                && workspace.is_some_and(|workspace| w.dom.is_ancestor_of(workspace, part));
            if !draggable {
                return Err(ScriptError(
                    "Only Part objects in the Workspace should be passed to a Dragger:MouseDown function"
                        .into(),
                ));
            }
            if !unique.contains(&part) {
                unique.push(part);
            }
        }
        let c = w
            .dom
            .cframe_property(mouse_part, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        let grab = c.position + c.rotation * point;
        w.area[SPACE].world_drags.draggers.insert(
            this,
            DraggerDrag {
                mouse_part,
                parts: unique,
                grab_local: point,
                down_point: grab,
                base: Vec::new(),
                active: false,
                column: None,
                last_hit: None,
                dropped_at_origin: false,
                refused: false,
                placed: false,
                surface: surface_frame(Mat3::IDENTITY, Vec3::Y),
                resting_on: None,
                held: Vec::new(),
            },
        );
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn dragger_mouse_move(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let ray = a.userdata::<LRay>(0, "Ray")?.0;
    with_world(lua, |w| -> Result<(), ScriptError> {
        let Some(mut drag) = w.area[SPACE].world_drags.draggers.get(&this).cloned() else {
            let when = if w.area[SPACE].world_drags.released.contains(&this) {
                "after mouseUp"
            } else {
                "without mouseDown"
            };
            return Err(ScriptError(format!("Call to LuaDragger::mouseMove {when}")));
        };
        drag.parts.retain(|&part| live_instance(&w.dom, part));
        drag.base.retain(|(part, _)| live_instance(&w.dom, *part));
        if !live_instance(&w.dom, drag.mouse_part) || drag.parts.is_empty() {
            release_dragger(w, &drag);
            w.area[SPACE].world_drags.draggers.remove(&this);
            return Err(ScriptError(
                "Dragger:MouseMove() failed: the dragged parts no longer exist".into(),
            ));
        }
        let dragged: FxHashSet<InstanceId> = drag.parts.iter().copied().collect();
        let origin = rbx_vector(ray.origin);
        let direction = rbx_vector(ray.direction);
        let (grid, snap_to_grid) = dragger_grid(w);
        if !drag.active && ray_point_distance(origin, direction, drag.down_point) <= grid * 0.5 {
            w.area[SPACE].world_drags.draggers.insert(this, drag);
            return Ok(());
        }
        let hit = dragger_hit(w, ray, &dragged);
        let group = drag.parts.len() > 1;
        let kept = direction.y >= 0.0 && hit.is_none_or(|(_, _, n)| group && n.y > -1e-3);
        let fell = hit.is_none()
            && direction.y < 0.0
            && origin.y >= 0.0
            && (group || drag.last_hit.is_none_or(|last| above(origin, last)));
        if let Some((_, point, normal)) = hit {
            drag.last_hit = Some((point, normal));
            drag.dropped_at_origin = false;
        } else if fell {
            drag.last_hit = None;
            drag.dropped_at_origin = !group;
        }
        let underside = drag.active && !group;
        let landing = hit
            .filter(|&(_, _, normal)| !kept && (normal.y > -1e-3 || underside))
            .map(|(part, point, normal)| (Some(part), point, normal))
            .or_else(|| fell.then_some((None, Vec3::ZERO, Vec3::Y)));
        let Some((surface_part, hit, normal)) = landing else {
            if !kept && hit.is_some() {
                place(w, &drag.base);
            }
            w.area[SPACE].world_drags.draggers.insert(this, drag);
            return Ok(());
        };
        if !drag.active {
            drag.base = drag
                .parts
                .iter()
                .filter_map(|&part| w.dom.cframe_property(part, "CFrame").map(|c| (part, c)))
                .collect();
            drag.active = true;
            drag.held = unjoin(w, &dragged);
        }
        let Some((_, base_mouse)) = drag
            .base
            .iter()
            .find(|(part, _)| *part == drag.mouse_part)
            .copied()
        else {
            w.area[SPACE].world_drags.draggers.insert(this, drag);
            return Ok(());
        };
        let single = drag.base.len() == 1;
        let standing = (fell && single && snap_to_grid && drag.placed)
            .then(|| w.dom.cframe_property(drag.mouse_part, "CFrame"))
            .flatten();
        let turned =
            |c: CFrame| standing.map_or_else(|| aligned(c.rotation, normal), |pose| pose.rotation);
        let posed: Vec<(InstanceId, CFrame)> = drag
            .base
            .iter()
            .map(|&(part, c)| {
                let rotation = if single { turned(c) } else { c.rotation };
                (part, CFrame { rotation, ..c })
            })
            .collect();
        let rotation = if single {
            turned(base_mouse)
        } else {
            base_mouse.rotation
        };
        let anchor = surface_part
            .filter(|&part| w.dom.is_a(part, "BasePart") && !w.dom.is_a(part, "Terrain"))
            .and_then(|part| w.dom.cframe_property(part, "CFrame"));
        let (anchor, surface) = anchor.map_or_else(
            || (Vec3::ZERO, surface_frame(Mat3::IDENTITY, normal)),
            |c| (c.position, surface_frame(c.rotation, normal)),
        );
        let support = drag.resting_on;
        drag.surface = surface;
        drag.resting_on = surface_part;
        let held_at = if fell {
            Vec3::ZERO
        } else {
            rotation * drag.grab_local
        };
        let height = rest_height(w, &posed, base_mouse.position + held_at, normal);
        let grabbed = unit_axis(direction)
            .and_then(|along| ray_plane(origin, along, hit + normal * height, normal))
            .unwrap_or(hit);
        let mut target = if fell {
            Vec3::Y * height
        } else {
            grabbed - held_at
        };
        if let Some(pose) = standing {
            target.x = toward_origin(pose.position.x, grid);
            target.z = toward_origin(pose.position.z, grid);
        } else if snap_to_grid {
            let faces = if fell {
                Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Z, Vec3::Y)
            } else {
                surface
            };
            let part = (drag.mouse_part, rotation);
            target = snapped(w, part, target, anchor, faces, grid, single && !fell);
            let tilted = normal.abs().max_element() <= 0.999;
            if !single && !fell && (!tilted || normal.y > 1e-3) {
                let part = (drag.mouse_part, base_mouse);
                target = group_snapped_across(w, part, target, hit, grid);
                if tilted {
                    let along = target - hit;
                    let across = normal.x * along.x + normal.z * along.z;
                    let height = rest_height(w, &posed, base_mouse.position, normal);
                    target.y = hit.y + (height - across) / normal.y;
                }
            }
        }
        if fell && single {
            let part = (drag.mouse_part, base_mouse);
            target.y =
                height_over_parts_below(w, part, target, rotation, &dragged, &mut drag.column);
        }
        let collides = dragger_collisions(w);
        let level_group = !single
            && snap_to_grid
            && collides
            && normal.y > 0.999
            && surface_part.is_some_and(|id| !w.dom.is_a(id, "Terrain"));
        if level_group && let Some(size) = w.dom.vector3_property(drag.mouse_part, "Size") {
            target.y = hit.y + base_mouse.box_reach(size).y;
        }
        let delta = target - base_mouse.position;
        let lift = if single { normal * 0.1 } else { Vec3::Y * grid };
        let aimed = shifted(&posed, delta);
        let clear = if !collides || !dragger_collides(w, &aimed, &dragged, false) {
            Some(aimed)
        } else if single
            && !fell
            && normal.y > 0.999
            && support.is_none_or(|part| !w.dom.is_a(part, "Terrain"))
        {
            drag.resting_on = support;
            let rested = support
                .filter(|_| !drag.refused)
                .and_then(|part| rested_on(w, part, &aimed))
                .filter(|frames| !dragger_collides(w, frames, &dragged, false));
            drag.refused = rested.is_none();
            rested
        } else if level_group || (fell && !single) {
            raised_clear(w, aimed, &dragged, grid)
        } else {
            (1..=DRAG_LIFTS)
                .map(|step| shifted(&posed, delta + lift * step as f32))
                .find(|frames| !dragger_collides(w, frames, &dragged, false))
        };
        if let Some(frames) = clear {
            place(w, &frames);
            drag.refused = false;
            drag.placed |= !fell;
        }
        w.area[SPACE].world_drags.draggers.insert(this, drag);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn dragger_axis_rotate(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let axis = if a.get(0).is_nil() {
        "X"
    } else {
        crate::types::enums::item_name(lua, a.get(0), "Axis")
            .ok_or_else(|| a.cast_error(0, "Axis"))?
    };
    with_world(lua, |w| -> Result<(), ScriptError> {
        let Some(mut drag) = w.area[SPACE].world_drags.draggers.get(&this).cloned() else {
            return Ok(());
        };
        if !drag.active || drag.dropped_at_origin {
            return Ok(());
        }
        drag.base.retain(|(part, _)| live_instance(&w.dom, *part));
        if !live_instance(&w.dom, drag.mouse_part) || drag.base.is_empty() {
            release_dragger(w, &drag);
            w.area[SPACE].world_drags.draggers.remove(&this);
            return Err(ScriptError(
                "Dragger:AxisRotate() failed: the dragged parts no longer exist".into(),
            ));
        }
        let dragged: FxHashSet<InstanceId> = drag.parts.iter().copied().collect();
        let current: Vec<(InstanceId, CFrame)> = drag
            .base
            .iter()
            .filter_map(|&(part, _)| Some((part, w.dom.cframe_property(part, "CFrame")?)))
            .collect();
        let (axis, pivot) = if let [(_, c)] = current[..] {
            let axis = match axis {
                "Y" => drag.surface.y_axis,
                "Z" => drag.surface.z_axis,
                _ => drag.surface.x_axis,
            };
            (axis, c.position)
        } else {
            let axis = match axis {
                "Y" => Vec3::Y,
                "Z" => Vec3::NEG_Z,
                _ => Vec3::X,
            };
            let (min, max) = current
                .iter()
                .filter_map(|&(part, _)| part_bounds(&w.dom, part))
                .reduce(|(min, max), (lo, hi)| (min.min(lo), max.max(hi)))
                .unwrap_or_default();
            (axis, (min + max) * 0.5)
        };
        let turn = Mat3::from_axis_angle(axis, std::f32::consts::FRAC_PI_2);
        let frames: Vec<(InstanceId, CFrame)> = current
            .iter()
            .map(|&(part, c)| {
                let position = pivot + turn * (c.position - pivot);
                let rotation = turn * c.rotation;
                (part, CFrame { position, rotation })
            })
            .collect();
        let ignored: FxHashSet<InstanceId> =
            dragged.iter().copied().chain(drag.resting_on).collect();
        if !(dragger_collisions(w) && dragger_collides(w, &frames, &ignored, true)) {
            place(w, &frames);
            drag.base = frames;
        }
        w.area[SPACE].world_drags.draggers.insert(this, drag);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn dragger_mouse_up(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| -> Result<(), ScriptError> {
        let Some(drag) = w.area[SPACE].world_drags.draggers.remove(&this) else {
            return Err(ScriptError(
                "Call to LuaDragger::mouseUp without mouseDown".into(),
            ));
        };
        release_dragger(w, &drag);
        w.area[SPACE].world_drags.released.insert(this);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}
