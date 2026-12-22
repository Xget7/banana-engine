//! UIDragDetector reference getters, scriptable drag style and constraint
//! callbacks, and the basic client drag path (creator-docs UIDragDetector,
//! snapshot 2026-12-18). A drag starts on a left press over an enabled
//! detector's parent, proposes motion by DragStyle, runs constraints by
//! ascending priority, applies limits and ResponseStyle, and fires
//! DragStart/DragContinue/DragEnd. BoundingUI and the third/fourth return
//! overrides (relativity/space) are not applied yet.

use mlua::{Function, IntoLua, Lua, MultiValue, Value as LuaValue};
use rook_dom::InstanceId;
use rook_gui::GUI_INSET;
use rook_types::{UDim, UDim2, Value, Vector2};
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::api::signal::LConnection;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::signal::{ConnectionId, SignalKey};
use crate::runtime::threads::fire;
use crate::runtime::world::Handler;
use crate::types::{LUDim2, LVector2};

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
    start_input: (f32, f32),
    start_position: UDim2,
    start_rotation: f32,
}

#[derive(Debug, Default)]
pub(crate) struct DragDetectors {
    style_fns: FxHashMap<InstanceId, Function>,
    constraints: FxHashMap<InstanceId, Vec<Constraint>>,
    drag: Option<ActiveDrag>,
}

impl DragDetectors {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.style_fns.remove(&id);
        self.constraints.remove(&id);
        if self
            .drag
            .as_ref()
            .is_some_and(|d| d.detector == id || d.target == id)
        {
            self.drag = None;
        }
    }

    pub(crate) fn forget_connection(&mut self, id: ConnectionId) {
        for list in self.constraints.values_mut() {
            list.retain(|c| c.connection != id);
        }
        self.constraints.retain(|_, list| !list.is_empty());
    }
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("UIDragDetector", "AddConstraintFunction") => add_constraint_function,
        ("UIDragDetector", "GetReferencePosition") => get_reference_position,
        ("UIDragDetector", "GetReferenceRotation") => get_reference_rotation,
        ("UIDragDetector", "SetDragStyleFunction") => set_drag_style_function,
        _ => return None,
    })
}

fn add_constraint_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let priority = rook_types::int32(a.number(0)?);
    let function = a.function(1)?;
    let connection = with_world(lua, |w| {
        let key = SignalKey::event(this, "UIDragDetectorConstraint");
        let connection = w
            .signals
            .connect(key, Handler::Call(function.clone()), false);
        let list = w.drag_detectors.constraints.entry(this).or_default();
        list.push(Constraint {
            connection,
            priority,
            function,
        });
        connection
    });
    Outcome::ret(lua, LConnection(connection))
}

fn set_drag_style_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let function = a.nullable_function(0)?;
    with_world(lua, |w| match function {
        Some(function) => {
            w.drag_detectors.style_fns.insert(this, function);
        }
        None => {
            w.drag_detectors.style_fns.remove(&this);
        }
    });
    Outcome::ret(lua, ())
}

fn live(dom: &rook_dom::Dom, id: InstanceId) -> bool {
    dom.get(id).is_some() && !dom.is_destroyed(id)
}

/// The GuiObject whose Position/Rotation the reference getters read.
fn reference(dom: &rook_dom::Dom, this: InstanceId) -> InstanceId {
    if let Some(target) = dom.ref_property(this, "ReferenceUIInstance")
        && live(dom, target)
        && dom.is_a(target, "GuiObject")
    {
        return target;
    }
    if let Some(parent) = dom.parent(this)
        && live(dom, parent)
        && dom.is_a(parent, "GuiObject")
    {
        return parent;
    }
    this
}

fn get_reference_position(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let position = with_world(lua, |w| {
        let target = reference(&w.dom, this);
        w.dom.udim2_property(target, "Position").unwrap_or_default()
    });
    Outcome::ret(lua, LUDim2(position))
}

fn get_reference_rotation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let rotation = with_world(lua, |w| {
        let target = reference(&w.dom, this);
        w.dom.float_property(target, "Rotation").unwrap_or(0.0)
    });
    Outcome::ret(lua, f64::from(rotation))
}

fn input_value(lua: &Lua, at: (f32, f32)) -> mlua::Result<LuaValue> {
    LVector2(Vector2::new(at.0, at.1)).into_lua(lua)
}

fn parse_udim2(value: &LuaValue) -> Option<UDim2> {
    let LuaValue::UserData(ud) = value else {
        return None;
    };
    ud.borrow::<LUDim2>().ok().map(|v| v.0)
}

fn parse_rotation(value: &LuaValue) -> Option<f32> {
    crate::runtime::ctx::args::number_of(value).map(|n| n as f32)
}

