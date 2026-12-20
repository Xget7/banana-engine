//! TeleportOptions local data (creator-docs TeleportOptions:GetTeleportData
//! and SetTeleportData). Nothing here teleports: the data an option carries
//! is only kept and read back, so the tests are the same on either side.

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn teleport_options_data_round_trips_nested_values() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        print(options.ClassName, options:GetTeleportData())
        options:SetTeleportData({
            placeId = 1234,
            nested = { list = { 1, "two", true }, deep = { level = 3 } },
        })
        local data = options:GetTeleportData()
        print(data.placeId, data.nested.list[1], data.nested.list[2], data.nested.list[3])
        print(data.nested.deep.level, #data.nested.list)
        options:SetTeleportData(Vector3.new(1, 2, 3))
        print(options:GetTeleportData())
        options:SetTeleportData({ material = Enum.Material.Wood })
        print(options:GetTeleportData().material == Enum.Material.Wood)
        "#,
        0,
        &[
            "TeleportOptions nil",
            "1234 1 two true",
            "3 3",
            "1, 2, 3",
            "true",
        ],
    );
}

#[test]
fn teleport_options_are_isolated() {
    expect(
        r#"
        local first = Instance.new("TeleportOptions")
        local second = Instance.new("TeleportOptions")
        first:SetTeleportData({ who = "first" })
        second:SetTeleportData({ who = "second" })
        print(first:GetTeleportData().who, second:GetTeleportData().who)
        second:Destroy()
        print(first:GetTeleportData().who)
        "#,
        0,
        &["first second", "first"],
    );
}

#[test]
fn teleport_options_data_clears() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        options:SetTeleportData({ kept = true })
        options:SetTeleportData(nil)
        print(options:GetTeleportData())
        options:SetTeleportData({ again = 1 })
        print(options:GetTeleportData().again)
        "#,
        0,
        &["nil", "1"],
    );
}

/// The failing control: values the documentation excludes are refused, and
/// a refused set leaves the data that was already there.
#[test]
fn teleport_options_reject_invalid_data() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        options:SetTeleportData({ kept = true })
        local ok, err = pcall(function() options:SetTeleportData({ bad = workspace }) end)
        print(ok, err)
        local nested = pcall(function() options:SetTeleportData({ a = { workspace } }) end)
        print(nested)
        local mixed = pcall(function() options:SetTeleportData({ 1, x = 2 }) end)
        print(mixed)
        local callable = pcall(function() options:SetTeleportData(function() end) end)
        print(callable)
        local cyclic = {}
        cyclic.self = cyclic
        print(pcall(function() options:SetTeleportData(cyclic) end))
        print(options:GetTeleportData().kept)
        "#,
        0,
        &[
            "false Teleport data cannot contain Instance",
            "false",
            "false",
            "false",
            "false Teleport data cannot contain itself",
            "true",
        ],
    );
}

#[test]
fn teleport_options_copy_buffers_and_bound_nested_data() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        local bytes = buffer.fromstring("abc")
        options:SetTeleportData({bytes = bytes})
        buffer.writeu8(bytes, 0, 0)
        local first = options:GetTeleportData().bytes
        print(buffer.tostring(first) == "abc")
        buffer.writeu8(first, 1, 0)
        print(buffer.tostring(options:GetTeleportData().bytes) == "abc")
        local deep = {}
        for i = 1, 80 do deep = {deep} end
        print((pcall(function() options:SetTeleportData(deep) end)))
        local repeated = buffer.create(524289)
        print((pcall(function() options:SetTeleportData({repeated, repeated}) end)))
        local wide = table.create(70000, 1)
        print((pcall(function() options:SetTeleportData(wide) end)))
        print(buffer.tostring(options:GetTeleportData().bytes) == "abc")
        "#,
        0,
        &["true", "true", "false", "false", "false", "true"],
    );
}

#[test]
fn teleport_settings_round_trip_and_default_to_nil() {
    expect(
        r#"
        local TeleportService = game:GetService("TeleportService")
        print(TeleportService:GetTeleportSetting("crouch"))
        TeleportService:SetTeleportSetting("crouch", true)
        print(TeleportService:GetTeleportSetting("crouch"))
        TeleportService:SetTeleportSetting("where", Vector3.new(1, 2, 3))
        print(TeleportService:GetTeleportSetting("where"))
        TeleportService:SetTeleportSetting("nested", { list = { 1, "two" }, mode = Enum.Material.Wood })
        local nested = TeleportService:GetTeleportSetting("nested")
        print(nested.list[1], nested.list[2], nested.mode == Enum.Material.Wood)
        TeleportService:SetTeleportSetting("crouch", false)
        print(TeleportService:GetTeleportSetting("crouch"))
        TeleportService:SetTeleportSetting("crouch", nil)
        print(TeleportService:GetTeleportSetting("crouch"))
        "#,
        0,
        &["nil", "true", "1, 2, 3", "1 two true", "false", "nil"],
    );
}

