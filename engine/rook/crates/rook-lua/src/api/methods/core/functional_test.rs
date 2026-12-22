use mlua::{Lua, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_types::Value;
use rustc_hash::FxHashSet;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::log_history::EventContext;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::MessageType;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("FunctionalTest", "Pass" | "Passed") => passed,
        ("FunctionalTest", "Failed") => failed,
        ("FunctionalTest", "Error") => error,
        ("FunctionalTest", "Warn") => warn,
        _ => return None,
    })
}

#[derive(Debug, Default)]
pub(crate) struct FunctionalTests {
    cursor: u64,
    entered: FxHashSet<InstanceId>,
}

impl FunctionalTests {
    pub(crate) fn note_changes(&mut self, dom: &Dom) {
        let root = Some(&dom.root());
        for change in dom.journal().since(self.cursor) {
            if let Change::Reparented {
                subtree,
                old_ancestors,
                new_ancestors,
                ..
            } = change
                && (old_ancestors.last() == root || new_ancestors.last() == root)
            {
                self.entered
                    .extend((subtree.iter().copied()).filter(|&id| dom.is_a(id, "FunctionalTest")));
            }
        }
        self.cursor = dom.journal().end();
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.entered.remove(&id);
    }
}

fn message(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<String> {
    let message = a.opt_string(0)?.unwrap_or_default();
    let found = with_world(lua, |w| {
        w.note_functional_tests();
        w.functional_tests.entered.contains(&this) || w.dom.is_ancestor_of(w.dom.root(), this)
    });
    if found {
        Ok(message)
    } else {
        Err(ScriptError("Can't find TestService".into()))
    }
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

fn report(lua: &Lua, origin: &Origin, kind: MessageType, text: &str) {
    with_world(lua, |world| {
        world.push_log_from(kind, text.to_owned(), origin.source.clone());
        world
            .history
            .announce(kind, text.to_owned(), EventContext::Missing);
    });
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

fn passed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = message(lua, this, a)?;
    let origin = origin(lua);
    complete(lua, &origin, &message);
    Outcome::ret(lua, ())
}

fn failed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = message(lua, this, a)?;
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

fn error(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = message(lua, this, a)?;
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

fn warn(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let message = message(lua, this, a)?;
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
    use crate::runtime::scheduler::{Clock, Queue};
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
        rt.world_mut().scheduler.begin_frame();
        rt.deliver_messages();
        rt.resume_due(Queue::Task);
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
            ft.Parent = workspace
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
            task.wait()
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
                "result passed one true true",
                "result pass two true true",
                "result error one true true",
                "conditional false warn one true true",
                "log FunctionalTest 0 0 MessageOutput",
                "log TestService: failed one MessageError",
                "log TestService: error one MessageError",
                "log Warning: warn one MessageWarning",
            ]
        );
    }

    #[test]
    fn arguments_default_and_errors_follow_the_declaration() {
        let out = run(r#"
            local ft = Instance.new("FunctionalTest")
            ft.Parent = workspace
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
            print(ok, err)
            print(ts.ErrorCount)
            ft:Failed("again")
            print(ts.ErrorCount)
            "#);
        assert_eq!(
            out,
            [
                ",42,",
                "ERR TestService: {}",
                "true nil",
                "1",
                "ERR TestService: again",
                "2"
            ]
        );
    }

    #[test]
    fn results_need_the_test_to_have_been_in_the_data_model() {
        let out = run(r#"
            local ft = Instance.new("FunctionalTest")
            local ts = game:GetService("TestService")
            local results = {}
            ts.ServerCollectResult:Connect(function(text)
                table.insert(results, text)
            end)
            ft.Description = "a functional test"
            for _, method in { "Passed", "Pass", "Failed", "Error", "Warn" } do
                print(method, pcall(function() ft[method](ft, "early") end))
            end
            print(#results, ts.ErrorCount, ts.WarnCount)
            local folder = Instance.new("Folder")
            ft.Parent = folder
            print("detached parent", pcall(function() ft:Passed("early") end))
            folder.Parent = workspace
            ft:Passed("parented")
            ft.Parent = nil
            ft:Passed("removed")
            print(ft.Description)
            print(table.concat(results, ","))
            "#);
        assert_eq!(
            out,
            [
                "Passed false Can't find TestService",
                "Pass false Can't find TestService",
                "Failed false Can't find TestService",
                "Error false Can't find TestService",
                "Warn false Can't find TestService",
                "0 0 0",
                "detached parent false Can't find TestService",
                "a functional test",
                "parented,removed",
            ]
        );
    }
}
