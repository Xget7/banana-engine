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
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

const CLIENT_DENIED: &str = "InvalidClientAccess: MatchmakingService must be called from server.";
const MAX_NAME_CHARS: usize = 50;
const MAX_VALUE_CHARS: usize = 50;
const STUDIO_ONLY: &str = "InitializeServerAttributesForStudio is only available in Studio.";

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

fn ensure_server(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |world| world.is_client) {
        Err(ScriptError(CLIENT_DENIED.into()))
    } else {
        Ok(())
    }
}

fn name_too_long(name: &str) -> bool {
    name.chars().count() > MAX_NAME_CHARS
}

fn get_server_attribute(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = a.string(0)?;
    if name_too_long(&name) {
        return Outcome::ret(
            lua,
            (
                LuaValue::Nil,
                format!("Server attribute name is limited to {MAX_NAME_CHARS} characters."),
            ),
        );
    }
    let value = state(lua)?.0.borrow().attributes.get(&name).cloned();
    match value {
        Some(value) => Outcome::ret(lua, (to_lua(lua, &value, None)?, LuaValue::Nil)),
        None => Outcome::ret(
            lua,
            (
                LuaValue::Nil,
                format!("Server attribute \"{name}\" is not set."),
            ),
        ),
    }
}

fn set_server_attribute(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let name = a.string(0)?;
    if a.len() < 2 {
        return Err(a.missing(1));
    }
    if name_too_long(&name) {
        return Outcome::ret(
            lua,
            (
                false,
                format!("Server attribute name is limited to {MAX_NAME_CHARS} characters."),
            ),
        );
    }
    let value = match attribute_value(a.get(1)) {
        Ok(value) => value,
        Err(error) => return Outcome::ret(lua, (false, error.0)),
    };
    if let Some(Value::String(text)) = &value
        && text.chars().count() > MAX_VALUE_CHARS
    {
        return Outcome::ret(
            lua,
            (
                false,
                format!("Server attribute value is limited to {MAX_VALUE_CHARS} characters."),
            ),
        );
    }
    let handle = state(lua)?;
    let mut state = handle.0.borrow_mut();
    match value {
        Some(value) => {
            state.attributes.insert(name, value);
        }
        None => {
            state.attributes.remove(&name);
        }
    }
    Outcome::ret(lua, true)
}

