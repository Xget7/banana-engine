//! UserInputService:CreateVirtualInput and the VirtualInput objects it
//! makes: validation here, input queued for the engine's frame loop in
//! `InputState.virtual_events`.

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Vector2;

use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LVector2;
use crate::virtual_input::VirtualInputEvent;

pub(super) fn create_virtual_input(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let target = a.opt_instance(0)?;
    let id = with_world(lua, |w| -> Result<InstanceId, ScriptError> {
        if !w.is_client {
            return Err(ScriptError(
                "VirtualInput is not supported in this context".into(),
            ));
        }
        if let Some(target) = target {
            if w.dom.is_destroyed(target) {
                return Err(ScriptError("VirtualInput target has been destroyed".into()));
            }
            if !w.dom.is_a(target, "LayerCollector") {
                return Err(ScriptError(
                    "VirtualInput target must be a LayerCollector".into(),
                ));
            }
            if !w.dom.is_ancestor_of(w.dom.root(), target) {
                return Err(ScriptError(
                    "VirtualInput target must be parented to the DataModel".into(),
                ));
            }
        }
        let id = w
            .dom
            .create_by_name("VirtualInput")
            .map_err(ScriptError::from)?;
        w.input.virtual_inputs.insert(id, target);
        Ok(id)
    })?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

/// The virtual input's target, after checking this DataModel is a client
/// still receiving input and the target window still exists.
fn target_of(lua: &Lua, this: InstanceId) -> ApiResult<Option<InstanceId>> {
    with_world(lua, |w| {
        if !w.is_client {
            return Err(ScriptError(
                "VirtualInput is not supported in this context".into(),
            ));
        }
        let Some(target) = w.input.virtual_inputs.get(&this).copied() else {
            return Err(ScriptError("VirtualInput is no longer available".into()));
        };
        if let Some(target) = target {
            if w.dom.is_destroyed(target) {
                return Err(ScriptError("VirtualInput target has been destroyed".into()));
            }
            if !w.dom.is_ancestor_of(w.dom.root(), target) {
                return Err(ScriptError(
                    "VirtualInput target is no longer parented".into(),
                ));
            }
        }
        Ok(target)
    })
}

fn vector2_value(v: &LuaValue, what: &str) -> ApiResult<Vector2> {
    if v.is_nil() {
        return Ok(Vector2::new(0.0, 0.0));
    }
    let Some(ud) = v.as_userdata() else {
        return Err(ScriptError(format!("{what} must be a Vector2")));
    };
    let Ok(v2) = ud.borrow::<LVector2>() else {
        return Err(ScriptError(format!("{what} must be a Vector2")));
    };
    if !v2.0.x().is_finite() || !v2.0.y().is_finite() {
        return Err(ScriptError(format!("{what} must be finite")));
    }
    Ok(Vector2::new(v2.0.x(), v2.0.y()))
}

fn position_arg(a: &Args, i: usize) -> ApiResult<Vector2> {
    let v = a.userdata::<LVector2>(i, "Vector2")?.0;
    let (x, y) = (v.x(), v.y());
    if !x.is_finite() || !y.is_finite() || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0 {
        return Err(ScriptError(
            "VirtualInput position must be finite and within 1,000,000 pixels".into(),
        ));
    }
    Ok(Vector2::new(x, y))
}

fn delta_arg(a: &Args, i: usize) -> ApiResult<Vector2> {
    let v = a.userdata::<LVector2>(i, "Vector2")?.0;
    if !v.x().is_finite() || !v.y().is_finite() {
        return Err(ScriptError("VirtualInput delta must be finite".into()));
    }
    Ok(Vector2::new(v.x(), v.y()))
}

fn required_bool(a: &Args, i: usize) -> ApiResult<bool> {
    if a.get(i).is_nil() {
        return Err(a.missing(i));
    }
    a.bool_or(i, false)
}

fn queue(lua: &Lua, event: VirtualInputEvent) {
    with_world(lua, |w| w.input.virtual_events.push(event));
}

const CORE_KEYS: [&str; 5] = ["Escape", "F9", "F11", "F12", "PrintScreen"];
const TEXT_KEYS: [&str; 6] = ["Backspace", "Delete", "Left", "Right", "Up", "Down"];

pub(super) fn send_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pressed = required_bool(a, 0)?;
    a.enum_value(lua, 1, "KeyCode")?;
    let name = crate::types::enums::item_name(lua, a.get(1), "KeyCode")
        .ok_or_else(|| ScriptError("Unable to cast value to KeyCode".into()))?
        .to_owned();
    let repeated = if a.get(2).is_nil() {
        false
    } else {
        a.bool_or(2, false)?
    };
    let target = target_of(lua, this)?;
    if repeated && (!pressed || !TEXT_KEYS.contains(&name.as_str())) {
        return Err(ScriptError(
            "isRepeatedKey can only be true for a text-manipulation key press".into(),
        ));
    }
    if target.is_none() && CORE_KEYS.contains(&name.as_str()) {
        return Err(ScriptError(
            "SendKey cannot simulate a key bound to a core action".into(),
        ));
    }
    queue(
        lua,
        VirtualInputEvent::Key {
            code: name,
            down: pressed,
        },
    );
    Outcome::ret(lua, ())
}

