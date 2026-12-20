use crate::tests::*;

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
        conn:Disconnect()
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
        assert(s:GetLogHistory()[8].messageType == levels.MessageError)
        assert(not pcall(function() s:Log(Enum.Material.Wood, "bad") end))
        assert(not pcall(function() s:Info("bad", 2) end))
        assert(not pcall(function() s:Output(nil) end))
        assert(#s:GetLogHistory() == 8)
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
        for _, name in {"", "two.parts", "bad\nname", 3} do
            assert(not pcall(function() parent:GetLogger(name) end))
            assert(not pcall(function() service:GetLogger(name) end))
        end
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
        local ok, err = pcall(function() child:Error("blocked {id}", {id = 5}) end)
        assert(not ok and err.message == "blocked 5")
        assert(seen[parent] == 5 and seen[child] == 5 and seen[service] == 5 and not seen[other])
        local h = service:GetLogHistory()
        assert(#h == 5 and h[1].logger == "Combat.Hits" and h[1].context.amount == 4)
        assert(not pcall(function() child:Log(false, "wrong") end))
        print("ok")
    "#,
        0,
        &[
            "hit 4",
            "output",
            "WARN warn",
            "more",
            "ERR blocked 5",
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
