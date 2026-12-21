use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;
use crate::types::enums::named_item;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("FunctionalTest", "Pass" | "Passed") => passed,
        ("FunctionalTest", "Failed") => failed,
        ("FunctionalTest", "Error") => error,
        ("FunctionalTest", "Warn") => warn,
        _ => return None,
    })
}

struct Origin {
    source: Option<String>,
    script: Option<InstanceId>,
    line: i32,
}

fn origin(lua: &Lua) -> Origin {
    for level in 1..10 {
        let Some(frame) = lua.inspect_stack(level, |debug| {
            (
                debug.source().short_src.map(std::borrow::Cow::into_owned),
                debug.current_line(),
            )
        }) else {
            break;
        };
        let (Some(raw), Some(line)) = frame else {
            continue;
        };
        if raw.starts_with('[') {
            continue;
        }
        return Origin {
            source: Some(crate::runtime::world::short_source(&raw, line)),
            script: instance_at(lua, &raw),
            line: line as i32,
        };
    }
    Origin {
        source: None,
        script: None,
        line: 0,
    }
}

fn instance_at(lua: &Lua, source: &str) -> Option<InstanceId> {
    let path = source.strip_prefix('@').unwrap_or(source);
    if path.starts_with('=') || path.starts_with('[') {
        return None;
    }
    with_world(lua, |world| {
        let mut current = world.dom.root();
        for name in path.split('.') {
            current = world.dom.find_first_child(current, name, false)?;
        }
        Some(current)
    })
}

fn script_value(lua: &Lua, script: Option<InstanceId>) -> LuaValue {
    script
        .and_then(|id| crate::api::instance::push_instance(lua, id).ok())
        .map_or(LuaValue::Nil, LuaValue::UserData)
}

fn emit(lua: &Lua, kind: MessageType, text: &str) {
    let Some(id) = with_world(lua, |world| world.dom.find_service("LogService")) else {
        return;
    };
    let name = match kind {
        MessageType::Output => "MessageOutput",
        MessageType::Info => "MessageInfo",
        MessageType::Warning => "MessageWarning",
        MessageType::Error => "MessageError",
    };
    let (Ok(message), Ok(level)) = (
        lua.create_string(text),
        named_item(lua, "MessageType", name),
    ) else {
        return;
    };
    fire(
        lua,
        &SignalKey::event(id, "MessageOut"),
        &[LuaValue::String(message), level, LuaValue::Nil],
    );
}

fn report(lua: &Lua, origin: &Origin, kind: MessageType, text: &str) {
    with_world(lua, |world| {
        world.push_log_from(kind, text.to_owned(), origin.source.clone());
    });
    emit(lua, kind, text);
}

fn count(lua: &Lua, property: &str) -> ApiResult<()> {
    let Some(id) = with_world(lua, |world| world.dom.find_service("TestService")) else {
        return Ok(());
    };
    with_world(lua, |world| {
        let next = world.dom.number_property(id, property).unwrap_or(0.0) as i32 + 1;
        world
            .dom
            .set_property_by_name(id, property, Value::Int32(next))
    })
    .map_err(ScriptError::from)
}

fn collect(lua: &Lua, event: &'static str, args: &[LuaValue]) {
    if let Some(id) = with_world(lua, |world| world.dom.find_service("TestService")) {
        fire(lua, &SignalKey::event(id, event), args);
    }
}

fn complete(lua: &Lua, origin: &Origin, text: &str) {
    let Ok(message) = lua.create_string(text) else {
        return;
    };
    collect(
        lua,
        "ServerCollectResult",
        &[
            LuaValue::String(message),
            script_value(lua, origin.script),
            LuaValue::Number(f64::from(origin.line)),
        ],
    );
}

fn conditional(lua: &Lua, origin: &Origin, condition: bool, text: &str) {
    let Ok(message) = lua.create_string(text) else {
        return;
    };
    collect(
        lua,
        "ServerCollectConditionalResult",
        &[
            LuaValue::Boolean(condition),
            LuaValue::String(message),
            script_value(lua, origin.script),
            LuaValue::Number(f64::from(origin.line)),
        ],
    );
}

fn passed(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = a.opt_string(0)?.unwrap_or_default();
    let origin = origin(lua);
    complete(lua, &origin, &message);
    Outcome::ret(lua, ())
}

fn failed(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = a.opt_string(0)?.unwrap_or_default();
    let origin = origin(lua);
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {message}"),
    );
    count(lua, "ErrorCount")?;
    Outcome::ret(lua, ())
}

