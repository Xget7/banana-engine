//! Controller and its humanoid, vehicle and skateboard subclasses
//! (BE-162, creator-docs snapshot 2026-12-18; behavior record in
//! `docs/behavior/physics/controller.md`).
//!
//! A Controller keeps the buttons it has bound and their captions on the
//! DataModel's runtime, and `GetButton` reads the DataModel's current
//! physical button state. `ButtonChanged` fires for bound buttons when
//! that state changes. Presses come from the client's input bridge; a
//! server has no local input, so its buttons stay up. Captions are
//! validated and kept, but no touch or controller UI draws them yet.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{DomError, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, display_value, format_number};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

/// `Enum.Button.Jump` and `Enum.Button.Dismount` from the pinned database.
const JUMP: u32 = 32;
const DISMOUNT: u32 = 8;

#[derive(Debug, Default)]
pub(crate) struct Controllers {
    /// Each Controller's bound buttons and the captions they were given.
    binds: FxHashMap<InstanceId, FxHashMap<u32, String>>,
    /// Physical buttons currently held (clients only).
    pressed: FxHashSet<u32>,
}

impl Controllers {
    pub(crate) fn bind(&mut self, controller: InstanceId, button: u32, caption: String) {
        self.binds
            .entry(controller)
            .or_default()
            .insert(button, caption);
    }

    pub(crate) fn unbind(&mut self, controller: InstanceId, button: u32) {
        if let Some(binds) = self.binds.get_mut(&controller) {
            binds.remove(&button);
            if binds.is_empty() {
                self.binds.remove(&controller);
            }
        }
    }

    pub(crate) fn is_bound(&self, controller: InstanceId, button: u32) -> bool {
        self.binds
            .get(&controller)
            .is_some_and(|binds| binds.contains_key(&button))
    }

    pub(crate) fn is_pressed(&self, button: u32) -> bool {
        self.pressed.contains(&button)
    }

    /// Change whether `button` is held; returns whether its state changed.
    pub(crate) fn press(&mut self, button: u32, down: bool) -> bool {
        if down {
            self.pressed.insert(button)
        } else {
            self.pressed.remove(&button)
        }
    }

    /// Controllers that have `button` bound, for `ButtonChanged`.
    pub(crate) fn bound_to(&self, button: u32) -> Vec<InstanceId> {
        self.binds
            .iter()
            .filter(|(_, binds)| binds.contains_key(&button))
            .map(|(&controller, _)| controller)
            .collect()
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.binds.remove(&id);
    }
}

/// The button value mapped by a key or gamepad button name, if any:
/// Space and ButtonA press Jump; Backspace and ButtonB press Dismount
/// (Inference from the documented defaults and the Creator Hub's
/// Dismount/Backspace example).
pub(crate) fn button_for_key(name: &str) -> Option<u32> {
    Some(match name {
        "Space" | "ButtonA" => JUMP,
        "Backspace" | "ButtonB" => DISMOUNT,
        _ => return None,
    })
}

/// Make sure ControllerService holds a HumanoidController, as Roblox's
/// client container does (creator-docs HumanoidController example).
pub(crate) fn ensure_humanoid_controller(
    w: &mut World,
    service: InstanceId,
) -> Result<(), DomError> {
    if w.dom
        .find_first_child_of_class(service, "HumanoidController")
        .is_some()
    {
        return Ok(());
    }
    let id = w.dom.create_by_name("HumanoidController")?;
    w.dom.set_parent(id, Some(service))
}

fn bind_button(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let button = a.enum_value(lua, 0, "Button")?;
    let caption = match a.get(1) {
        LuaValue::Nil => return Err(a.missing(1)),
        LuaValue::String(s) => s.to_string_lossy(),
        LuaValue::Integer(n) => n.to_string(),
        LuaValue::Number(n) => format_number(*n),
        v => display_value(lua, v),
    };
    with_world(lua, |w| w.controllers.bind(this, button, caption));
    Outcome::ret(lua, ())
}

fn get_button(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let button = a.enum_value(lua, 0, "Button")?;
    let pressed = with_world(lua, |w| -> ApiResult<bool> {
        if w.controllers.is_bound(this, button) {
            Ok(w.controllers.is_pressed(button))
        } else {
            Err(ScriptError(
                "Button has not been bound. Call BindButton first.".into(),
            ))
        }
    })?;
    Outcome::ret(lua, pressed)
}

fn unbind_button(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let button = a.enum_value(lua, 0, "Button")?;
    with_world(lua, |w| w.controllers.unbind(this, button));
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Controller", "BindButton" | "bindButton") => bind_button,
        ("Controller", "GetButton" | "getButton") => get_button,
        ("Controller", "UnbindButton") => unbind_button,
        _ => return None,
    })
}
