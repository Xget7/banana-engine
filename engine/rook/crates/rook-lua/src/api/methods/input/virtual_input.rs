//! UserInputService:CreateVirtualInput and the VirtualInput objects it
//! makes: validation here, input queued for the engine's frame loop in
//! `InputState.virtual_events`.

use crate::interface_area::InterfaceWorld;
use mlua::{AnyUserData, Function, Lua, Table, UserData, UserDataFields, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::{UserInputState, Vector2};

use crate::api::instance::{Member, find_member, get_member, key_of, write_property};
use crate::api::methods::RawMethod;
use crate::api::methods::dom_queries::gui_inset;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::{Args, display_value, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, ctx, with_world};
use crate::runtime::signal::SignalKind;
use crate::types::LVector2;
use crate::virtual_input::VirtualInputEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LuaVirtualInput(InstanceId);

impl UserData for LuaVirtualInput {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Object");
        f.add_meta_field_with("__index", |lua| {
            lua.named_registry_value::<Function>("rook.virtual_input.index")
        });
        f.add_meta_field_with("__newindex", |lua| {
            lua.named_registry_value::<Function>("rook.virtual_input.newindex")
        });
        f.add_meta_field_with("__tostring", |lua| {
            lua.create_function(|_, _: mlua::UserDataRef<LuaVirtualInput>| Ok("VirtualInput"))
        });
    }
}

const OUT_OF_RANGE: &str = "VirtualInput position must be finite and within 1,000,000 pixels";

fn object_method(lua: &Lua, name: &'static str, raw: RawMethod) -> mlua::Result<Function> {
    api_fn(lua, move |lua, args| {
        let mut vals = args.into_vec();
        let this = match vals.first() {
            Some(LuaValue::UserData(ud)) => ud.borrow::<LuaVirtualInput>().ok().map(|t| t.0),
            _ => None,
        };
        let Some(this) = this else {
            return Err(ScriptError(format!(
                "Expected ':' not '.' calling member function {name}"
            )));
        };
        vals.remove(0);
        raw(lua, this, &Args::declared_by(vals, "VirtualInput", name)?)
    })
}

fn object_is_a(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    Outcome::ret(lua, with_world(lua, |w| w.dom.is_a(this, &class)))
}

fn object_property_changed_signal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let (member, _) = find_member(lua, this, &name, false);
    if !matches!(member, Some(Member::Property(_))) {
        return Err(ScriptError(format!("{name} is not a valid property name.")));
    }
    let pid = with_world(lua, |w| {
        crate::api::properties::stored_property(w, this, &name)
    })
    .ok_or_else(|| ScriptError(format!("{name} is not a valid property name.")))?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::Property(pid),
        },
    )
}

fn install_object(lua: &Lua) -> mlua::Result<()> {
    if lua
        .named_registry_value::<Option<Function>>("rook.virtual_input.index")?
        .is_some()
    {
        return Ok(());
    }
    let methods = lua.create_table()?;
    for (name, raw) in [
        ("SendKey", send_key as RawMethod),
        ("SendMouseButton", send_mouse_button),
        ("SendMouseDelta", send_mouse_delta),
        ("SendMousePosition", send_mouse_position),
        ("SendPointerAction", send_pointer_action),
        ("SendTextInput", send_text_input),
        ("SendTouch", send_touch),
        ("IsA", object_is_a),
        ("isA", object_is_a),
        ("GetPropertyChangedSignal", object_property_changed_signal),
    ] {
        methods.set(name, object_method(lua, name, raw)?)?;
    }
    let index = lua.create_function(
        move |lua, (this, key): (AnyUserData, LuaValue)| -> mlua::Result<LuaValue> {
            let id = this.borrow::<LuaVirtualInput>()?.0;
            let name = match &key {
                LuaValue::String(s) => s.to_string_lossy(),
                other => display_value(lua, other),
            };
            if let LuaValue::Function(f) = methods.raw_get::<LuaValue>(name.as_str())? {
                return Ok(LuaValue::Function(f));
            }
            let (value, _, _) = get_member(lua, id, &name).map_err(|e| crate::types::err(e.0))?;
            Ok(value)
        },
    )?;
    let newindex = lua.create_function(
        |lua, (this, key, value): (AnyUserData, LuaValue, LuaValue)| -> mlua::Result<()> {
            let id = this.borrow::<LuaVirtualInput>()?.0;
            let name = match &key {
                LuaValue::String(s) => s.to_string_lossy(),
                other => display_value(lua, other),
            };
            if matches!(name.as_str(), "ClassName" | "className") {
                return Err(crate::types::err(
                    "Unable to assign property ClassName. Property is read only",
                ));
            }
            if matches!(
                find_member(lua, id, &name, false).0,
                Some(Member::Property(_))
            ) {
                return match write_property(lua, id, &name, &value) {
                    Ok(Ok(())) => Ok(()),
                    Ok(Err(e)) => Err(crate::types::err(e.0)),
                    Err(e) => Err(crate::types::err(format!(
                        "Unable to assign property {name}. {e}"
                    ))),
                };
            }
            let (class, full) = with_world(lua, |w| {
                (w.dom.class_name(id).to_owned(), w.dom.full_name(id))
            });
            Err(crate::types::err(format!(
                "{name} is not a valid member of {class} \"{full}\""
            )))
        },
    )?;
    lua.set_named_registry_value("rook.virtual_input.index", index)?;
    lua.set_named_registry_value("rook.virtual_input.newindex", newindex)?;
    Ok(())
}

