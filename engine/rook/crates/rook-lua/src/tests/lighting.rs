use crate::tests::*;

/// Setting the time any of three ways reports `ClockTime` and `TimeOfDay`
/// both, and a change under a second neither (Studio 0.748, conformance
/// case `lighting/clock`).
#[test]
fn every_way_of_setting_the_time_reports_both_properties() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        L.TimeOfDay = "14:00:00"
        task.wait()
        local seen = {}
        L.Changed:Connect(function(name) table.insert(seen, name) end)
        L:GetPropertyChangedSignal("ClockTime"):Connect(function() table.insert(seen, "signal") end)
        local function report()
            task.wait()
            print(table.concat(seen, ","))
            table.clear(seen)
        end
        L.ClockTime = 10
        report()
        L.TimeOfDay = "11:00:00"
        report()
        L:SetMinutesAfterMidnight(12 * 60)
        report()
        L.ClockTime = 12.00005
        report()
        "#,
        10,
        &[
            "ClockTime,signal,TimeOfDay",
            "ClockTime,signal,TimeOfDay",
            "ClockTime,signal,TimeOfDay",
            "",
        ],
    );
}

/// Every way of setting the time fires `TimeOfDay`'s own property signal
/// as well as `ClockTime`'s, a sub-second change fires neither, and an
/// unknown property name is refused (conformance case `lighting/clock`).
#[test]
fn time_of_day_signal_fires_for_every_way_of_setting_the_time() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        L.TimeOfDay = "14:00:00"
        task.wait()
        local seen = {}
        local connections = {
            L:GetPropertyChangedSignal("ClockTime"):Connect(function() table.insert(seen, "ClockTime") end),
            L:GetPropertyChangedSignal("TimeOfDay"):Connect(function() table.insert(seen, "TimeOfDay") end),
        }
        local function report(label)
            task.wait()
            table.sort(seen)
            print(label, table.concat(seen, ","))
            table.clear(seen)
        end
        L.ClockTime = 10
        report("ClockTime")
        L.TimeOfDay = "11:00:00"
        report("TimeOfDay")
        L:SetMinutesAfterMidnight(12 * 60)
        report("SetMinutesAfterMidnight")
        L.ClockTime = 12.00005
        report("under a second")
        for _, connection in connections do
            connection:Disconnect()
        end
        print(pcall(function() return L:GetPropertyChangedSignal("Nope") end))
        "#,
        10,
        &[
            "ClockTime ClockTime,TimeOfDay",
            "TimeOfDay ClockTime,TimeOfDay",
            "SetMinutesAfterMidnight ClockTime,TimeOfDay",
            "under a second ",
            "false Nope is not a valid property name.",
        ],
    );
}

/// `Technology` is deprecated, non-scriptable and RobloxScriptSecurity on
/// both read and write (Creator Hub), so a game script reaches neither.
#[test]
fn technology_is_restricted_to_roblox_scripts() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        print(pcall(function() return L.Technology end))
        print(pcall(function() L.Technology = Enum.Technology.Future end))
        "#,
        0,
        &[
            "false The current thread cannot read 'Technology' (lacking capability RobloxScript)",
            "false The current thread cannot write 'Technology' (lacking capability RobloxScript)",
        ],
    );
}

/// `ExtendLightRangeTo120` is an unused, non-scriptable rollout property
/// hidden in Studio (Creator Hub), so scripts can neither read nor write it.
#[test]
fn extend_light_range_is_not_a_scriptable_member() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        print(pcall(function() return L.ExtendLightRangeTo120 end))
        print(pcall(function() L.ExtendLightRangeTo120 = true end))
        "#,
        0,
        &[
            "false ExtendLightRangeTo120 is not a valid member of Lighting \"Lighting\"",
            "false ExtendLightRangeTo120 is not a valid member of Lighting \"Lighting\"",
        ],
    );
}