fn error(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = a.opt_string(0)?.unwrap_or_default();
    let origin = origin(lua);
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {message}"),
    );
    count(lua, "ErrorCount")?;
    complete(lua, &origin, &message);
    Outcome::ret(lua, ())
}

fn warn(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = a.opt_string(0)?.unwrap_or_default();
    let origin = origin(lua);
    report(
        lua,
        &origin,
        MessageType::Warning,
        &format!("Warning: {message}"),
    );
    count(lua, "WarnCount")?;
    conditional(lua, &origin, false, &message);
    Outcome::ret(lua, ())
}

#[cfg(test)]
mod tests {
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::Clock;
    use crate::runtime::world::MessageType;

    fn run(source: &str) -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let workspace = rt.world().dom.find_service("Workspace").unwrap();
        let script = rt.world_mut().dom.create_by_name("Script").unwrap();
        rt.world_mut()
            .dom
            .set_name(script, "Script".into())
            .unwrap();
        rt.world_mut()
            .dom
            .set_parent(script, Some(workspace))
            .unwrap();
        rt.run_source("Workspace.Script", source, Some(script))
            .unwrap();
        rt.take_log()
            .into_iter()
            .map(|entry| match entry.kind {
                MessageType::Error => format!("ERR {}", entry.message),
                MessageType::Warning => format!("WARN {}", entry.message),
                _ => entry.message,
            })
            .collect()
    }

    #[test]
    fn each_result_kind_reports_its_observable_effects() {
        let out = run(r#"
            local ft = Instance.new("FunctionalTest")
            local ts = game:GetService("TestService")
            local log = game:GetService("LogService")
            local events = {}
            local connections = {
                log.MessageOut:Connect(function(text, level)
                    table.insert(events, "log " .. text .. " " .. level.Name)
                end),
                ts.ServerCollectResult:Connect(function(text, source, line)
                    table.insert(events, "result " .. text .. " " .. tostring(source == script) .. " " .. tostring(line > 0))
                end),
                ts.ServerCollectConditionalResult:Connect(function(condition, text, source, line)
                    table.insert(events, "conditional " .. tostring(condition) .. " " .. text .. " " .. tostring(source == script) .. " " .. tostring(line > 0))
                end),
            }
            print(ft.ClassName, ts.ErrorCount, ts.WarnCount)
            local returned = ft:Passed("passed one")
            ft:Pass("pass two")
            ft:Failed("failed one")
            ft:Error("error one")
            ft:Warn("warn one")
            for _, connection in connections do connection:Disconnect() end
            print(returned)
            print(ts.ErrorCount, ts.WarnCount)
            for _, event in events do print(event) end
            "#);
        assert_eq!(
            out,
            [
                "FunctionalTest 0 0",
                "ERR TestService: failed one",
                "ERR TestService: error one",
                "WARN Warning: warn one",
                "nil",
                "2 1",
                "log FunctionalTest 0 0 MessageOutput",
                "result passed one true true",
                "result pass two true true",
                "log TestService: failed one MessageError",
                "log TestService: error one MessageError",
                "result error one true true",
                "log Warning: warn one MessageWarning",
                "conditional false warn one true true",
            ]
        );
    }

    #[test]
    fn arguments_default_and_errors_follow_the_declaration() {
        let out = run(r#"
            local ft = Instance.new("FunctionalTest")
            local ts = game:GetService("TestService")
            local results = {}
            ts.ServerCollectResult:Connect(function(text)
                table.insert(results, text)
            end)
            ft:Passed()
            ft:Passed(42)
            ft:Passed(nil)
            print(table.concat(results, ","))
            local ok, err = pcall(ft.Failed, ft, {})
            print(ok, tostring(err):find("invalid argument #1 to 'Failed'") ~= nil)
            print(ts.ErrorCount)
            ft:Failed("again")
            print(ts.ErrorCount)
            "#);
        assert_eq!(
            out,
            [",42,", "false true", "0", "ERR TestService: again", "1"]
        );
    }

    #[test]
    fn results_are_independent_of_the_instance_lifecycle() {
        let out = run(r#"
            local ft = Instance.new("FunctionalTest")
            local ts = game:GetService("TestService")
            local results = {}
            ts.ServerCollectResult:Connect(function(text)
                table.insert(results, text)
            end)
            ft.Description = "a functional test"
            ft:Passed("unparented")
            ft.Parent = workspace
            ft:Passed("parented")
            ft.Parent = nil
            ft:Passed("removed")
            print(ft.Description)
            print(table.concat(results, ","))
            "#);
        assert_eq!(out, ["a functional test", "unparented,parented,removed"]);
    }
}