/// Start a drag on the first hit GuiObject with an enabled UIDragDetector
/// child; returns whether a drag began.
pub(crate) fn press(lua: &Lua, hits: &[InstanceId], at: (f32, f32)) -> bool {
    let started = with_world(lua, |w| {
        for &hit in hits {
            if !live(&w.dom, hit) || !w.dom.is_a(hit, "GuiObject") {
                continue;
            }
            let detector = w.dom.children(hit).iter().copied().find(|&child| {
                w.dom.class_name(child) == "UIDragDetector"
                    && live(&w.dom, child)
                    && w.dom.bool_property(child, "Enabled") != Some(false)
            });
            let Some(detector) = detector else {
                continue;
            };
            let start_position = w.dom.udim2_property(hit, "Position").unwrap_or_default();
            let start_rotation = w.dom.float_property(hit, "Rotation").unwrap_or(0.0);
            w.drag_detectors.drag = Some(ActiveDrag {
                detector,
                target: hit,
                start_input: at,
                start_position,
                start_rotation,
            });
            let _ =
                w.dom
                    .set_property_by_name(detector, "DragUDim2", Value::UDim2(UDim2::default()));
            let _ = w
                .dom
                .set_property_by_name(detector, "DragRotation", Value::Float32(0.0));
            return Some(detector);
        }
        None
    });
    let Some(detector) = started else {
        return false;
    };
    let Ok(position) = input_value(lua, at) else {
        return true;
    };
    fire(lua, &SignalKey::event(detector, "DragStart"), &[position]);
    true
}

fn clamp_udim2(value: UDim2, min: UDim2, max: UDim2) -> UDim2 {
    let clamp_axis = |v: UDim, lo: UDim, hi: UDim| {
        UDim::new(
            if hi.scale > lo.scale {
                v.scale.clamp(lo.scale, hi.scale)
            } else {
                v.scale
            },
            if hi.offset > lo.offset {
                v.offset.clamp(lo.offset, hi.offset)
            } else {
                v.offset
            },
        )
    };
    UDim2 {
        x: clamp_axis(value.x, min.x, max.x),
        y: clamp_axis(value.y, min.y, max.y),
    }
}

fn angle(from: (f32, f32), at: (f32, f32), center: (f32, f32)) -> f32 {
    (at.1 - center.1).atan2(at.0 - center.0) - (from.1 - center.1).atan2(from.0 - center.0)
}

