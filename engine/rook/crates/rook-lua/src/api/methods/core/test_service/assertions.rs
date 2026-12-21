use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use super::{RawMethod, caller_location, service_id, source_instance};
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;
use crate::types::enums::named_item;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TestService", "Check") => check,
        ("TestService", "Require") => require,
        ("TestService", "Warn") => warn,
        ("TestService", "Error") => error,
        ("TestService", "Fail") => fail,
        ("TestService", "Message") => message,
        ("TestService", "Checkpoint") => checkpoint,
        ("TestService", "Done") => done,
        _ => return None,
    })
}

struct Origin {
    source: Option<String>,
    script: Option<InstanceId>,
    line: i32,
}

fn bool_arg(a: &Args, i: usize) -> ApiResult<bool> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        _ => a.bool_or(i, false),
    }
}

fn int_arg(a: &Args, i: usize) -> ApiResult<Option<i32>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Integer(n) => Ok(Some(*n as i32)),
        LuaValue::Number(n) => Ok(Some(*n as i32)),
        _ => Err(a.cast_error(i, "int")),
    }
}

fn origin(lua: &Lua, a: &Args, source_index: usize) -> ApiResult<Origin> {
    let explicit_line = int_arg(a, source_index + 1)?.unwrap_or(0);
    if let Some(id) = a.opt_instance(source_index)? {
        let full = with_world(lua, |world| world.dom.full_name(id));
        return Ok(Origin {
            source: Some(crate::runtime::world::short_source(
                &full,
                explicit_line.max(0) as usize,
            )),
            script: Some(id),
            line: explicit_line,
        });
    }
    let (source, line) = caller_location(lua);
    let line = if explicit_line == 0 {
        line
    } else {
        explicit_line
    };
    Ok(Origin {
        source: source
            .as_deref()
            .map(|raw| crate::runtime::world::short_source(raw, line.max(0) as usize)),
        script: source.as_deref().and_then(|raw| source_instance(lua, raw)),
        line,
    })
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
    let Some(id) = service_id(lua) else {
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

fn script_value(lua: &Lua, script: Option<InstanceId>) -> LuaValue {
    script
        .and_then(|id| push_instance(lua, id).ok())
        .map_or(LuaValue::Nil, LuaValue::UserData)
}

fn collect(lua: &Lua, event: &'static str, args: &[LuaValue]) {
    if let Some(id) = service_id(lua) {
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

fn check(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = bool_arg(a, 0)?;
    let description = a.string(1)?;
    let origin = origin(lua, a, 2)?;
    if !condition {
        report(
            lua,
            &origin,
            MessageType::Error,
            &format!("TestService: {description}"),
        );
        count(lua, "ErrorCount")?;
    }
    conditional(lua, &origin, condition, &description);
    Outcome::ret(lua, ())
}

fn require(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = bool_arg(a, 0)?;
    let description = a.string(1)?;
    let origin = origin(lua, a, 2)?;
    conditional(lua, &origin, condition, &description);
    if !condition {
        report(
            lua,
            &origin,
            MessageType::Error,
            &format!("TestService: {description}"),
        );
        count(lua, "ErrorCount")?;
        return Err(ScriptError(description));
    }
    Outcome::ret(lua, ())
}

fn warn(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = bool_arg(a, 0)?;
    let description = a.string(1)?;
    let origin = origin(lua, a, 2)?;
    if condition {
        report(lua, &origin, MessageType::Output, &description);
    } else {
        report(
            lua,
            &origin,
            MessageType::Warning,
            &format!("Warning: {description}"),
        );
        count(lua, "WarnCount")?;
    }
    conditional(lua, &origin, condition, &description);
    Outcome::ret(lua, ())
}

fn error(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = a.string(0)?;
    let origin = origin(lua, a, 1)?;
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {description}"),
    );
    count(lua, "ErrorCount")?;
    complete(lua, &origin, &description);
    Outcome::ret(lua, ())
}

fn fail(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = a.string(0)?;
    let origin = origin(lua, a, 1)?;
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {description}"),
    );
    count(lua, "ErrorCount")?;
    Outcome::ret(lua, ())
}

fn message(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let origin = origin(lua, a, 1)?;
    report(lua, &origin, MessageType::Output, &text);
    Outcome::ret(lua, ())
}

fn checkpoint(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let origin = origin(lua, a, 1)?;
    report(lua, &origin, MessageType::Output, &text);
    Outcome::ret(lua, ())
}

fn done(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let (source, line) = caller_location(lua);
    let origin = Origin {
        source: source
            .as_deref()
            .map(|raw| crate::runtime::world::short_source(raw, line.max(0) as usize)),
        script: source.as_deref().and_then(|raw| source_instance(lua, raw)),
        line,
    };
    complete(lua, &origin, "");
    Outcome::ret(lua, ())
}

#[cfg(test)]
mod tests {
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use crate::runtime::world::MessageType;

    fn run(source: &str) -> Vec<String> {
        run_frames(source, 0)
    }

    fn run_frames(source: &str, frames: usize) -> Vec<String> {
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
        for _ in 0..frames {
            rt.world_mut().scheduler.begin_frame();
            rt.resume_due(Queue::Task);
        }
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
    fn legacy_assertions_report_counters_and_collection_events() {
        let out = run(r#"
            local ts = game:GetService("TestService")
            local log = game:GetService("LogService")
            local events = {}
            local connections = {
                log.MessageOut:Connect(function(text, level)
                    table.insert(events, "log " .. text .. " " .. level.Name)
                end),
                ts.ServerCollectResult:Connect(function(text, source, line)
                    table.insert(events, "result [" .. text .. "] " .. tostring(source == script) .. " " .. tostring(line > 0))
                end),
                ts.ServerCollectConditionalResult:Connect(function(condition, text, source, line)
                    table.insert(events, "conditional " .. tostring(condition) .. " " .. text .. " " .. tostring(source == script) .. " " .. tostring(line > 0))
                end),
            }
            print(ts.ErrorCount, ts.WarnCount, ts.TestCount)
            ts:Check(true, "passes")
            ts:Check(false, "fails")
            ts:Warn(true, "shown")
            ts:Warn(false, "warned")
            ts:Error("errored")
            ts:Fail("failed")
            ts:Message("message")
            ts:Checkpoint("checkpoint")
            ts:Done()
            for _, connection in connections do connection:Disconnect() end
            print(ts.ErrorCount, ts.WarnCount, ts.TestCount)
            for _, event in events do print(event) end
            "#);
        assert_eq!(
            out,
            [
                "0 0 0",
                "ERR TestService: fails",
                "shown",
                "WARN Warning: warned",
                "ERR TestService: errored",
                "ERR TestService: failed",
                "message",
                "checkpoint",
                "3 1 0",
                "log 0 0 0 MessageOutput",
                "conditional true passes true true",
                "log TestService: fails MessageError",
                "conditional false fails true true",
                "log shown MessageOutput",
                "conditional true shown true true",
                "log Warning: warned MessageWarning",
                "conditional false warned true true",
                "log TestService: errored MessageError",
                "result [errored] true true",
                "log TestService: failed MessageError",
                "log message MessageOutput",
                "log checkpoint MessageOutput",
                "result [] true true",
            ]
        );
    }

    #[test]
    fn explicit_source_and_line_replace_the_caller() {
        let out = run(r#"
            local ts = game:GetService("TestService")
            local part = Instance.new("Part")
            part.Name = "Marker"
            part.Parent = workspace
            local seen = {}
            ts.ServerCollectConditionalResult:Connect(function(condition, text, source, line)
                table.insert(seen, tostring(condition) .. " " .. text .. " " .. tostring(source == part) .. " " .. line)
            end)
            ts:Check(false, "explicit", part, 42)
            ts:Check(true, "default line", part)
            for _, item in seen do print(item) end
            "#);
        assert_eq!(
            out,
            [
                "ERR TestService: explicit",
                "false explicit true 42",
                "true default line true 0",
            ]
        );
    }

    #[test]
    fn arguments_follow_the_declaration_and_leave_counters_alone() {
        let out = run(r#"
            local ts = game:GetService("TestService")
            local function attempt(name, ...)
                local ok, err = pcall(ts[name], ts, ...)
                print(name, ok, tostring(err))
            end
            attempt("Check")
            attempt("Check", true)
            attempt("Check", 1, "text")
            attempt("Warn", true, {})
            attempt("Error")
            attempt("Fail")
            attempt("Message")
            attempt("Checkpoint")
            print(ts.ErrorCount, ts.WarnCount)
            "#);
        assert_eq!(
            out,
            [
                "Check false Argument 1 missing or nil",
                "Check false Argument 2 missing or nil",
                "Check false Unable to cast double to bool",
                "Warn false invalid argument #2 to 'Warn' (string expected, got table)",
                "Error false Argument 1 missing or nil",
                "Fail false Argument 1 missing or nil",
                "Message false Argument 1 missing or nil",
                "Checkpoint false Argument 1 missing or nil",
                "0 0",
            ]
        );
    }

    #[test]
    fn counters_are_read_only_from_scripts() {
        let out = run(r#"
            local ts = game:GetService("TestService")
            for _, name in { "ErrorCount", "WarnCount", "TestCount" } do
                local ok, err = pcall(function() ts[name] = 5 end)
                print(name, ok, tostring(err))
            end
            print(ts.ErrorCount, ts.WarnCount, ts.TestCount)
            "#);
        assert_eq!(
            out,
            [
                "ErrorCount false Unable to assign property ErrorCount. Property is read only",
                "WarnCount false Unable to assign property WarnCount. Property is read only",
                "TestCount false Unable to assign property TestCount. Property is read only",
                "0 0 0",
            ]
        );
    }

    #[test]
    fn require_records_then_stops_only_when_the_condition_is_false() {
        let out = run(r#"
            local ts = game:GetService("TestService")
            local events = {}
            ts.ServerCollectConditionalResult:Connect(function(condition, text)
                table.insert(events, tostring(condition) .. " " .. text)
            end)
            print(ts.ErrorCount)
            print(pcall(ts.Require, ts, true, "kept"))
            print(pcall(ts.Require, ts, false, "stopped"))
            print(ts.ErrorCount)
            for _, event in events do print(event) end
            "#);
        assert_eq!(
            out,
            [
                "0",
                "true",
                "ERR TestService: stopped",
                "false stopped",
                "1",
                "true kept",
                "false stopped",
            ]
        );
    }

    #[test]
    fn registry_changes_coalesce_and_track_the_test_count() {
        let out = run_frames(
            r#"
            local ts = game:GetService("TestService")
            local changes = 0
            ts.TestRegistryChanged:Connect(function() changes += 1 end)
            ts:RegisterTest("a", function() end)
            ts:RegisterSuite("S")
            print(changes, ts.TestCount)
            task.wait()
            print(changes, ts.TestCount)
            ts:ResetTestRegistry()
            task.wait()
            print(changes, ts.TestCount)
            "#,
            4,
        );
        assert_eq!(out, ["0 1", "1 1", "2 0"]);
    }
}
