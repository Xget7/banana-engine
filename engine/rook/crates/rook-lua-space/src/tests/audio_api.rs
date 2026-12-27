//! VideoPlayer offline behavior (`docs/behavior/audio/video-player.md`):
//! pins, Wires, lifecycle and state. No media is fetched or decoded, so
//! `LoadAsync` cannot load and `Play` never starts.

use crate::space_area::SPACE;
use crate::tests::*;

/// The player probe captured in Studio 0.751 Edit (harness
/// `out/relay-coverage/cycle8/run1` and `run2`, identical): the probe's
/// own script with `log` mapped to `print`.
#[test]
fn video_player_probe_matches_studio() {
    expect(
        r##"
        local function log(name, ...)
            local parts = { name }
            for i = 1, select("#", ...) do table.insert(parts, tostring(select(i, ...))) end
            print(table.concat(parts, " "))
        end
        local function check(name,fn) local ok,v=pcall(fn) log(name,tostring(ok),tostring(v)) end
        check("player",function()
            local p=Instance.new("VideoPlayer")
            check("inputs",function()return table.concat(p:GetInputPins(),",") end)
            check("outputs",function()return table.concat(p:GetOutputPins(),",") end)
            for _,k in {"Output","Video","Audio","Missing"} do check(k,function()return #p:GetConnectedWires(k) end) end
            for _,k in {"IsPlaying","IsLoaded","TimeLength","TimePosition"} do check(k,function()return p[k] end) end
            p:Destroy()
            return "done"
        end)
        "##,
        0,
        &[
            "inputs true ",
            "outputs true Output",
            "Output true 0",
            "Video true 0",
            "Audio true 0",
            "Missing true 0",
            "IsPlaying true false",
            "IsLoaded true false",
            "TimeLength true 0",
            "TimePosition true 0",
            "player true done",
        ],
    );
}

#[test]
fn video_player_pins_wiring_lifecycle_and_state() {
    expect(
        r#"
        local function try(f) local ok, v = pcall(f) return tostring(ok) .. " " .. tostring(v) end
        local p = Instance.new("VideoPlayer")
        print("identity", p.ClassName, p:IsA("VideoPlayer"), p:IsA("Instance"))
        print("defaults", p.IsLoaded, p.IsPlaying, p.Looping, p.PlaybackSpeed,
            p.Resolution, p.TimeLength, p.TimePosition, p.Volume, tostring(p.VideoContent))
        print("pins", #p:GetInputPins(), table.concat(p:GetOutputPins(), ","))
        print("wires", #p:GetConnectedWires("Output"), #p:GetConnectedWires("Input"),
            #p:GetConnectedWires("Missing"))
        print("wires missing", try(function() return p:GetConnectedWires() end))
        local ok, list = pcall(function() return p:GetConnectedWires(1) end)
        print("wires number", ok, ok and #list or list)
        print("auto", try(function() return p.AutoLoadInStudio end),
            try(function() return p.AutoPlayInStudio end))
        print("read only", try(function() p.IsPlaying = true end),
            try(function() p.IsLoaded = true end),
            try(function() p.TimeLength = 1 end),
            try(function() p.Resolution = Vector2.new(1, 2) end))
        p.PlaybackSpeed = 5
        p.Volume = -1
        print("clamped", p.PlaybackSpeed, p.Volume)

        print("load", try(function() return p:LoadAsync() end), p.IsLoaded)
        p.TimePosition = 5
        print("seek", p.TimePosition)
        print("play", p:Play(), p.IsPlaying)
        print("pause", p:Pause(), p.IsPlaying)
        print("unload", p:Unload(), p.IsLoaded, p.IsPlaying, p.TimePosition)

        local ended, looped, failed = 0, 0, 0
        p.DidEnd:Connect(function() ended += 1 end)
        p.DidLoop:Connect(function() looped += 1 end)
        p.PlayFailed:Connect(function() failed += 1 end)
        pcall(p.LoadAsync, p)
        p:Play()
        p:Pause()
        p:Unload()
        print("media events", ended, looped, failed)

        p.Parent = workspace
        local events = {}
        p.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local out = Instance.new("AudioEmitter")
        out.Name = "Out"
        out.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = p
        wire.SourceName = "Output"
        wire.TargetInstance = out
        wire.TargetName = "Input"
        print("connected", wire.Connected, #events, table.concat(events, "|"),
            #p:GetConnectedWires("Output"))

        local p2 = Instance.new("VideoPlayer")
        p2.Parent = workspace
        p2.TimePosition = 2
        print("isolation", #p2:GetConnectedWires("Output"), #p:GetConnectedWires("Output"),
            p.TimePosition, p2.TimePosition)

        wire.SourceName = "Bogus"
        print("invalid pin", wire.Connected, #events, table.concat(events, "|"))
        wire.SourceName = "Output"
        print("rewired", wire.Connected, #events, table.concat(events, "|"))
        wire.Parent = nil
        print("unparented", #events, table.concat(events, "|"))
        wire.Parent = workspace
        print("reparented", #events, table.concat(events, "|"))
        wire:Destroy()
        print("destroyed", #events, table.concat(events, "|"), #p:GetConnectedWires("Output"))
        p:Destroy()
        print("player destroyed", p2.Parent ~= nil, #p2:GetConnectedWires("Output"))
        "#,
        0,
        &[
            "identity VideoPlayer true true",
            "defaults false false false 1 0, 0 0 0 1 Content{SourceType=None}",
            "pins 0 Output",
            "wires 0 0 0",
            "wires missing false Argument 1 missing or nil",
            "wires number true 0",
            "auto false AutoLoadInStudio is not a valid member of VideoPlayer \"VideoPlayer\" false AutoPlayInStudio is not a valid member of VideoPlayer \"VideoPlayer\"",
            "read only false Unable to assign property IsPlaying. Property is read only false Unable to assign property IsLoaded. Property is read only false Unable to assign property TimeLength. Property is read only false Unable to assign property Resolution. Property is read only",
            "clamped 1 0",
            "load false VideoPlayer:loadAsync is not enabled false",
            "seek 5",
            "play nil false",
            "pause nil false",
            "unload nil false false 5",
            "media events 0 0 0",
            "connected true 1 true:Output:Feed:Out 1",
            "isolation 0 1 5 2",
            "invalid pin false 2 true:Output:Feed:Out|false:Output:Feed:Out",
            "rewired true 3 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
            "unparented 4 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out",
            "reparented 5 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
            "destroyed 6 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out 0",
            "player destroyed true 0",
        ],
    );
}

#[test]
fn styled_writes_leave_the_wires_unscanned() {
    use rook_types::counters::{Counter, ENABLED, take_local};
    const { assert!(ENABLED) };
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gui = Instance.new("ScreenGui")
        local frame = Instance.new("Frame", gui)
        local sheet = Instance.new("StyleSheet")
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        rule:SetProperties({ BackgroundTransparency = 0.25, ZIndex = 3 })
        local link = Instance.new("StyleLink", gui)
        link.StyleSheet = sheet
        frame.BackgroundTransparency = 0.75
        task.wait()
        frame:ResetPropertyToDefault("BackgroundTransparency")
        print("reset", frame:GetStyled("BackgroundTransparency"))
        rule:SetProperties({ ZIndex = 5 })
        task.wait()
        print("restyled", frame:GetStyled("ZIndex"))
        "#,
        None,
    )
    .unwrap();
    take_local();
    assert_eq!(finish(&rt, 3), ["reset 0.25", "restyled 5"]);
    assert_eq!(take_local()[Counter::AudioWiringScans], 0);
}

#[test]
fn wires_changed_during_a_suppressed_restyle_update_the_wiring() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let [player, first, second, wire] = {
        let mut w = rt.world_mut();
        let root = w.dom.root();
        let made = ["AudioPlayer", "AudioEmitter", "AudioEmitter", "Wire"]
            .map(|class| w.dom.create_by_name(class).unwrap());
        for &id in &made[..3] {
            w.dom.set_parent(id, Some(root)).unwrap();
        }
        made
    };
    let suppressed = |change: &dyn Fn(&mut Dom)| {
        let start = {
            let mut w = rt.world_mut();
            w.suppress_signals = true;
            let start = w.dom.journal().end();
            change(&mut w.dom);
            start
        };
        crate::runtime::threads::dispatch(rt.lua(), start);
        let mut w = rt.world_mut();
        w.suppress_signals = false;
        let wiring = w.area[SPACE].audio.wiring.borrow().clone().unwrap();
        (wiring.iter())
            .map(|c| (c.wire, c.from, c.to))
            .collect::<Vec<_>>()
    };
    let point = |dom: &mut Dom, property: &str, at| {
        dom.set_property_by_name(wire, property, rook_types::Value::Ref(Some(at)))
            .unwrap();
    };
    let added = suppressed(&|dom| {
        point(dom, "SourceInstance", player.to_ref());
        point(dom, "TargetInstance", first.to_ref());
        dom.set_parent(wire, Some(dom.root())).unwrap();
    });
    assert_eq!(added, [(wire, player, first)]);
    let reconnected = suppressed(&|dom| point(dom, "TargetInstance", second.to_ref()));
    assert_eq!(reconnected, [(wire, player, second)]);
    let removed = suppressed(&|dom| dom.set_parent(wire, None).unwrap());
    assert_eq!(removed, []);
}

#[test]
fn sound_play_starts_inside_an_enabled_playback_region() {
    expect(
        r#"
        local s = Instance.new("Sound")
        s.PlaybackRegion = NumberRange.new(2, 8)
        s.LoopRegion = NumberRange.new(3, 4)
        print(s.PlaybackRegion, s.LoopRegion, s.PlaybackRegionsEnabled)
        s:Play()
        print(s.TimePosition)
        s:Stop()
        s.PlaybackRegionsEnabled = true
        s:Play()
        print(s.TimePosition)
        s.TimePosition = 5
        s:Play()
        print(s.TimePosition)
        "#,
        0,
        &["2 8  3 4  false", "0", "2", "5"],
    );
}

#[test]
fn a_cloned_audio_player_is_neither_playing_nor_ready() {
    expect(
        r#"
        local p = Instance.new("AudioPlayer")
        p.Parent = workspace
        p.TimePosition = 2
        p:Play()
        local c = p:Clone()
        print(p.IsPlaying, c.IsPlaying, c.IsReady, c.TimePosition)
        "#,
        0,
        &["true false false 2"],
    );
}

#[test]
fn a_sound_with_no_id_fires_its_events_only_in_the_data_model() {
    expect(
        r#"
        for _, parent in { false, workspace } do
            local s = Instance.new("Sound")
            s.Parent = parent or nil
            local events = {}
            for _, name in { "Played", "Paused", "Resumed", "Stopped" } do
                s[name]:Connect(function(id) table.insert(events, name .. ":" .. id) end)
            end
            s:Play()
            s:Pause()
            s:Resume()
            s:Stop()
            print(table.concat(events, ","))
        end
        "#,
        0,
        &["", "Played:,Paused:,Resumed:,Stopped:"],
    );
}

#[test]
fn nothing_but_the_other_end_of_the_sound_hears_it() {
    crate::tests::expect(
        r#"
        local part = Instance.new("Part", workspace)
        local emitter = Instance.new("AudioEmitter", part)
        local listener = Instance.new("AudioListener", part)
        local folder = Instance.new("Folder", workspace)
        print(emitter:GetAudibilityFor(listener), emitter:GetAudibilityFor(folder), listener:GetAudibilityFor(folder))
        "#,
        0,
        &["1 0 0"],
    );
}

#[test]
fn a_video_display_takes_wires_only_from_video() {
    expect(
        r#"
            for _, class in { "AudioPlayer", "VideoPlayer" } do
                local wire = Instance.new("Wire")
                wire.SourceInstance = Instance.new(class, workspace)
                wire.TargetInstance = Instance.new("VideoDisplay", workspace)
                wire.Parent = workspace
                print(class, wire.Connected)
            end
        "#,
        1,
        &["AudioPlayer false", "VideoPlayer true"],
    );
}

#[test]
fn volume_is_kept_within_zero_to_ten() {
    let out = run(
        r#"
        local f = Instance.new("VideoFrame")
        local changed = {}
        f.Changed:Connect(function(name)
            if name == "Volume" then table.insert(changed, tostring(f.Volume)) end
        end)
        f.Volume = 5
        changed = {}
        local function put(v)
            local ok = pcall(function() f.Volume = v end)
            print(tostring(v), ok, f.Volume)
        end
        for _, v in {-100, -1, -0.01, 0, 3, 5, 10, 11, 100, 10000, "2", false, "invalid"} do
            put(v)
        end
        print("changed", table.concat(changed, ","))
        local p = Instance.new("VideoPlayer")
        p.Volume = 4
        print("player", p.Volume)
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "-100 true 0",
            "-1 true 0",
            "-0.01 true 0",
            "0 true 0",
            "3 true 3",
            "5 true 5",
            "10 true 10",
            "11 true 10",
            "100 true 10",
            "10000 true 10",
            "2 true 2",
            "false true 0",
            "invalid true 0",
            "changed 0,3,5,10,2,0",
            "player 3",
        ]
    );
}