/// Move the active drag to `at`; returns whether a drag is active.
pub(crate) fn move_to(lua: &Lua, at: (f32, f32)) -> bool {
    let snapshot = with_world(lua, |w| {
        let active = w.drag_detectors.drag.clone()?;
        if !live(&w.dom, active.detector) || !live(&w.dom, active.target) {
            w.drag_detectors.drag = None;
            return None;
        }
        if w.dom.bool_property(active.detector, "Enabled") == Some(false) {
            w.drag_detectors.drag = None;
            return None;
        }
        let style = w
            .dom
            .enum_item_property(active.detector, "DragStyle")
            .unwrap_or("TranslatePlane")
            .to_owned();
        let relativity = w
            .dom
            .enum_item_property(active.detector, "DragRelativity")
            .unwrap_or("Relative")
            .to_owned();
        let response = w
            .dom
            .enum_item_property(active.detector, "ResponseStyle")
            .unwrap_or("Offset")
            .to_owned();
        let axis = w
            .dom
            .vector2_property(active.detector, "DragAxis")
            .unwrap_or(Vector2::new(1.0, 0.0));
        let style_fn = w.drag_detectors.style_fns.get(&active.detector).cloned();
        let mut constraints: Vec<Constraint> = w
            .drag_detectors
            .constraints
            .get(&active.detector)
            .cloned()
            .unwrap_or_default();
        constraints.sort_by_key(|c| c.priority);
        let min_translation = w
            .dom
            .udim2_property(active.detector, "MinDragTranslation")
            .unwrap_or_default();
        let max_translation = w
            .dom
            .udim2_property(active.detector, "MaxDragTranslation")
            .unwrap_or_default();
        let min_angle = w
            .dom
            .float_property(active.detector, "MinDragAngle")
            .unwrap_or(0.0);
        let max_angle = w
            .dom
            .float_property(active.detector, "MaxDragAngle")
            .unwrap_or(0.0);
        let center = w
            .dom
            .vector2_property(active.target, "AbsolutePosition")
            .zip(w.dom.vector2_property(active.target, "AbsoluteSize"))
            .map(|(pos, size)| {
                (
                    pos.0.x + size.0.x / 2.0,
                    pos.0.y + size.0.y / 2.0 + GUI_INSET,
                )
            })
            .unwrap_or((0.0, 0.0));
        Some((
            active,
            style,
            relativity,
            response,
            axis,
            style_fn,
            constraints,
            min_translation,
            max_translation,
            min_angle,
            max_angle,
            center,
        ))
    });
    let Some((
        active,
        style,
        relativity,
        response,
        axis,
        style_fn,
        constraints,
        min_translation,
        max_translation,
        min_angle,
        max_angle,
        center,
    )) = snapshot
    else {
        return false;
    };
    let dx = at.0 - active.start_input.0;
    let dy = at.1 - active.start_input.1;
    let mut proposed: Option<(UDim2, f32)> = match style.as_str() {
        "Scriptable" => match style_fn {
            Some(function) => {
                let values: mlua::Result<MultiValue> =
                    function.call(LVector2(Vector2::new(at.0, at.1)));
                match values {
                    Ok(values) => {
                        let mut values = values.into_iter();
                        let first = values.next().unwrap_or(LuaValue::Nil);
                        let second = values.next().unwrap_or(LuaValue::Nil);
                        parse_udim2(&first)
                            .map(|position| (position, parse_rotation(&second).unwrap_or(0.0)))
                    }
                    Err(e) => {
                        with_world(lua, |w| {
                            w.push_log(crate::runtime::world::MessageType::Error, e.to_string())
                        });
                        None
                    }
                }
            }
            None => None,
        },
        "TranslateLine" => {
            let (ax, ay) = (axis.x(), axis.y());
            let len2 = ax * ax + ay * ay;
            let (px, py) = if len2 > 0.0 {
                let k = (dx * ax + dy * ay) / len2;
                (ax * k, ay * k)
            } else {
                (0.0, 0.0)
            };
            Some((
                UDim2::from_offset(px.round() as i32, py.round() as i32),
                0.0,
            ))
        }
        "Rotate" => {
            let radians = angle(active.start_input, at, center);
            Some((UDim2::default(), radians.to_degrees()))
        }
        _ => Some((
            UDim2::from_offset(dx.round() as i32, dy.round() as i32),
            0.0,
        )),
    };
    if let Some((mut position, mut rotation)) = proposed {
        for constraint in &constraints {
            let args = (LUDim2(position), f64::from(rotation));
            let values: mlua::Result<MultiValue> = constraint.function.call(args);
            match values {
                Ok(values) => {
                    let mut values = values.into_iter();
                    let first = values.next().unwrap_or(LuaValue::Nil);
                    let second = values.next().unwrap_or(LuaValue::Nil);
                    if let Some(new_position) = parse_udim2(&first) {
                        position = new_position;
                    }
                    if let Some(new_rotation) = parse_rotation(&second) {
                        rotation = new_rotation;
                    }
                }
                Err(e) => with_world(lua, |w| {
                    w.push_log(crate::runtime::world::MessageType::Error, e.to_string())
                }),
            }
        }
        position = clamp_udim2(position, min_translation, max_translation);
        if max_angle > min_angle {
            rotation = rotation.clamp(min_angle, max_angle);
        }
        proposed = Some((position, rotation));
    }
    if let Some((position, rotation)) = proposed {
        let absolute = relativity == "Absolute";
        with_world(lua, |w| {
            let _ =
                w.dom
                    .set_property_by_name(active.detector, "DragUDim2", Value::UDim2(position));
            let _ = w.dom.set_property_by_name(
                active.detector,
                "DragRotation",
                Value::Float32(rotation),
            );
            let custom = matches!(response.as_str(), "CustomOffset" | "CustomScale");
            if !custom {
                let moved = if absolute {
                    position
                } else if response == "Scale" {
                    UDim2::new(
                        active.start_position.x.scale + position.x.scale,
                        active.start_position.x.offset,
                        active.start_position.y.scale + position.y.scale,
                        active.start_position.y.offset,
                    )
                } else {
                    UDim2::new(
                        active.start_position.x.scale,
                        active.start_position.x.offset + position.x.offset,
                        active.start_position.y.scale,
                        active.start_position.y.offset + position.y.offset,
                    )
                };
                let _ = w
                    .dom
                    .set_property_by_name(active.target, "Position", Value::UDim2(moved));
                let _ = w.dom.set_property_by_name(
                    active.target,
                    "Rotation",
                    Value::Float32(active.start_rotation + rotation),
                );
            }
        });
    }
    if let Ok(position) = input_value(lua, at) {
        fire(
            lua,
            &SignalKey::event(active.detector, "DragContinue"),
            &[position],
        );
    }
    true
}

/// Release the active drag; returns whether one was active.
pub(crate) fn release(lua: &Lua, at: (f32, f32)) -> bool {
    let Some(active) = with_world(lua, |w| w.drag_detectors.drag.take()) else {
        return false;
    };
    if let Ok(position) = input_value(lua, at) {
        fire(
            lua,
            &SignalKey::event(active.detector, "DragEnd"),
            &[position],
        );
    }
    true
}
