//! ContextActionService, kept in `luau/context_action.luau`; the engine
//! offers it input through [`crate::Runtime::context_action`] and exposes
//! the customization methods through [`native`].

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "ContextActionService" {
        return None;
    }
    Some(match name {
        "GetButton" => get_button,
        "GetCurrentLocalToolIcon" => get_current_local_tool_icon,
        "SetDescription" => set_description,
        "SetImage" => set_image,
        "SetPosition" => set_position,
        "SetTitle" => set_title,
        _ => return None,
    })
}

pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    if owner != "ContextActionService" {
        return None;
    }
    Some(match name {
        "BindAction" | "BindActionToInputTypes" => {
            "local std = ... local c, run = std.context_action, std.game:GetService('RunService') return function(_, name, fn, touch, ...) if name == nil then std.error('Argument 1 missing or nil', 0) end if not run:IsClient() then std.error('ContextActionService:BindAction can only be called from a local script', 0) end c.bind('game', name, fn, touch, nil, ...) end"
        }
        "BindActionAtPriority" => {
            "local std = ... local c, run = std.context_action, std.game:GetService('RunService') return function(_, name, fn, touch, priority, ...) if name == nil then std.error('Argument 1 missing or nil', 0) end if not run:IsClient() then std.error('ContextActionService:BindAction can only be called from a local script', 0) end c.bind('game', name, fn, touch, priority, ...) end"
        }
        "BindCoreAction" => {
            "local c = (...).context_action return function(_, name, fn, touch, ...) c.bind('core', name, fn, touch, nil, ...) end"
        }
        "BindCoreActionAtPriority" => {
            "local c = (...).context_action return function(_, name, fn, touch, priority, ...) c.bind('core', name, fn, touch, priority, ...) end"
        }
        "UnbindAction" => {
            "local c = (...).context_action return function(_, name) c.unbind('game', name) end"
        }
        "UnbindCoreAction" => {
            "local c = (...).context_action return function(_, name) c.unbind('core', name) end"
        }
        "BindActivate" => {
            "local std = ... local c, run = std.context_action, std.game:GetService('RunService') return function(_, inputType, ...) if not run:IsClient() then std.error('ContextActionService:BindActivate can only be called from a local script', 0) end c.bind_activate(inputType, ...) end"
        }
        "UnbindActivate" => {
            "local std = ... local c, run = std.context_action, std.game:GetService('RunService') return function(_, inputType, key) if not run:IsClient() then std.error('ContextActionService:UnbindActivate can only be called from a local script', 0) end c.unbind_activate(inputType, key) end"
        }
        "UnbindAllActions" => {
            "local c = (...).context_action return function() c.unbind_all('game') end"
        }
        "GetAllBoundActionInfo" => {
            "local c = (...).context_action return function() return c.info('game') end"
        }
        "GetAllBoundCoreActionInfo" => {
            "local c = (...).context_action return function() return c.info('core') end"
        }
        "GetBoundActionInfo" => {
            "local c = (...).context_action return function(_, name) return c.info('game')[name] or {} end"
        }
        "GetBoundCoreActionInfo" => {
            "local c = (...).context_action return function(_, name) return c.info('core')[name] or {} end"
        }
        _ => return None,
    })
}

fn action_function(lua: &Lua, name: &str) -> ApiResult<mlua::Function> {
    let std: Table = lua.named_registry_value("rook.std")?;
    let actions: Table = std.get("context_action")?;
    Ok(actions.get(name)?)
}

fn set_string_field(lua: &Lua, function: &str, a: &Args) -> ApiResult<Outcome> {
    let action = a.string(0)?;
    let value = a.string(1)?;
    action_function(lua, function)?.call::<()>((action, value))?;
    Outcome::ret(lua, ())
}

fn set_description(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    set_string_field(lua, "set_description", a)
}

fn set_image(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    set_string_field(lua, "set_image", a)
}

fn set_title(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    set_string_field(lua, "set_title", a)
}

fn set_position(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let action = a.string(0)?;
    let _: crate::types::LUDim2 = a.userdata::<crate::types::LUDim2>(1, "UDim2")?;
    let position = a.get(1).clone();
    action_function(lua, "set_position")?.call::<()>((action, position))?;
    Outcome::ret(lua, ())
}

fn get_button(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let action = a.string(0)?;
    let button: LuaValue = action_function(lua, "get_button")?.call(action)?;
    Outcome::ret(lua, button)
}

fn get_current_local_tool_icon(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let texture = with_world(lua, |w| {
        let player = w.dom.local_player()?;
        let character = w.dom.ref_property(player, "Character")?;
        let tool = w
            .dom
            .children(character)
            .iter()
            .copied()
            .find(|&tool| crate::runtime::area::tool_holder(&w.dom, tool).is_some())?;
        let property = crate::api::properties::stored_property(w, tool, "TextureId")?;
        w.dom.read_property(tool, property, |value| match value {
            rook_types::Value::String(s) => Some(s.clone()),
            other => other.content_url().map(str::to_owned),
        })
    });
    match texture {
        Some(texture) => Outcome::ret(lua, texture),
        None => Outcome::ret(lua, ""),
    }
}
