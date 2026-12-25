//! Isolated offline ConfigService and ConfigSnapshot behavior tests.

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

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn config_snapshots_testing_values_refresh_and_signals() {
    expect(
        r#"
        local service = game:GetService("ConfigService")
        local snapshot = service:GetConfigAsync()
        print(snapshot.ClassName, snapshot.Outdated, snapshot.Error == Enum.ConfigSnapshotErrorState.None)
        print("missing", snapshot:GetValue("bossHealth"))
        local updates = 0
        snapshot.UpdateAvailable:Connect(function()
            updates += 1
            print("update_available", snapshot.Outdated)
        end)
        local changes = {}
        snapshot:GetValueChangedSignal("bossHealth"):Connect(function(value)
            changes[#changes + 1] = tostring(value)
            print("changed", tostring(value))
        end)
        service:SetTestingValue("bossHealth", 200)
        print("stale", snapshot:GetValue("bossHealth"), snapshot.Outdated, updates)
        snapshot:Refresh()
        local refreshedValue = snapshot:GetValue("bossHealth")
        local changeCount = #changes
        print("refreshed", snapshot.Outdated, refreshedValue, changeCount)
        service:SetTestingValue("bossHealth", 250)
        service:SetTestingValue("mode", "hard")
        print("both", updates, snapshot.Outdated, snapshot:GetValue("bossHealth"), snapshot:GetValue("mode"))
        snapshot:Refresh()
        local afterCount = #changes
        print("after_both", snapshot.Outdated, snapshot:GetValue("bossHealth"), snapshot:GetValue("mode"), afterCount)
        service:ClearTestingValue("bossHealth")
        local pendingCount = #changes
        print("cleared_pending", snapshot.Outdated, snapshot:GetValue("bossHealth"), pendingCount)
        snapshot:Refresh()
        local cleared = snapshot:GetValue("bossHealth")
        local clearedCount = #changes
        print("cleared", snapshot.Outdated, cleared, snapshot:GetValue("mode"), clearedCount, changes[#changes])
        service:ClearTestingValue("does_not_exist")
        print("noop_clear", updates)
        service:SetTestingValue("nested", { x = 1 })
        snapshot:Refresh()
        local copied = snapshot:GetValue("nested")
        copied.x = 99
        print("copy", snapshot:GetValue("nested").x, snapshot.Outdated)
        "#,
        0,
        &[
            "ConfigSnapshot false true",
            "missing nil",
            "update_available true",
            "stale nil true 1",
            "changed 200",
            "refreshed false 200 1",
            "update_available true",
            "update_available true",
            "both 3 true 200 nil",
            "changed 250",
            "after_both false 250 hard 2",
            "update_available true",
            "cleared_pending true 250 2",
            "changed nil",
            "cleared false nil hard 3 nil",
            "noop_clear 4",
            "update_available true",
            "copy 1 false",
        ],
    );
}

#[test]
fn config_player_snapshot_isolated_keys_and_invalid_inputs() {
    let out = crate::tests::run_with_player(
        false,
        r#"
        local service = game:GetService("ConfigService")
        local player = shared.player
        local playerSnapshot = service:GetConfigForPlayerAsync(player)
        print("player", playerSnapshot.ClassName, playerSnapshot:GetValue("k"))
        service:SetTestingValue("k", { a = 1 })
        print("isolated_before", playerSnapshot:GetValue("k"))
        playerSnapshot:Refresh()
        print("isolated_after", playerSnapshot:GetValue("k").a)
        local function check(label, call)
            local ok, err = pcall(call)
            print(label, ok, type(err) == "string")
        end
        check("bad_set_key", function() service:SetTestingValue("", 1) end)
        check("long_set_key", function() service:SetTestingValue(string.rep("k", 257), 1) end)
        check("bad_clear_key", function() service:ClearTestingValue("") end)
        check("missing_value", function() service:SetTestingValue("k") end)
        check("bad_value", function() service:SetTestingValue("k", workspace) end)
        check("bad_value_cycle", function() local t = {} t.self = t service:SetTestingValue("k", t) end)
        check("big_value", function() service:SetTestingValue("k", string.rep("x", 100001)) end)
        check("missing_get_key", function() playerSnapshot:GetValue() end)
        check("missing_signal_key", function() playerSnapshot:GetValueChangedSignal() end)
        check("missing_player", function() service:GetConfigForPlayerAsync() end)
        check("wrong_player", function() service:GetConfigForPlayerAsync(Instance.new("Part")) end)
        local out = service:GetConfigAsync()
        print("outdated_type", type(out.Outdated), type(out.Error))
        out:Refresh()
        print("refresh_ok", out.Outdated)
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "player ConfigSnapshot nil",
            "isolated_before nil",
            "isolated_after 1",
            "bad_set_key true false",
            "long_set_key false true",
            "bad_clear_key true false",
            "missing_value false true",
            "bad_value true false",
            "bad_value_cycle false true",
            "big_value false true",
            "missing_get_key false true",
            "missing_signal_key false true",
            "missing_player false true",
            "wrong_player false true",
            "outdated_type boolean userdata",
            "refresh_ok false",
        ]
    );
}

#[test]
fn config_methods_deny_client_calls() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"shared.player = Instance.new("Player")"#,
    )
    .unwrap();
    rt.run_source_in(
        "config_guard",
        "setup",
        r#"
        config_guard_service = game:GetService("ConfigService")
        config_guard_snapshot = config_guard_service:GetConfigAsync()
        config_guard_service:SetTestingValue("k", 1)
        "#,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source_in(
        "config_guard",
        "client",
        r#"
        local calls = {
            function() config_guard_service:GetConfigAsync() end,
            function() config_guard_service:GetConfigForPlayerAsync(shared.player) end,
            function() config_guard_service:SetTestingValue("k", 2) end,
            function() config_guard_service:ClearTestingValue("k") end,
            function() config_guard_snapshot:GetValue("k") end,
            function() config_guard_snapshot:GetValueChangedSignal("k") end,
            function() config_guard_snapshot:Refresh() end,
        }
        for _, call in calls do
            local ok, e = pcall(call)
            print(ok, string.find(tostring(e), "is only available in the game server.", 1, true) ~= nil)
        end
        "#,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "false true",
            "false true",
            "true false",
            "true false",
            "false true",
            "false true",
            "false true",
        ]
    );
}