#[test]
fn teleport_settings_copy_values_in_and_out() {
    expect(
        r#"
        local TeleportService = game:GetService("TeleportService")
        local bytes = buffer.fromstring("abc")
        TeleportService:SetTeleportSetting("k", { bytes = bytes })
        buffer.writeu8(bytes, 0, 0)
        local first = TeleportService:GetTeleportSetting("k")
        print(buffer.tostring(first.bytes) == "abc")
        buffer.writeu8(first.bytes, 1, 0)
        print(buffer.tostring(TeleportService:GetTeleportSetting("k").bytes) == "abc")
        first.extra = true
        print(TeleportService:GetTeleportSetting("k").extra)
        "#,
        0,
        &["true", "true", "nil"],
    );
}

#[test]
fn teleport_settings_reject_invalid_data() {
    expect(
        r#"
        local TeleportService = game:GetService("TeleportService")
        TeleportService:SetTeleportSetting("kept", 1)
        print(pcall(function() TeleportService:SetTeleportSetting("kept", workspace) end))
        print(pcall(function() TeleportService:SetTeleportSetting("kept", function() end) end))
        print(pcall(function() TeleportService:SetTeleportSetting("kept", { 1, x = 2 }) end))
        local cyclic = {}
        cyclic.self = cyclic
        print(pcall(function() TeleportService:SetTeleportSetting("kept", cyclic) end))
        print(pcall(function() TeleportService:GetTeleportSetting({}) end))
        print(pcall(function() TeleportService:GetTeleportSetting() end))
        print(TeleportService:GetTeleportSetting("kept"))
        "#,
        0,
        &[
            "false Teleport data cannot contain Instance",
            "false Teleport data cannot contain function",
            "false Teleport data tables cannot mix array and dictionary keys",
            "false Teleport data cannot contain itself",
            "false invalid argument #1 to 'GetTeleportSetting' (string expected, got table)",
            "false Argument 1 missing or nil",
            "1",
        ],
    );
}

#[test]
fn teleport_settings_are_isolated_between_sessions() {
    let clock = || Clock::Fixed { step: 1.0 / 60.0 };
    let first = Runtime::new(Dom::new(), clock()).unwrap();
    first
        .run_source(
            "Workspace.Script",
            r#"
            local TeleportService = game:GetService("TeleportService")
            TeleportService:SetTeleportSetting("who", "first")
            print("first", TeleportService:GetTeleportSetting("who"))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(finish(&first, 0), ["first first"]);

    let second = Runtime::new(Dom::new(), clock()).unwrap();
    second
        .run_source(
            "Workspace.Script",
            r#"
            local TeleportService = game:GetService("TeleportService")
            print("second", TeleportService:GetTeleportSetting("who"))
            TeleportService:SetTeleportSetting("who", "second")
            print("second", TeleportService:GetTeleportSetting("who"))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(finish(&second, 0), ["second nil", "second second"]);

    first
        .run_source(
            "Workspace.Script",
            r#"
            print("first again", game:GetService("TeleportService"):GetTeleportSetting("who"))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(finish(&first, 0), ["first again first"]);
}

#[test]
fn set_teleport_gui_keeps_the_loading_gui_without_faking_arrival() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local TeleportService = game:GetService("TeleportService")
        local gui = Instance.new("ScreenGui")
        print("before", TeleportService:GetArrivingTeleportGui())
        local a, b = TeleportService:SetTeleportGui(gui)
        print("set", a, b)
        print("after", TeleportService:GetArrivingTeleportGui())
        print("parent", gui.Parent)
        local other = Instance.new("ScreenGui")
        print("replace", TeleportService:SetTeleportGui(other))
        gui:Destroy()
        other:Destroy()
        print("destroyed", TeleportService:GetArrivingTeleportGui())
        print(pcall(function() TeleportService:SetTeleportGui() end))
        print(pcall(function() TeleportService:SetTeleportGui("gui") end))
        print(pcall(function() TeleportService:SetTeleportGui(nil) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "before nil",
            "set nil nil",
            "after nil",
            "parent nil",
            "replace",
            "destroyed nil",
            "false Argument 1 missing or nil",
            "false Unable to cast value to Object",
            "false Argument 1 missing or nil",
        ]
    );
}

#[test]
fn remote_teleport_calls_still_report_unimplemented() {
    expect(
        r#"
        local TeleportService = game:GetService("TeleportService")
        for _, call in {
            function() TeleportService:Teleport(1) end,
            function() TeleportService:TeleportAsync(1, {}) end,
            function() TeleportService:ReserveServer(1) end,
        } do
            local ok, err = pcall(call)
            print(ok, err)
        end
        "#,
        0,
        &[
            "false TeleportService:Teleport is not implemented in Rook yet",
            "false TeleportService:TeleportAsync is not implemented in Rook yet",
            "false TeleportService:ReserveServer is not implemented in Rook yet",
        ],
    );
}
