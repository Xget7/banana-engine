use crate::runtime::scheduler::Clock;
use crate::runtime::world::SignalBehavior;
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
        task.wait()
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
    assert_eq!(finish(&rt, 1), ["host", "ok"]);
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
        assert(#events == 0)
        task.wait()
        assert(#events == 6 and events[1][2] == levels.MessageOutput and type(events[2][3]) == "table")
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
        task.wait()
        assert(#s:GetLogHistory() == 6)
        assert(not pcall(function() s:Log(Enum.Material.Wood, "bad") end))
        assert(not pcall(function() s:Output(nil) end))
        task.wait()
        assert(#s:GetLogHistory() == 6)
        print("ok")
    "#,
        4,
        &[
            "test",
            "WARN warn",
            "{Alice} 7",
            "WARN warn 2",
            "out",
            "plain",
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
        task.wait()
        assert(seen[parent] == 6 and seen[child] == 6 and seen[service] == 6 and not seen[other])
        local h = service:GetLogHistory()
        assert(#h == 6 and h[1].logger == "Combat.Hits" and h[1].context.amount == 4)
        assert(h[5].message == "blocked 5" and h[5].messageType == Enum.MessageType.MessageError)
        assert(h[5].logger == "Combat.Hits" and h[5].context.id == 5)
        assert(h[6].message == "logged 6" and h[6].messageType == Enum.MessageType.MessageError)
        assert(h[6].logger == "Combat.Hits" and h[6].context.n == 6)
        assert(not pcall(function() child:Log(false, "wrong") end))
        task.wait()
        assert(#service:GetLogHistory() == 6)
        print("ok")
    "#,
        3,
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
fn get_log_history_snapshots_in_order() {
    let rt = client_runtime(42);
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local p = game:GetService("Players").LocalPlayer
        s:ClearOutput()
        print("one")
        warn("two")
        task.wait()
        local h = s:GetLogHistory()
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
    assert_eq!(finish(&rt, 4), ["one", "WARN two", "three", "done 2"]);
}

#[test]
fn get_log_history_keeps_its_snapshot_across_clear() {
    let rt = client_runtime(42);
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local p = game:GetService("Players").LocalPlayer
        s:ClearOutput()
        print("kept")
        task.wait()
        local first = s:GetLogHistory()
        s:ClearOutput()
        print("new")
        task.wait()
        assert(#first == 1 and first[1].message == "kept")
        local second = s:GetLogHistory()
        print("second", #second, second[1].message)
        s:ClearOutput()
        local third = s:GetLogHistory()
        print("third", #third)
    "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 4), ["kept", "new", "second 1 new", "third 0"]);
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
        tries("true", function() return s:GetLogHistoryAsync(true) end)
        tries("false", function() return s:GetLogHistoryAsync(false) end)
        local member = s.GetLogHistoryAsync
        tries("receiver", function() return member(workspace, p) end)
        tries("player", function() return s:GetLogHistoryAsync(p) end)
        local finished = false
        task.spawn(function()
            tries("local", function() return s:GetLogHistoryAsync(p.UserId) end)
            finished = true
        end)
        assert(finished)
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
            "text false Unable to cast string to User",
            "fraction false RemoteLogsUnavailable",
            "negative false RemoteLogsUnavailable",
            "stranger false RemoteLogsUnavailable",
            "server false RemoteLogsUnavailable",
            "true false RemoteLogsUnavailable",
            "false false RemoteLogsUnavailable",
            "receiver false Expected ':' not '.' calling member function GetLogHistoryAsync",
            "player false Unable to cast Instance to User",
            "local false RemoteLogsUnavailable",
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
        task.wait()
        local before = #s:GetLogHistory()
        failure("service-error", function() return s:Error("service failure", {code = 1}) end)
        failure("service-log-error", function() return s:Log(Enum.MessageType.MessageError, "service log failure") end)
        task.wait()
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
        task.wait()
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
        finish(&rt, 5),
        [
            "async-missing false Argument 1 missing or nil",
            "async-nil false Argument 1 missing or nil",
            "async-number false RemoteLogsUnavailable",
            "info-missing false Argument 2 missing or nil",
            "log-bad-type false Unable to cast string to MessageType",
            "getlogger-number 5 5",
            "getlogger-empty false Logger name cannot be empty",
            "logger-name-missing false Argument 1 missing or nil",
            "service-error false service failure",
            "service-log-error false service log failure",
            "ERR child failure",
            "ERR child log failure",
            "history 2",
        ]
    );
}

#[test]
fn uncaught_service_errors_are_reported_once() {
    for call in [
        r#"s:Error("boom {n}", {n = 1})"#,
        r#"s:Log(Enum.MessageType.MessageError, "boom {n}", {n = 1})"#,
    ] {
        let source = format!(
            r#"
        local s = game:GetService("LogService")
        s:ClearOutput()
        task.spawn(function() {call} end)
        task.wait()
        print("rows", #s:GetLogHistory())
    "#
        );
        let out = run(&source, 2);
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].starts_with("ERR boom 1\nStack Begin\n"), "{out:?}");
        assert_eq!(out[1], "rows 4");
    }
}

#[test]
fn structured_error_stacks_hold_only_script_frames() {
    expect(
        r#"
        local s = game:GetService("LogService")
        local function thrower() s:Error("x") end
        local ok, direct = pcall(thrower)
        local logged, general = pcall(function() s:Log(Enum.MessageType.MessageError, "y") end)
        assert(not ok and not logged)
        for _, err in {direct, general} do
            assert(not string.find(err.stack, "rook", 1, true), err.stack)
            assert(string.find(err.stack, "^Stack Begin\nScript 'Workspace.Script', Line %d+"), err.stack)
            assert(string.sub(err.stack, -10) == "\nStack End", err.stack)
        end
        assert(string.find(direct.stack, "Script 'Workspace.Script', Line 3 - function thrower\n", 1, true), direct.stack)
        print("ok")
    "#,
        0,
        &["ok"],
    );
}

#[test]
fn logger_limit_counts_only_live_loggers() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.lua().gc_stop();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        for i = 1, 1100 do s:GetLogger("released" .. i) end
        for i = 1, 600 do s:GetLogger("parent" .. i):GetLogger("child") end
        local held = {}
        local ok, err
        for i = 1, 2000 do
            ok, err = pcall(function() held[i] = s:GetLogger("held" .. i) end)
            if not ok then break end
        end
        print(ok, #held, err)
        print(s:GetLogger("held1") == held[1])
        table.clear(held)
        print(pcall(function() return s:GetLogger("again").Name end))
    "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["false 1024 Too many loggers", "true", "true again"]
    );
}

const WATCH: &str = r#"
    local s = game:GetService("LogService")
    s:ClearOutput()
    local events = {}
    local conn = s.MessageOut:Connect(function(text, level, context)
        table.insert(events, {text, level.Name, context})
    end)
    local function report()
        conn:Disconnect()
        local history = s:GetLogHistory()
        for i, e in events do
            print("event", e[1], e[2], typeof(e[3]), e[3].n)
        end
        for i, row in history do
            print("row", row.message, row.messageType.Name, typeof(row.context), row.context and row.context.n)
        end
    end
"#;

fn reported(body: &str) -> Vec<String> {
    run(&format!("{WATCH}\n{body}\ntask.wait()\nreport()"), 2)
        .into_iter()
        .filter(|line| line.starts_with("event ") || line.starts_with("row "))
        .collect()
}

#[test]
fn uncaught_errors_fire_message_out_and_split_the_stack() {
    for (body, message, context) in [
        (
            r#"task.spawn(function() error("boom", 0) end)"#,
            "boom",
            None,
        ),
        (
            r#"task.spawn(function() s:Error("boom {n}", {n = 1}) end)"#,
            "boom 1",
            Some(1),
        ),
        (
            r#"task.spawn(function() s:Log(Enum.MessageType.MessageError, "boom {n}", {n = 2}) end)"#,
            "boom 2",
            Some(2),
        ),
    ] {
        let number = context.map_or("nil".to_owned(), |n: i32| n.to_string());
        let stored = if context.is_some() { "table" } else { "nil" };
        let out = reported(body);
        assert_eq!(out.len(), 8, "{out:?}");
        assert_eq!(
            out[0],
            format!("event {message} MessageError table {number}")
        );
        assert_eq!(out[1], "event Stack Begin MessageInfo table nil");
        assert!(
            out[2].starts_with("event Script 'Workspace.Script', Line "),
            "{out:?}"
        );
        assert!(out[2].ends_with(" MessageInfo table nil"), "{out:?}");
        assert_eq!(out[3], "event Stack End MessageInfo table nil");
        assert_eq!(
            out[4],
            format!("row {message} MessageError {stored} {number}")
        );
        assert_eq!(out[5], "row Stack Begin MessageInfo nil nil");
        assert!(
            out[6].starts_with("row Script 'Workspace.Script', Line "),
            "{out:?}"
        );
        assert_eq!(out[7], "row Stack End MessageInfo nil nil");
    }
}

#[test]
fn uncaught_plain_tables_are_reported_at_info_level() {
    let out = reported(r#"task.spawn(function() error({ message = "boom" }) end)"#);
    assert_eq!(out.len(), 8, "{out:?}");
    assert!(out[0].ends_with(" MessageInfo table nil"), "{out:?}");
    assert!(out[4].ends_with(" MessageInfo nil nil"), "{out:?}");
    assert_eq!(out[1], "event Stack Begin MessageInfo table nil");
    let host = run("error({})", 0);
    assert_eq!(host.len(), 1);
    assert!(host[0].starts_with("ERR table: 0x"), "{host:?}");
}

#[test]
fn a_caught_service_error_lends_no_context_to_a_later_error() {
    let out = reported(
        r#"task.spawn(function()
            pcall(function() s:Error("first {n}", {n = 1}) end)
            error("second", 0)
        end)"#,
    );
    assert_eq!(out[0], "event second MessageError table nil");
    assert_eq!(out[4], "row second MessageError nil nil");
}

#[test]
fn printidentity_fires_message_out() {
    assert_eq!(
        reported(r#"printidentity("id") printidentity()"#),
        [
            "event id 2 MessageOutput table nil",
            "event Current identity is 2 MessageOutput table nil",
            "row id 2 MessageOutput nil nil",
            "row Current identity is 2 MessageOutput nil nil",
        ]
    );
}

#[test]
fn split_error_rows_keep_the_history_limit() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        for i = 1, 512 do s:Info(tostring(i)) end
        task.spawn(function() error("boom", 0) end)
        task.wait()
        local h = s:GetLogHistory()
        assert(#h == 512 and h[1].message == "5", h[1].message)
        assert(h[509].message == "boom" and h[512].message == "Stack End")
    "#,
        None,
    )
    .unwrap();
    let last = finish(&rt, 2).pop();
    assert_eq!(rt.world().errors, 1, "{last:?}");
}

#[test]
fn a_failing_message_out_handler_does_not_report_itself_forever() {
    for behavior in [SignalBehavior::Immediate, SignalBehavior::Deferred] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().signal_behavior = behavior;
        rt.run_source(
            "Script",
            r#"
            game:GetService("LogService").MessageOut:Connect(function()
                task.spawn(function() error("handler", 0) end)
            end)
            print("start")
        "#,
            None,
        )
        .unwrap();
        let first = finish(&rt, 3).len();
        assert!(first < 1000, "{first} lines");
        assert!(finish(&rt, 3).is_empty());
    }
}

#[test]
fn measured_log_arguments_match_studio() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        s:ClearOutput()
        local function try(...)
            local ok, err = pcall(s.Log, s, ...)
            return if ok then "ok" else err
        end
        assert(try("MessageInfo", "name") == "ok")
        assert(try(1, "number") == "ok")
        task.wait()
        local h = s:GetLogHistory()
        assert(#h == 2 and h[1].messageType == Enum.MessageType.MessageInfo)
        assert(h[2].messageType == Enum.MessageType.MessageInfo)
        assert(try(99, "x") == "Unable to cast double to MessageType")
        assert(try("bad", "x") == "Unable to cast string to MessageType")
        assert(try(Enum.Material.Wood, "x") == "Unable to cast Material to MessageType")
        assert(try(nil, "x") == "Argument 2 missing or nil")
        task.wait()
        assert(#s:GetLogHistory() == 2)
        s:Info(true)
        s:Info({})
        s:Info("context", 2)
        s:Info("context", "x")
        task.wait()
        assert(#s:GetLogHistory() == 6)
        assert(not pcall(function() s:Log("MessageError", "raised") end))
        task.wait()
        assert(#s:GetLogHistory() == 6)
    "#,
        None,
    )
    .unwrap();
    let last = finish(&rt, 6).pop();
    assert_eq!(rt.world().errors, 0, "{last:?}");
}

#[test]
fn measured_contexts_match_studio() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Script",
        r#"
        local s = game:GetService("LogService")
        local function info(template, context)
            s:Info(template, context)
            task.wait()
            local h = s:GetLogHistory()
            local row = h[#h]
            return row.message, row.context
        end
        assert(info("{{x}} {y}") == "{{x}} {y}")
        assert(info("{{x}} {y}", {}) == "{x} {y}")
        local text, context = info("{1} {2}", {"a", "b"})
        assert(text == "{1} {2}" and context["1"] == "a" and context["2"] == "b")
        text, context = info("{1.5}", {[1.5] = "x"})
        assert(text == "{1.5}" and context["1"] == "x" and context["1.5"] == nil)
        assert(info("{1}", {[1] = "number", ["1"] = "string"}) == "string")
        local fn = function() end
        text, context = info("{v}", {v = fn})
        assert(text == tostring(fn) and context.v == "<function>")
        text, context = info("{v}", {v = Vector3.new(1, 2, 3)})
        assert(text == "1, 2, 3" and context.v == Vector3.new(1, 2, 3))
        text, context = info("{v}", {v = Enum.Material.Wood})
        assert(text == "Enum.Material.Wood" and context.v == Enum.Material.Wood)
        text, context = info("{v}", {v = s:GetLogger("A"):GetLogger("B")})
        assert(text == "Logger" and context.v == "Logger")
        local nested = setmetatable({list = {1}}, {__tostring = function() return "custom" end})
        nested.self = nested
        text, context = info("{v}", {v = nested})
        assert(text == "custom" and string.find(tostring(context.v), "^table: "))
        assert(context.v ~= nested and context.v.self == context.v)
        context.v.list[1] = 2
        nested.list[1] = 3
        local h = s:GetLogHistory()
        assert(h[#h].context.v.list[1] == 1)
    "#,
        None,
    )
    .unwrap();
    let last = finish(&rt, 16).pop();
    assert_eq!(rt.world().errors, 0, "{last:?}");
}

#[test]
fn user_values_keep_the_measured_remote_denials() {
    for is_client in [false, true] {
        let rt = client_runtime(42);
        rt.world_mut().is_client = is_client;
        rt.run_source(
            "Script",
            r#"
            local s = game:GetService("LogService")
            local player = game:GetService("Players").LocalPlayer
            for _, user in {User.fromId(0), User.fromId(42), User.fromId(123), player.User} do
                local finished, ok, value = false, nil, nil
                task.spawn(function()
                    ok, value = pcall(s.GetLogHistoryAsync, s, user)
                    finished = true
                end)
                print(typeof(user), finished, ok, value)
            end
        "#,
            None,
        )
        .unwrap();
        let denied = "User true false RemoteLogsUnavailable";
        assert_eq!(finish(&rt, 1), [denied; 4]);
    }
}

#[test]
fn history_shows_a_row_after_the_next_resumption() {
    for behavior in [SignalBehavior::Immediate, SignalBehavior::Deferred] {
        for wait in ["task.wait()", "wait()"] {
            let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
            rt.world_mut().signal_behavior = behavior;
            rt.run_source(
                "Script",
                &format!(
                    r#"
                local s = game:GetService("LogService")
                local function rows() return #s:GetLogHistory() end
                local counts = {{}}
                s:Info("info")
                table.insert(counts, rows())
                print("print")
                s:GetLogger("child"):Error("child")
                task.spawn(function() error("uncaught", 0) end)
                table.insert(counts, rows())
                {wait}
                table.insert(counts, rows())
                s:Info("later")
                table.insert(counts, rows())
                {wait}
                table.insert(counts, rows())
                task.wait()
                print("counts", table.concat(counts, " "))
            "#
                ),
                None,
            )
            .unwrap();
            let out = finish(&rt, 8);
            assert_eq!(out.last().unwrap(), "counts 0 0 7 7 8", "{out:?}");
        }
    }
}

#[test]
fn clearing_drops_rows_the_history_has_not_shown() {
    expect(
        r#"
        local s = game:GetService("LogService")
        s:Info("hidden")
        s:ClearOutput()
        s:Info("kept")
        task.wait()
        local h = s:GetLogHistory()
        print(#h, h[1].message)
    "#,
        2,
        &["hidden", "kept", "1 kept"],
    );
}

#[test]
fn unshown_rows_do_not_evict_shown_ones() {
    expect(
        r#"
        local s = game:GetService("LogService")
        s:Info("shown")
        task.wait()
        for i = 1, 600 do s:GetLogger("quiet"):Info(tostring(i)) end
        local before = s:GetLogHistory()
        task.wait()
        local after = s:GetLogHistory()
        s:ClearOutput()
        assert(#before == 1 and before[1].message == "shown")
        assert(#after == 512 and after[1].message == "89" and after[512].message == "600")
        warn("passed")
    "#,
        3,
        &std::iter::once("shown".to_owned())
            .chain((1..=600).map(|i| i.to_string()))
            .chain(["WARN passed".into()])
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
}

fn table_event(value: &str) -> Vec<String> {
    let body = format!("task.spawn(function() {value} end)");
    reported(&body)
}

#[test]
fn uncaught_plain_tables_show_their_contents_in_message_out() {
    for (raise, text) in [
        (r#"error({ message = "boom" })"#, r#"{["message"] = boom}"#),
        (
            r#"error({ message = "boom" }, 2)"#,
            r#"{["message"] = boom}"#,
        ),
        (r#"error({})"#, "{}"),
        (
            r#"error({ "a", 2, true })"#,
            "{[1] = a, [2] = 2, [3] = true}",
        ),
        (
            r#"error({ outer = { inner = Enum.Material.Wood } })"#,
            r#"{["outer"] = {["inner"] = Enum.Material.Wood}}"#,
        ),
        (
            r#"local t = {} t.self = t error(t)"#,
            r#"{["self"] = *** cycle table reference detected ***}"#,
        ),
        (
            r#"coroutine.wrap(function() error({ message = "wrapped" }) end)()"#,
            r#"{["message"] = wrapped}"#,
        ),
        (
            r#"local ok, e = pcall(error, { message = "again" }) error(e)"#,
            r#"{["message"] = again}"#,
        ),
    ] {
        let out = table_event(raise);
        assert_eq!(
            out[0],
            format!("event {text} MessageInfo table nil"),
            "{out:?}"
        );
        let row = out.iter().find(|line| line.starts_with("row ")).unwrap();
        assert!(row.starts_with("row table: 0x"), "{out:?}");
        assert!(row.ends_with(" MessageInfo nil nil"), "{out:?}");
    }
}

#[test]
fn table_error_text_is_bounded_and_runs_no_script_code() {
    let out = table_event(
        r#"
        local t = {}
        for i = 1, 100000 do t = { t } end
        error(t)
    "#,
    );
    assert!(out[0].starts_with("event {[1] = {[1] = "), "{}", out[0]);
    assert!(out[0].len() < 1000, "{}", out[0].len());

    let out = table_event(
        r#"
        local t = {}
        for i = 1, 100000 do t[i] = string.rep("x", 100) end
        error(t)
    "#,
    );
    assert!(out[0].len() < 20_000, "{}", out[0].len());

    let out = table_event(
        r#"
        local proxy = newproxy(true)
        getmetatable(proxy).__tostring = function() print("event called") return "proxy" end
        local meta = {
            __iter = function() print("event called") return next, {} end,
            __index = function() print("event called") end,
            __len = function() print("event called") return 0 end,
            __tostring = function() print("event called") return "text" end,
        }
        error({ a = proxy, b = setmetatable({ c = 1 }, meta) })
    "#,
    );
    assert!(!out.iter().any(|line| line == "event called"), "{out:?}");
    assert!(out[0].contains(r#"["b"] = {["c"] = 1}"#), "{out:?}");
    assert!(out[0].contains(r#"["a"] = userdata"#), "{out:?}");
}

#[test]
fn raising_a_table_keeps_the_error_global_and_its_value() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let std: mlua::Table = rt.lua().named_registry_value("rook.std").unwrap();
    let builtin: mlua::Function = std.get("error").unwrap();
    rt.lua().globals().set("builtin", builtin).unwrap();
    rt.run_source(
        "Script",
        r#"
        assert(builtin ~= error)
        local t = { 1 }
        local proxy = newproxy()
        local function results(error)
            local found = {}
            local function case(...)
                table.insert(found, table.pack(pcall(...)))
            end
            local function deep(level) error("text", level) end
            case(error)
            case(error, nil, 1)
            for _, value in { t, proxy, "text", 5, true, Vector3.one } do
                case(error, value)
                case(function() error(value) end)
                for level = -1, 3 do case(function() error(value, level) end) end
            end
            for level = 0, 3 do case(function() deep(level) return 1 end) end
            case(error, "text", "bad")
            case(error, "text", "0")
            table.insert(found, { debug.info(error, "sna") })
            return found
        end
        local want, got = results(builtin), results(error)
        assert(#want == #got and #want == 51, #want)
        for i, row in want do
            assert(#row == #got[i])
            for j, value in row do
                assert(got[i][j] == value, `{i} {j} {value} {got[i][j]}`)
            end
        end
        local weak = setmetatable({ {} }, { __mode = "v" })
        pcall(error, weak[1])
        shared.weak = weak
    "#,
        None,
    )
    .unwrap();
    let errors = rt.world().errors;
    assert_eq!(errors, 0, "{:?}", finish(&rt, 0).last());
    rt.lua().gc_collect().unwrap();
    rt.lua().gc_collect().unwrap();
    rt.run_source("Script", "assert(#shared.weak == 0)", None)
        .unwrap();
    let errors = rt.world().errors;
    assert_eq!(errors, 0, "{:?}", finish(&rt, 0).last());
}

#[test]
fn nil_for_a_number_property_warns_log_listeners_with_the_stack() {
    let out = run(
        r#"local seen = {}
game:GetService("LogService").MessageOut:Connect(function(message, kind)
    table.insert(seen, kind.Name .. " " .. message)
end)
local gyro = Instance.new("BodyGyro")
pcall(function()
    gyro.D = nil
end)
task.wait(0.1)
print(gyro.D, table.concat(seen, "\n"))"#,
        12,
    );
    let heard: Vec<_> = out.last().unwrap().lines().collect();
    assert_eq!(
        heard[..2],
        [
            "0 MessageWarning value of type nil cannot be converted to a number",
            "MessageInfo Stack Begin",
        ]
    );
    assert!(
        heard[2].starts_with("MessageInfo Script 'Workspace.Script', Line 7"),
        "{heard:?}"
    );
    assert_eq!(heard.last(), Some(&"MessageInfo Stack End"));
}