fn push_virtual_input(lua: &Lua, id: InstanceId) -> mlua::Result<AnyUserData> {
    install_object(lua)?;
    let c = ctx(lua);
    let key = key_of(id);
    if let LuaValue::UserData(u) = c.instances.raw_get::<LuaValue>(key)? {
        return Ok(u);
    }
    let ud = lua.create_userdata(LuaVirtualInput(id))?;
    c.instances.raw_set(key, ud.clone())?;
    c.instance_keys.raw_set(ud.clone(), key)?;
    Ok(ud)
}

pub(super) fn create_virtual_input(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let target = a.opt_instance(0)?;
    let id = with_world(lua, |w| -> Result<InstanceId, ScriptError> {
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
        if w.is_client {
            w.input.virtual_inputs.insert(id, target);
        }
        Ok(id)
    })?;
    Outcome::ret(lua, push_virtual_input(lua, id)?)
}

/// The virtual input's target, after checking this DataModel is a client
/// still receiving input and the target window still exists.
fn target_of(lua: &Lua, this: InstanceId) -> ApiResult<Option<InstanceId>> {
    with_world(lua, |w| {
        if !w.is_client {
            return Err(ScriptError(
                "VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel."
                    .into(),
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

fn screen_insets(lua: &Lua, this: InstanceId) -> &'static str {
    with_world(lua, |w| w.dom.enum_item_property(this, "ScreenInsets")).unwrap_or("None")
}

fn viewport_position(lua: &Lua, this: InstanceId, a: &Args, i: usize) -> ApiResult<Vector2> {
    let v = a.userdata::<LVector2>(i, "Vector2")?.0;
    let top = if screen_insets(lua, this) == "CoreUISafeInsets" {
        gui_inset(lua)
    } else {
        0.0
    };
    let (x, y) = (v.x(), v.y() + top);
    if !x.is_finite() || !y.is_finite() || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0 {
        return Err(ScriptError(OUT_OF_RANGE.into()));
    }
    Ok(Vector2::new(x, y))
}

fn check_position_target(lua: &Lua, this: InstanceId) -> ApiResult<()> {
    if target_of(lua, this)?.is_some() && screen_insets(lua, this) != "None" {
        return Err(ScriptError(
            "VirtualInput.ScreenInsets must be None when targeting a plugin window".into(),
        ));
    }
    Ok(())
}

fn delta_arg(a: &Args, i: usize) -> ApiResult<Vector2> {
    let v = a.userdata::<LVector2>(i, "Vector2")?.0;
    if !v.x().is_finite() || !v.y().is_finite() {
        return Err(ScriptError("VirtualInput delta must be finite".into()));
    }
    Ok(Vector2::new(v.x(), v.y()))
}

fn queue(lua: &Lua, event: VirtualInputEvent) {
    with_world(lua, |w| w.input.virtual_events.push(event));
}

const MAX_FINGERS: usize = 32;

const CORE_KEYS: [&str; 10] = [
    "Escape",
    "F7",
    "F9",
    "F11",
    "F12",
    "PrintScreen",
    "Tab",
    "ButtonB",
    "ButtonStart",
    "DPadUp",
];
const TEXT_KEYS: [&str; 6] = ["Backspace", "Delete", "Left", "Right", "Up", "Down"];

pub(super) fn send_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pressed = a.required_bool(0)?;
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
    if repeated && !TEXT_KEYS.contains(&name.as_str()) {
        return Err(ScriptError(
            "VirtualInput::SendKey: isRepeatedKey is only valid for text manipulation keys.".into(),
        ));
    }
    if target.is_none() && CORE_KEYS.contains(&name.as_str()) {
        return Err(ScriptError(
            "VirtualInput::SendKey: key is permanently bound to a CoreGUI core action. VirtualInput cannot process this key."
                .into(),
        ));
    }
    if repeated && !pressed {
        return Outcome::ret(lua, ());
    }
    let event = if repeated {
        VirtualInputEvent::KeyRepeat { code: name }
    } else {
        VirtualInputEvent::Key {
            code: name,
            down: pressed,
        }
    };
    queue(lua, event);
    Outcome::ret(lua, ())
}

pub(super) fn send_mouse_position(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pos = viewport_position(lua, this, a, 0)?;
    check_position_target(lua, this)?;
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
            && !w.mouse_freed()
    });
    if !locked {
        return Err(ScriptError(
            "VirtualInput::SendMouseDelta: cursor is not locked.".into(),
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
    let pos = viewport_position(lua, this, a, 0)?;
    let kind = a.enum_value(lua, 1, "UserInputType")?;
    let button = match kind {
        0 => 1u8,
        1 => 2,
        2 => 3,
        _ => {
            return Err(ScriptError(
                "VirtualInput::SendMouseButton: unsupported button type.".into(),
            ));
        }
    };
    let down = a.required_bool(2)?;
    if !a.get(3).is_nil() {
        let repeat = a.number(3)?;
        if repeat < 0.0 || repeat.fract() != 0.0 {
            return Err(ScriptError(
                "repeatCount must be a non-negative integer".into(),
            ));
        }
    }
    check_position_target(lua, this)?;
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
        return Err(ScriptError(
            "VirtualInput::SendMouseButton: duplicate button state.".into(),
        ));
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
    let n = number_of(&value).unwrap_or(0.0);
    if !n.is_finite() {
        return Err(ScriptError(format!("pointerAction.{key} must be finite")));
    }
    Ok(n)
}

pub(super) fn send_pointer_action(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pos = viewport_position(lua, this, a, 0)?;
    let action = match a.get(1) {
        LuaValue::Table(t) => t,
        LuaValue::Nil => return Err(a.missing(1)),
        _ => return Err(a.wrong(1, "table")),
    };
    let wheel = pointer_number(action, "Wheel")?;
    let pinch = pointer_number(action, "Pinch")?;
    let pan_value: LuaValue = action.raw_get("Pan")?;
    let pan = vector2_value(&pan_value, "pointerAction.Pan").map_err(|e| {
        match pan_value.as_userdata() {
            Some(_) => e,
            None => ScriptError("Variant cast failed".into()),
        }
    })?;
    if wheel == 0.0 && pan.x() == 0.0 && pan.y() == 0.0 && pinch == 0.0 {
        return Outcome::ret(lua, ());
    }
    check_position_target(lua, this)?;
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

pub(super) fn send_touch(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let finger = a.number(0)?.round() as i64;
    let state = match a.enum_value(lua, 1, "UserInputState")? {
        0 => Some(UserInputState::Begin),
        1 => Some(UserInputState::Change),
        2 => Some(UserInputState::End),
        _ => None,
    };
    let refuse = |why: String| ScriptError(format!("VirtualInput::SendTouch: {why}"));
    let pos = viewport_position(lua, this, a, 2).map_err(|e| {
        if e.0 == OUT_OF_RANGE {
            refuse("position is outside the supported range.".into())
        } else {
            e
        }
    })?;
    if finger <= 0 {
        return Err(refuse("touchId must be a positive integer.".into()));
    }
    let Some(state) = state else {
        return Err(refuse("state must be Begin, Change or End.".into()));
    };
    let down = with_world(lua, |w| {
        w.input
            .virtual_touches
            .get(&this)
            .is_some_and(|touches| touches.contains_key(&finger))
    });
    match (state, down) {
        (UserInputState::Begin, true) => {
            return Err(refuse(format!("touchId {finger} is already down.")));
        }
        (UserInputState::Change | UserInputState::End, false) => {
            return Err(refuse(format!("touchId {finger} is not down.")));
        }
        _ => {}
    }
    if target_of(lua, this)?.is_some() {
        return Err(ScriptError(
            "SendTouch cannot target a plugin window".into(),
        ));
    }
    let at = (pos.x(), pos.y());
    with_world(lua, |w| -> Result<(), ScriptError> {
        let down = w.input.virtual_touches.entry(this).or_default();
        if state == UserInputState::Begin && down.len() >= MAX_FINGERS {
            return Err(ScriptError(format!(
                "VirtualInput already has {MAX_FINGERS} touches down"
            )));
        }
        if state == UserInputState::End {
            down.remove(&finger);
        } else {
            down.insert(finger, at);
        }
        w.input.virtual_events.push(VirtualInputEvent::Touch {
            finger: (this, finger),
            state,
            x: at.0,
            y: at.1,
        });
        Ok(())
    })?;
    Outcome::ret(lua, ())
}
