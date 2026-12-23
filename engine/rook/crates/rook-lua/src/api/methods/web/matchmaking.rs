use std::cell::RefCell;
use std::rc::Rc;

use mlua::{AnyUserData, Lua, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;

use crate::api::methods::RawMethod;
use crate::api::methods::instances::attributes::attribute_value;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::to_lua;
use crate::runtime::ctx::{ApiResult, Outcome};

#[derive(Debug, Default)]
struct MatchmakingState {
    attributes: FxHashMap<String, Value>,
}

#[derive(Debug, Clone)]
struct StateHandle(Rc<RefCell<MatchmakingState>>);

impl UserData for StateHandle {}

fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<AnyUserData>>("rook.matchmaking_state")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let handle = StateHandle(Rc::new(RefCell::new(MatchmakingState::default())));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.matchmaking_state", ud)?;
    Ok(handle)
}

fn name_arg(a: &Args) -> ApiResult<String> {
    match a.get(0) {
        LuaValue::Table(_) => Ok("{}".into()),
        _ => a.string(0),
    }
}

fn not_found(name: &str) -> String {
    format!("Server attribute '{name}' not found")
}

fn server_value(value: &LuaValue) -> Option<Value> {
    match value {
        LuaValue::Boolean(_) | LuaValue::Integer(_) | LuaValue::Number(_) | LuaValue::String(_) => {
            attribute_value(value).ok().flatten()
        }
        _ => None,
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        _ => "number",
    }
}

fn get_server_attribute(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_arg(a)?;
    let value = state(lua)?.0.borrow().attributes.get(&name).cloned();
    match value {
        Some(value) => Outcome::ret(lua, (to_lua(lua, &value, None)?, LuaValue::Nil)),
        None => Outcome::ret(lua, (LuaValue::Nil, not_found(&name))),
    }
}

fn set_server_attribute(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_arg(a)?;
    if a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let handle = state(lua)?;
    let mut state = handle.0.borrow_mut();
    let Some(held) = state.attributes.get_mut(&name) else {
        return Outcome::ret(lua, (false, not_found(&name)));
    };
    match server_value(a.get(1)) {
        Some(value) if kind_of(&value) == kind_of(held) => {
            *held = value;
            Outcome::ret(lua, (true, LuaValue::Nil))
        }
        _ => {
            let kind = kind_of(held);
            Outcome::ret(
                lua,
                (
                    false,
                    format!("Value for attribute '{name}' must be a {kind}"),
                ),
            )
        }
    }
}

fn initialize_for_studio(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let table = match a.get(0) {
        LuaValue::Table(table) => table,
        LuaValue::Nil => return Err(a.missing(0)),
        _ => return Err(a.cast_error(0, "Dictionary")),
    };
    if table.raw_len() > 0 {
        return Err(a.cast_error(0, "Dictionary"));
    }
    let mut attributes = FxHashMap::default();
    for pair in table.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(name) = key else {
            return Outcome::ret(lua, (false, "Server attribute names must be strings."));
        };
        let name = name.to_string_lossy();
        let Some(value) = server_value(&value) else {
            return Outcome::ret(
                lua,
                (
                    false,
                    format!("Invalid type for server attribute: '{name}'"),
                ),
            );
        };
        attributes.insert(name, value);
    }
    state(lua)?.0.borrow_mut().attributes = attributes;
    Outcome::ret(lua, (true, LuaValue::Nil))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MatchmakingService", "GetServerAttribute") => get_server_attribute,
        ("MatchmakingService", "SetServerAttribute") => set_server_attribute,
        ("MatchmakingService", "InitializeServerAttributesForStudio") => initialize_for_studio,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use crate::runtime::world::MessageType;

    fn step(rt: &Runtime) {
        rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Legacy);
        rt.resume_due(Queue::Task);
        rt.drain_deferred();
    }

    fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
        for _ in 0..frames {
            step(rt);
        }
        rt.take_log()
            .into_iter()
            .map(|e| match e.kind {
                MessageType::Error => format!("ERR {}", e.message),
                MessageType::Warning => format!("WARN {}", e.message),
                _ => e.message,
            })
            .collect()
    }

    fn runtime() -> Runtime {
        Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
    }

    fn run(rt: &Runtime, source: &str) -> Vec<String> {
        rt.run_source("Workspace.Script", source, None).unwrap();
        finish(rt, 0)
    }

    #[test]
    fn server_attributes_are_initialized_and_keep_their_type() {
        for client in [false, true] {
            let rt = runtime();
            rt.world_mut().is_client = client;
            let out = run(
                &rt,
                r#"
                local service = game:GetService("MatchmakingService")
                print(service:GetServerAttribute("Level"))
                print(service:SetServerAttribute("Level", 1))
                print(service:InitializeServerAttributesForStudio({ Level = 10, Mode = "Synthetic" }))
                print(service:SetServerAttribute("Level", 25))
                print(service:SetServerAttribute("Level", "abc"))
                print(service:SetServerAttribute("Level", {}))
                print(service:SetServerAttribute("Mode", string.rep("a", 51)))
                print(service:GetServerAttribute("Level"))
                print(select(2, pcall(service.SetServerAttribute, service, "Level", nil)))
                print(service:GetServerAttribute({}))
                print(service:InitializeServerAttributesForStudio({ Level = {} }))
                print(select(2, pcall(service.InitializeServerAttributesForStudio, service, { 1, 2 })))
                print(service:InitializeServerAttributesForStudio({}))
                print(service:GetServerAttribute("Level"))
                "#,
            );
            assert_eq!(
                out,
                [
                    "nil Server attribute 'Level' not found",
                    "false Server attribute 'Level' not found",
                    "true nil",
                    "true nil",
                    "false Value for attribute 'Level' must be a number",
                    "false Value for attribute 'Level' must be a number",
                    "true nil",
                    "25 nil",
                    "Argument 2 missing or nil",
                    "nil Server attribute '{}' not found",
                    "false Invalid type for server attribute: 'Level'",
                    "Unable to cast Array to Dictionary",
                    "true nil",
                    "nil Server attribute 'Level' not found",
                ]
            );
        }
    }

    #[test]
    fn server_attributes_are_isolated_between_sessions() {
        let first = runtime();
        let second = runtime();
        let out = run(
            &first,
            r#"
            local service = game:GetService("MatchmakingService")
            print(service:InitializeServerAttributesForStudio({ Level = "Basic" }))
            print(service:SetServerAttribute("Level", "Advanced"))
            print(service:GetServerAttribute("Level"))
            "#,
        );
        assert_eq!(out, vec!["true nil", "true nil", "Advanced nil"]);
        let out = run(
            &second,
            r#"
            local service = game:GetService("MatchmakingService")
            print(service:GetServerAttribute("Level"))
            "#,
        );
        assert_eq!(out, vec!["nil Server attribute 'Level' not found"]);
    }
}