pub(super) fn send_mouse_position(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pos = position_arg(a, 0)?;
    target_of(lua, this)?;
    queue(
        lua,
        VirtualInputEvent::MouseMove {
            x: pos.x(),
            y: pos.y(),
        },
    );
    Outcome::ret(lua, ())
}

pub(super) fn send_mouse_delta(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let delta = delta_arg(a, 0)?;
    let target = target_of(lua, this)?;
    if target.is_some() {
        return Err(ScriptError(
            "SendMouseDelta cannot target a plugin window".into(),
        ));
    }
    let locked = with_world(lua, |w| {
        w.dom
            .find_service("UserInputService")
            .and_then(|uis| w.dom.enum_item_property(uis, "MouseBehavior"))
            .is_some_and(|mode| mode == "LockCenter" || mode == "LockCurrentPosition")
    });
    if !locked {
        return Err(ScriptError(
            "Mouse cursor must be locked to send mouse delta".into(),
        ));
    }
    queue(
        lua,
        VirtualInputEvent::MouseMotion {
            dx: delta.x(),
            dy: delta.y(),
        },
    );
    Outcome::ret(lua, ())
}

pub(super) fn send_mouse_button(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pos = position_arg(a, 0)?;
    let kind = a.enum_value(lua, 1, "UserInputType")?;
    let button = match kind {
        0 => 1u8,
        1 => 2,
        2 => 3,
        _ => {
            return Err(ScriptError(
                "SendMouseButton only supports MouseButton1, MouseButton2, or MouseButton3".into(),
            ));
        }
    };
    let down = required_bool(a, 2)?;
    if !a.get(3).is_nil() {
        let repeat = a.number(3)?;
        if repeat < 0.0 || repeat.fract() != 0.0 {
            return Err(ScriptError(
                "repeatCount must be a non-negative integer".into(),
            ));
        }
    }
    target_of(lua, this)?;
    let current = with_world(lua, |w| {
        let mut state = w.input.buttons[usize::from(button - 1)];
        for event in &w.input.virtual_events {
            if let VirtualInputEvent::MouseButton {
                button: queued,
                down: queued_down,
            } = event
                && *queued == button
            {
                state = *queued_down;
            }
        }
        state
    });
    if current == down {
        return Err(ScriptError(if down {
            "Mouse button is already pressed".into()
        } else {
            "Mouse button is not pressed".into()
        }));
    }
    queue(
        lua,
        VirtualInputEvent::MouseMove {
            x: pos.x(),
            y: pos.y(),
        },
    );
    queue(lua, VirtualInputEvent::MouseButton { button, down });
    Outcome::ret(lua, ())
}

fn pointer_number(table: &Table, key: &str) -> ApiResult<f64> {
    let value: LuaValue = table.raw_get(key)?;
    if value.is_nil() {
        return Ok(0.0);
    }
    let n = number_of(&value)
        .ok_or_else(|| ScriptError(format!("pointerAction.{key} must be a number")))?;
    if !n.is_finite() {
        return Err(ScriptError(format!("pointerAction.{key} must be finite")));
    }
    Ok(n)
}

pub(super) fn send_pointer_action(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pos = position_arg(a, 0)?;
    let action = match a.get(1) {
        LuaValue::Table(t) => t,
        LuaValue::Nil => return Err(a.missing(1)),
        _ => return Err(a.wrong(1, "table")),
    };
    let wheel = pointer_number(action, "Wheel")?;
    let pinch = pointer_number(action, "Pinch")?;
    let pan_value: LuaValue = action.raw_get("Pan")?;
    let pan = vector2_value(&pan_value, "pointerAction.Pan")?;
    target_of(lua, this)?;
    if wheel == 0.0 && pan.x() == 0.0 && pan.y() == 0.0 && pinch == 0.0 {
        return Outcome::ret(lua, ());
    }
    queue(
        lua,
        VirtualInputEvent::PointerAction {
            x: pos.x(),
            y: pos.y(),
            wheel: wheel as f32,
            pan: (pan.x(), pan.y()),
            pinch: pinch as f32,
        },
    );
    Outcome::ret(lua, ())
}

pub(super) fn send_text_input(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    target_of(lua, this)?;
    queue(lua, VirtualInputEvent::Text { text });
    Outcome::ret(lua, ())
}
