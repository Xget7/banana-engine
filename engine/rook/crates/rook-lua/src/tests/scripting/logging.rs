use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;
use rook_types::Value;

fn client_runtime(user_id: i64) -> Runtime {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let player = dom.create_by_name("Player").unwrap();
    dom.set_property_by_name(player, "UserId", Value::Int64(user_id))
        .unwrap();
    dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt
}

#[test]
fn log_history_is_bounded_and_separate_from_host_output() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        s:ClearOutput()
        for i = 1, 513 do print(i) end
        warn("last")
    "#,
        None,
    )
    .unwrap();
    let records = rt.take_log();
    assert_eq!(records.len(), 514, "{:?}", records.first());
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local h = s:GetLogHistory()
        assert(#h == 512 and h[1].message == "3")
        assert(h[512].message == "last" and h[512].messageType == Enum.MessageType.MessageWarning)
        assert(type(h[1].timestamp) == "number" and h[1].timestamp <= h[512].timestamp)
        assert(h[1].context == nil)
        h[1].message = ""
        assert(s:GetLogHistory()[1].message == "3")
        print("host")
        s:ClearOutput()
        assert(#s:GetLogHistory() == 0)
        print("ok")
    "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["host", "ok"]);
    expect(
        "print(#game:GetService('LogService'):GetLogHistory())",
        0,
        &["0"],
    );
}

#[test]
fn structured_logs_and_message_out() {
    expect(
        r#"
        local s = game:GetService("LogService")
        local levels = Enum.MessageType
        local events = {}
        local conn = s.MessageOut:Connect(function(message, level, ctx)
            table.insert(events, {message, level, ctx})
            if ctx then ctx.name = "event" end
        end)
        print("test")
        warn("warn")
        local c = {name = "Alice", part = workspace, fn = function() end, [1] = false, ["1"] = 7}
        s:Info("{{{name}}} {1}", c)
        c.name = "modified"
        s:Warn("warn {i}", {i = 2})
        s:Log(levels.MessageOutput, "out")
        s:Output("plain")
        assert(#events == 6 and events[1][2] == levels.MessageOutput and events[2][3] == nil)
        assert(events[3][1] == "{Alice} 7" and events[3][2] == levels.MessageInfo)
        local h = s:GetLogHistory()
        assert(h[3].context.name == "Alice" and h[3].context.part == "Workspace")
        assert(h[3].context.fn == "<function>" and h[3].context["1"] == 7)
        h[3].context.name = "mutated"
        assert(s:GetLogHistory()[3].context.name == "Alice")
        local ok, err = pcall(function() s:Error("failed {n}", {n = 3}) end)
        assert(not ok and type(err) == "table", tostring(err))
        assert(err.message == "failed 3" and err.template == "failed {n}" and err.context.n == 3)
        assert(tostring(err) == err.message and type(err.stack) == "string")
        assert(not pcall(function() s:Log(levels.MessageError, "error") end))
        conn:Disconnect()
        assert(#events == 6)
        assert(#s:GetLogHistory() == 6)
        assert(not pcall(function() s:Log(Enum.Material.Wood, "bad") end))
        assert(not pcall(function() s:Info("bad", 2) end))
        assert(not pcall(function() s:Output(nil) end))
        assert(#s:GetLogHistory() == 6)
        print("ok")
    "#,
        0,
        &[
            "test",
            "WARN warn",
            "{Alice} 7",
            "WARN warn 2",
            "out",
            "plain",
            "ERR failed 3",
            "ERR error",
            "ok",
        ],
    );
}

#[test]
fn logger_identity_and_ancestor_signals() {
    expect(
        r#"
        local service = game:GetService("LogService")
        local parent = service:GetLogger("Combat")
        local child = parent:GetLogger("Hits")
        local other = service:GetLogger("Hits")
        assert(parent == service:GetLogger("Combat") and child == parent:GetLogger("Hits"))
        assert(child ~= other and other.Name == "Hits" and other.FullPath == "Hits")
        assert(child.Name == "Hits" and child.FullPath == "Combat.Hits")
        assert(not pcall(function() child.Name = "changed" end))
        assert(not pcall(function() child.FullPath = "changed" end))
        for _, name in {"", "two.parts", "bad\nname", true} do
            assert(not pcall(function() parent:GetLogger(name) end))
            assert(not pcall(function() service:GetLogger(name) end))
        end
        local numeric = service:GetLogger(5)
        assert(numeric.Name == "5" and numeric.FullPath == "5")
        assert(service:GetLogger(5) == numeric)
        local numericChild = parent:GetLogger(7)
        assert(numericChild.Name == "7" and numericChild.FullPath == "Combat.7")
        assert(parent:GetLogger(7) == numericChild)
        assert(not pcall(function() parent:GetLogger(string.rep("x", 1024)) end))
        local seen = {}
        for _, receiver in {child, parent, service, other} do
            receiver.MessageOut:Connect(function(text, level, context)
                seen[receiver] = (seen[receiver] or 0) + 1
                if text == "hit 4" then
                    assert(level == Enum.MessageType.MessageInfo and context.amount == 4)
                    context.amount = -1
                end
            end)
        end
        child:Info("hit {amount}", {amount = 4})
        child:Output("output")
        child:Warn("warn")
        child:Log(Enum.MessageType.MessageInfo, "more")
        local ok, err = pcall(function() return child:Error("blocked {id}", {id = 5}) end)
        assert(ok and err == nil)
        local logged, result = pcall(function()
            return child:Log(Enum.MessageType.MessageError, "logged {n}", {n = 6})
        end)
        assert(logged and result == nil)
        assert(seen[parent] == 6 and seen[child] == 6 and seen[service] == 6 and not seen[other])
        local h = service:GetLogHistory()
        assert(#h == 6 and h[1].logger == "Combat.Hits" and h[1].context.amount == 4)
        assert(h[5].message == "blocked 5" and h[5].messageType == Enum.MessageType.MessageError)
        assert(h[5].logger == "Combat.Hits" and h[5].context.id == 5)
        assert(h[6].message == "logged 6" and h[6].messageType == Enum.MessageType.MessageError)
        assert(h[6].logger == "Combat.Hits" and h[6].context.n == 6)
        assert(not pcall(function() child:Log(false, "wrong") end))
        assert(#h == 6)
        print("ok")
    "#,
        0,
        &[
            "hit 4",
            "output",
            "WARN warn",
            "more",
            "ERR blocked 5",
            "ERR logged 6",
            "ok",
        ],
    );
}

#[test]
fn loggers_live_with_descendants_and_retire_after_collection() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let collect = || {
        let mut freed = Vec::new();
        for _ in 0..3 {
            rt.lua().gc_collect().unwrap();
            let end = rt.world().dom.journal().end();
            freed.extend(rt.trim_journal(end));
        }
        freed
    };
    rt.run_source(
        "Script",
        r#"
        local root = game:GetService("LogService"):GetLogger("Combat")
        shared.hits = root:GetLogger("Hits")
    "#,
        None,
    )
    .unwrap();
    let ids: Vec<_> = rt
        .world()
        .dom
        .journal()
        .since(0)
        .iter()
        .filter_map(|change| {
            if let rook_dom::Change::Created(id) = change
                && rt.world().dom.class_name(*id) == "Logger"
            {
                Some(*id)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(ids.len(), 2);
    let held = collect();
    assert!(ids.iter().all(|id| !held.contains(id)));
    rt.run_source(
        "Script",
        r#"
        assert(shared.hits == game:GetService("LogService"):GetLogger("Combat"):GetLogger("Hits"))
        shared.hits = nil
    "#,
        None,
    )
    .unwrap();
    let freed = collect();
    assert!(ids.iter().all(|id| freed.contains(id)));
    assert!(rt.take_log().is_empty());
}

#[test]
fn get_log_history_async_snapshots_in_order_then_resumes() {
    let rt = client_runtime(42);
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local p = game:GetService("Players").LocalPlayer
        s:ClearOutput()
        print("one")
        warn("two")
        local h
        task.spawn(function() h = s:GetLogHistoryAsync(p) end)
        assert(h == nil)
        print("three")
        task.wait()
        assert(h ~= nil and #h == 2)
        assert(h[1].message == "one" and h[1].messageType == Enum.MessageType.MessageOutput)
        assert(h[2].message == "two" and h[2].messageType == Enum.MessageType.MessageWarning)
        h[1].message = "changed"
        assert(s:GetLogHistory()[1].message == "one")
        print("done", #h)
    "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 3), ["one", "WARN two", "three", "done 2"]);
}

#[test]
fn get_log_history_async_keeps_its_snapshot_across_clear() {
    let rt = client_runtime(42);
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local p = game:GetService("Players").LocalPlayer
        s:ClearOutput()
        print("kept")
        local first
        task.spawn(function() first = s:GetLogHistoryAsync(p) end)
        s:ClearOutput()
        print("new")
        task.wait()
        assert(#first == 1 and first[1].message == "kept")
        local second = s:GetLogHistoryAsync(p)
        print("second", #second, second[1].message)
        s:ClearOutput()
        local third = s:GetLogHistoryAsync(p)
        print("third", #third)
    "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 3), ["kept", "new", "second 1 new", "third 0"]);
}

#[test]
fn get_log_history_async_checks_arguments_and_side() {
    let rt = client_runtime(42);
    let strip = r#"(tostring(err):gsub("^[^:]*:%d+: ", ""))"#;
    rt.run_source(
        "Script",
        &format!(
            r#"
        local s = game:GetService("LogService")
        local p = game:GetService("Players").LocalPlayer
        local function tries(label, f)
            local ok, err = pcall(f)
            print(label, ok, {strip})
        end
        tries("none", function() return s:GetLogHistoryAsync() end)
        tries("nil", function() return s:GetLogHistoryAsync(nil) end)
        tries("text", function() return s:GetLogHistoryAsync("x") end)
        tries("fraction", function() return s:GetLogHistoryAsync(1.5) end)
        tries("negative", function() return s:GetLogHistoryAsync(-1) end)
        tries("stranger", function() return s:GetLogHistoryAsync(p.UserId + 1) end)
        tries("server", function() return s:GetLogHistoryAsync(0) end)
        local member = s.GetLogHistoryAsync
        tries("receiver", function() return member(workspace, p) end)
        local ok, h = pcall(function() return s:GetLogHistoryAsync(p) end)
        print("local", ok, type(h))
    "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 3),
        [
            "none false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "text false Expected User",
            "fraction false Expected User",
            "negative false Expected User",
            "stranger false RemoteLogsUnavailable",
            "server false RemoteLogsUnavailable",
            "receiver false Expected LogService receiver",
            "local true table",
        ]
    );
}

#[test]
fn get_log_history_async_is_client_only() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local ok, err = pcall(function() return s:GetLogHistoryAsync(0) end)
        print(ok, (tostring(err):gsub("^[^:]*:%d+: ", "")))
    "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 1), ["false RemoteLogsUnavailable"]);
}

#[test]
fn measured_logging_diagnostics_match_studio() {
    let rt = client_runtime(42);
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local function failure(label, f)
            local ok, err = pcall(f)
            print(label, ok, if ok then typeof(err) else tostring(err))
        end
        failure("async-missing", function() return s:GetLogHistoryAsync() end)
        failure("async-nil", function() return s:GetLogHistoryAsync(nil) end)
        failure("async-number", function() return s:GetLogHistoryAsync(123) end)
        failure("info-missing", function() return s:Info() end)
        failure("log-bad-type", function() return s:Log("bad", "message") end)
        local numeric = s:GetLogger(5)
        print("getlogger-number", numeric.Name, numeric.FullPath)
        failure("getlogger-empty", function() return s:GetLogger("") end)
        failure("logger-name-missing", function() return numeric:GetLogger() end)
        local before = #s:GetLogHistory()
        failure("service-error", function() return s:Error("service failure", {code = 1}) end)
        failure("service-log-error", function() return s:Log(Enum.MessageType.MessageError, "service log failure") end)
        local afterService = s:GetLogHistory()
        for i = before + 1, #afterService do
            assert(afterService[i].messageType ~= Enum.MessageType.MessageError)
        end
        local historyBase = #afterService
        local root = s:GetLogger("Root")
        local child = root:GetLogger("Child")
        local childErrorOk, childError = pcall(function()
            return child:Error("child failure", {code = 2})
        end)
        assert(childErrorOk and childError == nil)
        local childLogOk, childLog = pcall(function()
            return child:Log(Enum.MessageType.MessageError, "child log failure")
        end)
        assert(childLogOk and childLog == nil)
        local history = s:GetLogHistory()
        assert(#history == historyBase + 2)
        assert(history[historyBase + 1].message == "child failure")
        assert(history[historyBase + 1].messageType == Enum.MessageType.MessageError)
        assert(history[historyBase + 1].logger == "Root.Child")
        assert(history[historyBase + 2].message == "child log failure")
        assert(history[historyBase + 2].messageType == Enum.MessageType.MessageError)
        print("history", 2)
    "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 2),
        [
            "async-missing false Argument 1 missing or nil",
            "async-nil false Argument 1 missing or nil",
            "async-number false RemoteLogsUnavailable",
            "info-missing false Argument 2 missing or nil",
            "log-bad-type false Unable to cast string to MessageType",
            "getlogger-number 5 5",
            "getlogger-empty false Logger name cannot be empty",
            "logger-name-missing false Argument 1 missing or nil",
            "ERR service failure",
            "service-error false service failure",
            "ERR service log failure",
            "service-log-error false service log failure",
            "ERR child failure",
            "ERR child log failure",
            "history 2",
        ]
    );
}