fn initialize_for_studio(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua)?;
    let LuaValue::Table(server_attributes) = a.get(0) else {
        return Err(a.cast_error(0, "Dictionary"));
    };
    for pair in server_attributes.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(name) = key else {
            return Outcome::ret(lua, (false, "Server attribute names must be strings."));
        };
        if name_too_long(&name.to_string_lossy()) {
            return Outcome::ret(
                lua,
                (
                    false,
                    format!("Server attribute name is limited to {MAX_NAME_CHARS} characters."),
                ),
            );
        }
        if let Err(error) = attribute_value(&value) {
            return Outcome::ret(lua, (false, error.0));
        }
    }
    Outcome::ret(lua, (false, STUDIO_ONLY))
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

    #[track_caller]
    fn expect(source: &str, lines: &[&str]) {
        let rt = runtime();
        let out = run(&rt, source);
        assert_eq!(out, lines, "\nsource:\n{source}");
    }

    #[test]
    fn server_attributes_round_trip_and_copy_values() {
        expect(
            r#"
            local service = game:GetService("MatchmakingService")
            print("class", service.ClassName)
            local value, message = service:GetServerAttribute("Level")
            print("missing", value, type(message))
            print("set", service:SetServerAttribute("Level", "Advanced"))
            local got, errorMessage = service:GetServerAttribute("Level")
            print("get", got, errorMessage)
            print("set_number", service:SetServerAttribute("Elo", 123.456))
            print("get_number", service:GetServerAttribute("Elo"))
            print("set_bool", service:SetServerAttribute("TrainingMode", true))
            print("get_bool", service:GetServerAttribute("TrainingMode"))
            print("set_vector", service:SetServerAttribute("Origin", Vector3.new(1, 2, 3)))
            local origin = service:GetServerAttribute("Origin")
            print("get_vector", origin.X, origin.Y, origin.Z)
            print("set_enum", service:SetServerAttribute("Mode", Enum.Material.Wood))
            print("get_enum", service:GetServerAttribute("Mode"))
            print("overwrite", service:SetServerAttribute("Level", "Expert"))
            print("overwritten", service:GetServerAttribute("Level"))
            print("remove", service:SetServerAttribute("Level", nil))
            local removed, removedMessage = service:GetServerAttribute("Level")
            print("removed", removed, type(removedMessage))
            "#,
            &[
                "class MatchmakingService",
                "missing nil string",
                "set true",
                "get Advanced nil",
                "set_number true",
                "get_number 123.456 nil",
                "set_bool true",
                "get_bool true nil",
                "set_vector true",
                "get_vector 1 2 3",
                "set_enum true",
                "get_enum Enum.Material.Wood nil",
                "overwrite true",
                "overwritten Expert nil",
                "remove true",
                "removed nil string",
            ],
        );
    }

    #[test]
    fn server_attributes_reject_invalid_input() {
        expect(
            r#"
            local service = game:GetService("MatchmakingService")
            local function check(label, call)
                local ok, err = pcall(call)
                print(label, ok, tostring(err))
            end
            check("get_missing", function() service:GetServerAttribute() end)
            check("get_wrong", function() service:GetServerAttribute({}) end)
            check("set_missing_name", function() service:SetServerAttribute() end)
            check("set_missing_value", function() service:SetServerAttribute("k") end)
            check("set_unsupported", function()
                local ok, err = service:SetServerAttribute("k", function() end)
                print("set_unsupported_result", ok, err)
            end)
            check("set_table", function()
                local ok, err = service:SetServerAttribute("k", { 1 })
                print("set_table_result", ok, err)
            end)
            check("set_instance", function()
                local ok, err = service:SetServerAttribute("k", workspace)
                print("set_instance_result", ok, err)
            end)
            local longName = string.rep("n", 51)
            local v, e = service:GetServerAttribute(longName)
            print("get_long", v, e)
            local ok, err = service:SetServerAttribute(longName, 1)
            print("set_long", ok, err)
            local ok2, err2 = service:SetServerAttribute("k", string.rep("v", 51))
            print("set_long_value", ok2, err2)
            print("set_max_value", service:SetServerAttribute("k", string.rep("v", 50)))
            check("init_wrong", function() service:InitializeServerAttributesForStudio("x") end)
            check("init_array", function() service:InitializeServerAttributesForStudio({ [1] = true }) end)
            local ok3, err3 = service:InitializeServerAttributesForStudio({ [true] = true })
            print("init_bad_key", ok3, err3)
            local ok4, err4 = service:InitializeServerAttributesForStudio({ Level = function() end })
            print("init_bad_value", ok4, err4)
            local ok5, err5 = service:InitializeServerAttributesForStudio({ Level = "Advanced", Elo = 123.456 })
            print("init_outside_studio", ok5, err5)
            local level, levelError = service:GetServerAttribute("Level")
            print("init_had_no_effect", level, type(levelError))
            "#,
            &[
                "get_missing false Argument 1 missing or nil",
                "get_wrong true nil",
                "set_missing_name false Argument 1 missing or nil",
                "set_missing_value false Argument 2 missing or nil",
                "set_unsupported_result false function is not a supported attribute type",
                "set_unsupported true nil",
                "set_table_result false table is not a supported attribute type",
                "set_table true nil",
                "set_instance_result false Instance is not a supported attribute type",
                "set_instance true nil",
                "get_long nil Server attribute name is limited to 50 characters.",
                "set_long false Server attribute name is limited to 50 characters.",
                "set_long_value false Server attribute value is limited to 50 characters.",
                "set_max_value true",
                "init_wrong false Unable to cast string to Dictionary",
                "init_array false Unable to cast Array to Dictionary",
                "init_bad_key false Server attribute names must be strings.",
                "init_bad_value false function is not a supported attribute type",
                "init_outside_studio false InitializeServerAttributesForStudio is only available in Studio.",
                "init_had_no_effect nil string",
            ],
        );
    }

    #[test]
    fn server_attributes_are_isolated_between_sessions() {
        let first = runtime();
        let second = runtime();
        let out = run(
            &first,
            r#"
            local service = game:GetService("MatchmakingService")
            print(service:SetServerAttribute("Level", "Advanced"))
            print(service:GetServerAttribute("Level"))
            "#,
        );
        assert_eq!(out, vec!["true", "Advanced nil"]);
        let out = run(
            &second,
            r#"
            local service = game:GetService("MatchmakingService")
            print(service:GetServerAttribute("Level"))
            "#,
        );
        assert_eq!(out, vec!["nil Server attribute \"Level\" is not set."]);
    }

    #[test]
    fn server_attributes_deny_client_calls() {
        let rt = runtime();
        rt.world_mut().is_client = true;
        let out = run(
            &rt,
            r#"
            local service = game:GetService("MatchmakingService")
            local calls = {
                function() service:GetServerAttribute("Level") end,
                function() service:SetServerAttribute("Level", "Advanced") end,
                function() service:InitializeServerAttributesForStudio({ Level = "Advanced" }) end,
            }
            for _, call in calls do
                local ok, err = pcall(call)
                print(ok, tostring(err))
            end
            "#,
        );
        assert_eq!(
            out,
            vec!["false InvalidClientAccess: MatchmakingService must be called from server."; 3]
        );
    }
}