#[test]
fn lighting_changed_reports_sky_changes_with_its_flag() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        local sky = Instance.new("Sky")
        local atmosphere = Instance.new("Atmosphere")
        local seen = {}
        L.LightingChanged:Connect(function(skyChanged)
            table.insert(seen, tostring(skyChanged))
        end)
        local function report(label)
            task.wait()
            print(label, table.concat(seen, ","))
            table.clear(seen)
        end
        L.ClockTime = 10
        report("clock")
        L.Brightness = 3
        report("brightness")
        sky.SkyboxBk = "rbxassetid://1"
        report("sky outside Lighting")
        sky.Parent = L
        report("sky added")
        sky.SkyboxBk = "rbxassetid://2"
        report("sky image")
        sky.SkyboxOrientation = Vector3.new(0, 90, 0)
        report("sky orientation")
        atmosphere.Parent = L
        report("atmosphere added")
        atmosphere.Density = 0.5
        report("atmosphere density")
        sky.Parent = nil
        report("sky removed")
        sky.Parent = L
        report("sky readded")
        sky:Destroy()
        report("sky destroyed")
        "#,
        40,
        &[
            "clock false",
            "brightness false",
            "sky outside Lighting ",
            "sky added true",
            "sky image true",
            "sky orientation false",
            "atmosphere added ",
            "atmosphere density false",
            "sky removed true",
            "sky readded true",
            "sky destroyed true",
        ],
    );
}

#[test]
fn lighting_changed_skips_excluded_properties_and_no_op_writes() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        local seen = {}
        L.LightingChanged:Connect(function(skyChanged)
            table.insert(seen, tostring(skyChanged))
        end)
        local function report(label)
            task.wait()
            print(label, table.concat(seen, ","))
            table.clear(seen)
        end
        L.GlobalShadows = not L.GlobalShadows
        report("global shadows")
        L.FogColor = Color3.new(1, 0, 0)
        report("fog color")
        L.FogStart = 100
        report("fog start")
        L.FogEnd = 500
        report("fog end")
        L.Brightness = L.Brightness
        report("same brightness")
        L.ClockTime = L.ClockTime
        report("same clock")
        L.TimeOfDay = L.TimeOfDay
        report("same time of day")
        L.ClockTime = 11
        report("clock")
        "#,
        20,
        &[
            "global shadows ",
            "fog color ",
            "fog start ",
            "fog end ",
            "same brightness ",
            "same clock ",
            "same time of day ",
            "clock false",
        ],
    );
}

#[test]
fn deferred_lighting_changed_runs_later_and_its_disconnect_drops_it() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().signal_behavior = SignalBehavior::Deferred;
    rt.run_source(
        "Workspace.Script",
        r#"
        local L = game:GetService("Lighting")
        local dropped = L.LightingChanged:Connect(function(v) print("dropped", v) end)
        L.LightingChanged:Connect(function(v) print("kept", v) end)
        L.Brightness = 3
        print("before wait")
        dropped:Disconnect()
        "#,
        None,
    )
    .unwrap();
    for _ in 0..2 {
        step(&rt);
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["before wait", "kept false"]);
}

#[test]
fn lighting_changed_is_isolated_to_lighting_and_each_connection() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        local ws = game:GetService("Workspace")
        local folder = Instance.new("Folder")
        folder.Parent = L
        local sky = Instance.new("Sky")
        sky.Parent = folder
        local seen = {}
        local first = L.LightingChanged:Connect(function(v)
            table.insert(seen, "first:" .. tostring(v))
        end)
        L.LightingChanged:Connect(function(v)
            table.insert(seen, "second:" .. tostring(v))
        end)
        local function report(label)
            task.wait()
            table.sort(seen)
            print(label, table.concat(seen, ","))
            table.clear(seen)
        end
        sky.SkyboxBk = "rbxassetid://1"
        report("nested sky")
        sky.Parent = ws
        report("moved out")
        sky.SkyboxBk = "rbxassetid://2"
        report("workspace sky")
        first:Disconnect()
        L.Brightness = 3
        report("one connection")
        "#,
        20,
        &[
            "nested sky ",
            "moved out ",
            "workspace sky ",
            "one connection second:false",
        ],
    );
}

/// A `TimeOfDay` that doesn't read raises Studio's error and keeps the old
/// time; one that does reads back normalized.
#[test]
fn time_of_day_reads_back_normalized_or_is_refused() {
    expect(
        r#"
        local L = game:GetService("Lighting")
        L.TimeOfDay = "-1:2"
        print(L.TimeOfDay, L.ClockTime)
        print(pcall(function() L.TimeOfDay = "8h" end))
        print(pcall(function() L.TimeOfDay = "" end))
        print(L.TimeOfDay)
        "#,
        0,
        &[
            "22:58:00 22.96666717529297",
            "false bad lexical cast: source type value could not be interpreted as target",
            "false invalid string position",
            "22:58:00",
        ],
    );
}
