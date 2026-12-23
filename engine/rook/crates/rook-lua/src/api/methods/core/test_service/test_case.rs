//! `TestCase:Assert`, `AssertLegacy`, `RequireLegacy`, `Message` and `EndTest`.
//!
//! The pinned dump puts all five behind the `InternalTest` capability, so game
//! scripts are refused and only compiled Roblox code reaches them. Local
//! Creator Hub documents none of them. Their behavior here is Inference from
//! the sibling assertions:
//! `Assert` is the bool form of `Check` (it records a `TestFailure` and keeps
//! going), while `AssertLegacy` and `RequireLegacy` are the older reporting
//! path: they fire `TestService.ServerCollectConditionalResult`, count an
//! `ErrorCount` and stop the callback. `Message` is the test-scoped form of
//! `TestService:Message`, and `EndTest` stops the callback without a failure.

use crate::api::methods::create_instance;
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use super::{
    END_TEST, MAX_FAILURES, StoredFailure, caller_location, service_id, set_prop, source_instance,
    state,
};
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TestCase", "Assert") => assert_value,
        ("TestCase", "AssertLegacy") => assert_legacy,
        ("TestCase", "RequireLegacy") => require_legacy,
        ("TestCase", "Message") => message,
        ("TestCase", "EndTest") => end_test,
        _ => return None,
    })
}

struct Origin {
    source: Option<InstanceId>,
    path: Option<String>,
    line: i32,
}

fn origin(lua: &Lua, a: &Args, source_index: usize) -> ApiResult<Origin> {
    let explicit_line = match a.get(source_index + 1) {
        LuaValue::Nil => None,
        LuaValue::Integer(n) => Some(*n as i32),
        LuaValue::Number(n) => Some(*n as i32),
        _ => return Err(a.cast_error(source_index + 1, "int")),
    };
    if let Some(id) = a.opt_instance(source_index)? {
        let line = explicit_line.unwrap_or(0);
        let full = with_world(lua, |world| world.dom.full_name(id));
        return Ok(Origin {
            source: Some(id),
            path: Some(crate::runtime::world::short_source(
                &full,
                line.max(0) as usize,
            )),
            line,
        });
    }
    let (source, line) = caller_location(lua);
    let line = explicit_line.unwrap_or(line);
    Ok(Origin {
        source: source.as_deref().and_then(|raw| source_instance(lua, raw)),
        path: source
            .as_deref()
            .map(|raw| crate::runtime::world::short_source(raw, line.max(0) as usize)),
        line,
    })
}

/// The running test this instance belongs to, if any.
fn current_test(lua: &Lua, this: InstanceId) -> ApiResult<bool> {
    let handle = state(lua)?;
    let current = handle
        .0
        .borrow()
        .current
        .as_ref()
        .is_some_and(|c| c.instance == this);
    Ok(current)
}

fn assert_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = a.required_bool(0)?;
    let message = a
        .opt_string(1)?
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "Assertion failed".to_owned());
    let origin = origin(lua, a, 2)?;
    let handle = state(lua)?;
    let record = {
        let mut state = handle.0.borrow_mut();
        let Some(current) = state.current.as_mut() else {
            return Outcome::ret(lua, ());
        };
        if current.instance != this {
            return Outcome::ret(lua, ());
        }
        if condition {
            current.passed += 1;
            false
        } else {
            current.failed += 1;
            current.failures.len() < MAX_FAILURES
        }
    };
    if record {
        let failure = create_instance(lua, "TestFailure", "TestFailure")?;
        set_prop(lua, failure, "Message", Value::String(message))?;
        set_prop(lua, failure, "Matcher", Value::String("equal".to_owned()))?;
        set_prop(lua, failure, "Line", Value::Int32(origin.line))?;
        set_prop(lua, failure, "StackTrace", Value::String(String::new()))?;
        let actual = lua.create_registry_value(LuaValue::Boolean(condition))?;
        let expected = lua.create_registry_value(LuaValue::Boolean(true))?;
        let mut state = handle.0.borrow_mut();
        if let Some(current) = state.current.as_mut() {
            current.failures.push(failure);
            state.failures.insert(
                failure,
                StoredFailure {
                    actual: Some(actual),
                    expected: Some(expected),
                    source: origin.source,
                },
            );
        }
    }
    Outcome::ret(lua, ())
}

