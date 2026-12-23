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

/// Measured in Studio (2026-12-20): a nil argument errors and the data
/// already stored stays.
#[test]
fn teleport_options_reject_nil_and_keep_data() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        options:SetTeleportData({ kept = true })
        print(pcall(function() options:SetTeleportData(nil) end))
        print(pcall(function() options:SetTeleportData() end))
        print(options:GetTeleportData().kept)
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Argument 1 missing or nil",
            "true",
        ],
    );
}

/// The failing control: cyclic data is refused, and a refused set leaves the
/// data that was already there. Studio accepted Instances, functions and
/// mixed-key tables locally (2026-12-20), so those are not refused.
#[test]
fn teleport_options_reject_cyclic_data() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        options:SetTeleportData({ kept = true })
        local cyclic = {}
        cyclic.self = cyclic
        print(pcall(function() options:SetTeleportData(cyclic) end))
        print(pcall(function() options:SetTeleportData({ a = { cyclic } }) end))
        print(options:GetTeleportData().kept)
        "#,
        0,
        &[
            "false Teleport data cannot contain itself",
            "false Teleport data cannot contain itself",
            "true",
        ],
    );
}

/// Measured in Studio (2026-12-20): the local setter keeps functions and
/// Instances, and a mixed-key table keeps only its array part. A teleport
/// itself would still drop what it can't carry.
#[test]
fn teleport_options_keep_local_variant_values() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        options:SetTeleportData({ 1, x = 2 })
        local mixed = options:GetTeleportData()
        print(mixed[1], mixed.x)
        local callable = function() return 1 end
        options:SetTeleportData(callable)
        print(typeof(options:GetTeleportData()), options:GetTeleportData() == callable)
        options:SetTeleportData(workspace)
        print(typeof(options:GetTeleportData()), options:GetTeleportData() == workspace)
        options:SetTeleportData({ inner = { 1, y = 2 }, f = callable, i = workspace })
        local nested = options:GetTeleportData()
        print(nested.inner[1], nested.inner.y, nested.f == callable, nested.i == workspace)
        "#,
        0,
        &["1 nil", "function true", "Instance true", "1 nil true true"],
    );
}

#[test]
fn teleport_options_drop_mixed_named_fields() {
    expect(
        r#"
        local o = Instance.new("TeleportOptions")
        for i, t in ipairs({{1, 2}, {x = 2}, {1, x = 2}, {x = 2, 1}, {nested = {1, x = 2}}}) do
            o:SetTeleportData(t)
            local v = o:GetTeleportData()
            v = v.nested or v
            print(i, v[1], v[2], v.x)
        end
        o:Destroy()
        "#,
        0,
        &[
            "1 1 2 nil",
            "2 nil nil 2",
            "3 1 nil nil",
            "4 1 nil nil",
            "5 1 nil nil",
        ],
    );
}

#[test]
fn teleport_options_copy_mixed_tables_are_isolated() {
    expect(
        r#"
        local options = Instance.new("TeleportOptions")
        local source = { 1, 2, x = 3 }
        options:SetTeleportData(source)
        source[1] = 9
        source.x = 8
        local got = options:GetTeleportData()
        print(got[1], got[2], got.x)
        got[1] = 7
        print(options:GetTeleportData()[1])
        local outer = { nested = { 3, y = 4 } }
        options:SetTeleportData(outer)
        outer.nested[1] = 9
        outer.nested.y = 8
        local nested = options:GetTeleportData().nested
        print(nested[1], nested[2], nested.y)
        nested[1] = 7
        print(options:GetTeleportData().nested[1])
        options:SetTeleportData({ list = { 1, 2 }, dict = { a = 1, b = 2 }, mixed = { 1, c = 2 } })
        local kept = options:GetTeleportData()
        print(kept.list[1], kept.list[2], kept.dict.a, kept.dict.b, kept.mixed[1], kept.mixed.c)
        "#,
        0,
        &["1 2 nil", "1", "3 nil nil", "3", "1 2 1 2 1 nil"],
    );
}

/// The copy probe recorded in Studio (2026-12-20): input and output stay
/// isolated and a nil set errors without clearing.
#[test]
fn teleport_options_copy_probe_matches_studio() {
    expect(
        r#"
        local p = Instance.new("TeleportOptions")
        local t = { nested = { n = 1 } }
        p:SetTeleportData(t)
        t.nested.n = 2
        print(p:GetTeleportData().nested.n)
        local x = p:GetTeleportData()
        x.nested.n = 3
        print(p:GetTeleportData().nested.n)
        print(pcall(function() p:SetTeleportData(nil) end))
        print(typeof(p:GetTeleportData()))
        "#,
        0,
        &["1", "1", "false Argument 1 missing or nil", "table"],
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
        print(select(2, pcall(TeleportService.SetTeleportSetting, TeleportService, "crouch", nil)))
        print(TeleportService:GetTeleportSetting("crouch"))
        "#,
        0,
        &[
            "nil",
            "true",
            "1, 2, 3",
            "1 two true",
            "false",
            "Argument 2 missing or nil",
            "false",
        ],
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
fn teleport_settings_refuse_cycles_and_a_missing_key() {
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
        print(#TeleportService:GetTeleportSetting("kept"))
        "#,
        0,
        &[
            "true",
            "true",
            "true",
            "false Teleport data cannot contain itself",
            "true",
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
            "true",
        ]
    );
}

#[test]
fn remote_teleport_calls_check_their_arguments_and_stay_offline() {
    let members = [
        ("Teleport", "int64"),
        ("TeleportAsync", "int64"),
        ("ReserveServer", "int64"),
        ("ReserveServerAsync", "int64"),
        ("TeleportPartyAsync", "int64"),
        ("TeleportToPlaceInstance", "int64"),
        ("TeleportToPrivateServer", "int64"),
        ("TeleportToSpawnByName", "int64"),
        ("GetPlayerPlaceInstanceAsync", "User"),
        ("PromptExperienceDetailsAsync", "Object"),
    ];
    let mut source = String::from("local s = game:GetService(\"TeleportService\")\n");
    let mut lines = Vec::new();
    for (name, kind) in members {
        source.push_str(&format!(
            "print(pcall(s.{name}, s))\nprint(pcall(s.{name}, s, {{ \"not a number\" }}))\n"
        ));
        let given = if kind == "Object" { "value" } else { "Array" };
        lines.push("false Argument 1 missing or nil".to_owned());
        lines.push(format!("false Unable to cast {given} to {kind}"));
    }
    source.push_str("print(pcall(s.ReserveServer, s, 1))\n");
    lines.push(
        "false TeleportService:ReserveServer requires Roblox web services and is not available offline"
            .to_owned(),
    );
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    expect(&source, 0, &lines);
}

#[test]
fn teleport_options_sparse_keys_and_rejected_dictionary() {
    expect(
        r#"
        local o = Instance.new("TeleportOptions")
        o:SetTeleportData({nested = {[2]="b", [0]="z", x="v"}})
        local ok = pcall(function() o:SetTeleportData({[true]="yes"}) end)
        local v = o:GetTeleportData().nested
        print(ok, v[2], v["2"], v["0"], v.x)
        o:SetTeleportData({[1]="a", [3]="c", x="v"})
        v = o:GetTeleportData()
        print(v[1], v[3], v["3"], v.x)
        o:Destroy()
        "#,
        0,
        &["false nil b z v", "a nil nil nil"],
    );
}