fn assert_legacy(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = a.required_bool(0)?;
    let message = a.opt_string(1)?.unwrap_or_default();
    let origin = origin(lua, a, 2)?;
    if !current_test(lua, this)? {
        return Outcome::ret(lua, ());
    }
    conditional(lua, &origin, condition, &message);
    if condition {
        return Outcome::ret(lua, ());
    }
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {message}"),
    );
    count_error(lua)?;
    Err(ScriptError(message))
}

fn require_legacy(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let condition = a.required_bool(0)?;
    let message = a.opt_string(1)?.unwrap_or_default();
    let origin = origin(lua, a, 2)?;
    if !current_test(lua, this)? {
        return Outcome::ret(lua, ());
    }
    conditional(lua, &origin, condition, &message);
    if condition {
        return Outcome::ret(lua, ());
    }
    report(
        lua,
        &origin,
        MessageType::Error,
        &format!("TestService: {message}"),
    );
    count_error(lua)?;
    if let Some(current) = state(lua)?.0.borrow_mut().current.as_mut() {
        current.require_stopped = true;
    }
    Err(ScriptError(message))
}

fn message(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let origin = origin(lua, a, 1)?;
    if !current_test(lua, this)? {
        return Outcome::ret(lua, ());
    }
    report(lua, &origin, MessageType::Output, &text);
    Outcome::ret(lua, ())
}

fn end_test(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.opt_string(0)?.unwrap_or_default();
    let origin = origin(lua, a, 1)?;
    if !current_test(lua, this)? {
        return Outcome::ret(lua, ());
    }
    if !text.is_empty() {
        report(lua, &origin, MessageType::Output, &text);
    }
    Err(ScriptError(END_TEST.to_owned()))
}

fn script_value(lua: &Lua, source: Option<InstanceId>) -> LuaValue {
    source
        .and_then(|id| push_instance(lua, id).ok())
        .map_or(LuaValue::Nil, LuaValue::UserData)
}

fn conditional(lua: &Lua, origin: &Origin, condition: bool, message: &str) {
    let Some(id) = service_id(lua) else { return };
    let Ok(message) = lua.create_string(message) else {
        return;
    };
    fire(
        lua,
        &SignalKey::event(id, "ServerCollectConditionalResult"),
        &[
            LuaValue::Boolean(condition),
            LuaValue::String(message),
            script_value(lua, origin.source),
            LuaValue::Number(f64::from(origin.line)),
        ],
    );
}

fn report(lua: &Lua, origin: &Origin, kind: MessageType, message: &str) {
    with_world(lua, |world| {
        world.push_log_from(kind, message.to_owned(), origin.path.clone());
    });
}

fn count_error(lua: &Lua) -> ApiResult<()> {
    let Some(id) = service_id(lua) else {
        return Ok(());
    };
    with_world(lua, |world| {
        let next = world.dom.number_property(id, "ErrorCount").unwrap_or(0.0) as i32 + 1;
        world
            .dom
            .set_property_by_name(id, "ErrorCount", Value::Int32(next))
    })
    .map_err(ScriptError::from)
}

#[cfg(test)]
mod tests {
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::{Clock, Queue};
    use crate::runtime::world::{Compiled, MessageType};

    fn run(source: &str, frames: usize) -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let script = rt.world_mut().dom.create_by_name("Script").unwrap();
        let code = mlua::chunk::Compiler::new().compile(source).unwrap();
        let core = Compiled {
            code: code.into(),
            core: true,
        };
        rt.world_mut().bytecode.insert(script, core);
        assert!(rt.run_script(script));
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
            .map(|line| match line.rfind(" in ") {
                Some(at) if line.ends_with("ms") => format!("{} in Xms", &line[..at]),
                _ => line,
            })
            .collect()
    }

    #[test]
    fn assert_and_assert_legacy_are_reachable_and_validate_arguments() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            ts:RegisterTest("args", function(test)
                print(typeof(test.Assert), typeof(test.AssertLegacy))
                print(test:Assert(true) == nil, test:AssertLegacy(true) == nil)
                local function attempt(name, ...)
                    local ok, err = pcall(test[name], test, ...)
                    print(name, ok, tostring(err))
                end
                attempt("Assert")
                attempt("Assert", 1)
                attempt("Assert", true, {})
                attempt("Assert", true, "m", "not an instance")
                attempt("Assert", true, "m", nil, {})
                attempt("AssertLegacy")
                attempt("AssertLegacy", 1)
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "function function",
                "true true",
                "Assert false Argument 1 missing or nil",
                "Assert true nil",
                "Assert true nil",
                "Assert false Unable to cast value to Object",
                "Assert false Unable to cast Array to int",
                "AssertLegacy false Argument 1 missing or nil",
                "AssertLegacy true nil",
                "1 passed, 0 failed, 0 skipped (1 total) in Xms",
                "Pass 3 0 true",
            ]
        );
    }

    #[test]
    fn assert_records_failures_without_stopping_the_test() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            ts:RegisterTest("values", function(test)
                test:Assert(true)
                test:Assert(false, "boom")
                print("after")
                test:Check(1, 1)
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            for _, f in r:GetFailures() do
                print(f.Message, f.Matcher, f:GetActual(), f:GetExpected(), f.Line > 0)
            end
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "after",
                "0 passed, 1 failed, 0 skipped (1 total) in Xms",
                "Default/values: boom",
                "Fail 2 1 true",
                "boom equal false true true",
            ]
        );
    }

    #[test]
    fn assert_uses_the_explicit_source_and_line() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            ts:RegisterTest("origin", function(test)
                local part = Instance.new("Part")
                part.Name = "Marker"
                part.Parent = workspace
                test:Assert(false, "explicit", part, 42)
            end)
            local f = ts:RunTestsAsync():GetTests()[1]:GetFailures()[1]
            print(f.Line, f:GetSource() == workspace.Marker)
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "0 passed, 1 failed, 0 skipped (1 total) in Xms",
                "Default/origin: explicit",
                "42 true",
            ]
        );
    }

    #[test]
    fn assert_legacy_reports_counters_and_collection_events() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            local events = {}
            ts.ServerCollectConditionalResult:Connect(function(condition, text, source, line)
                table.insert(events, tostring(condition) .. " " .. text .. " " .. tostring(source) .. " " .. tostring(line > 0))
            end)
            print(ts.ErrorCount)
            ts:RegisterTest("legacy", function(test)
                test:AssertLegacy(true, "kept")
                local ok, err = pcall(function() test:AssertLegacy(false, "stopped") end)
                print(ok, err)
                test:AssertLegacy(false, "fatal", nil, 7)
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(ts.ErrorCount, r.UncaughtError)
            for _, event in events do print(event) end
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "0",
                "ERR TestService: stopped",
                "false stopped",
                "ERR TestService: fatal",
                "0 passed, 1 failed, 0 skipped (1 total) in Xms",
                "Default/legacy: fatal",
                "2 fatal",
                "true kept nil true",
                "false stopped nil true",
                "false fatal nil true",
            ]
        );
    }

    #[test]
    fn assert_and_assert_legacy_are_ignored_outside_the_running_test() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            local held
            ts:RegisterTest("holds", function(test) held = test end)
            ts:RunTestsAsync()
            print(pcall(function() held:Assert(true) end))
            print(pcall(function() held:AssertLegacy(false, "late") end))
            print(ts.ErrorCount)
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "1 passed, 0 failed, 0 skipped (1 total) in Xms",
                "true",
                "true",
                "0",
            ]
        );
    }

    #[test]
    fn message_writes_output_only_during_the_running_test() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            local held
            ts:RegisterTest("messages", function(test)
                held = test
                test:Message("hello")
                test:Message("explicit line", nil, 3)
                local function attempt(name, ...)
                    local ok, err = pcall(test[name], test, ...)
                    print(name, ok, tostring(err))
                end
                attempt("Message")
                attempt("Message", "x", "not an instance")
                attempt("Message", "x", nil, "not an int")
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            print(pcall(function() held:Message("late") end))
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "hello",
                "explicit line",
                "Message false Argument 1 missing or nil",
                "Message false Unable to cast value to Object",
                "Message false Unable to cast string to int",
                "1 passed, 0 failed, 0 skipped (1 total) in Xms",
                "Pass 0 0 true",
                "true",
            ]
        );
    }

    #[test]
    fn require_legacy_stops_as_a_controlled_failure() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            local events = {}
            ts.ServerCollectConditionalResult:Connect(function(condition, text, source, line)
                table.insert(events, tostring(condition) .. " " .. text .. " " .. tostring(source) .. " " .. tostring(line > 0))
            end)
            print(ts.ErrorCount)
            ts:RegisterTest("legacy", function(test)
                test:RequireLegacy(true, "kept")
                print("after true")
                test:RequireLegacy(false, "stopped", nil, 9)
                print("not reached")
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(ts.ErrorCount, r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            for _, event in events do print(event) end
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "0",
                "after true",
                "ERR TestService: stopped",
                "0 passed, 1 failed, 0 skipped (1 total) in Xms",
                "Default/legacy: ",
                "1 Fail 0 0 true",
                "true kept nil true",
                "false stopped nil true",
            ]
        );
    }

    #[test]
    fn end_test_stops_the_callback_without_a_failure() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            ts:RegisterTest("ends", function(test)
                test:Message("before")
                test:EndTest("done")
                print("not reached")
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(r.Status.Name, r.PassedChecks, r.FailedChecks, r.UncaughtError == "")
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "before",
                "done",
                "1 passed, 0 failed, 0 skipped (1 total) in Xms",
                "Pass 0 0 true",
            ]
        );
    }

    #[test]
    fn end_test_keeps_recorded_failures() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            ts:RegisterTest("ends after failure", function(test)
                test:Check(1, 2, "mismatch")
                test:EndTest()
                print("not reached")
            end)
            local r = ts:RunTestsAsync():GetTests()[1]
            print(r.Status.Name, r.FailedChecks, r.UncaughtError == "", r:GetFailures()[1].Message)
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "0 passed, 1 failed, 0 skipped (1 total) in Xms",
                "Default/ends after failure: mismatch",
                "Fail 1 true mismatch",
            ]
        );
    }

    #[test]
    fn legacy_and_end_methods_are_isolated_after_the_run() {
        let out = run(
            r#"
            local ts = game:GetService("TestService")
            local held
            ts:RegisterTest("first", function(test)
                held = test
                test:EndTest()
            end)
            ts:RegisterTest("second", function(test)
                test:Message("second runs")
            end)
            ts:RunTestsAsync()
            print(pcall(function() held:Message("late") end))
            print(pcall(function() held:EndTest() end))
            print(pcall(function() held:RequireLegacy(false, "late") end))
            print(ts.ErrorCount)
            "#,
            60,
        );
        assert_eq!(
            out,
            [
                "second runs",
                "2 passed, 0 failed, 0 skipped (2 total) in Xms",
                "true",
                "true",
                "true",
                "0",
            ]
        );
    }
}
