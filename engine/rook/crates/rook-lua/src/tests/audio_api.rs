//! VideoPlayer offline behavior (`docs/behavior/audio/video-player.md`):
//! pins, Wires, lifecycle and state. No media is fetched or decoded, so
//! `LoadAsync` cannot load and `Play` never starts.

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

        print("load", p:LoadAsync().Name, p.IsLoaded)
        p.TimePosition = 5
        print("seek", p.TimePosition)
        print("play", p:Play(), p.IsPlaying)
        print("pause", p:Pause(), p.IsPlaying)
        print("unload", p:Unload(), p.IsLoaded, p.IsPlaying, p.TimePosition)

        local ended, looped, failed = 0, 0, 0
        p.DidEnd:Connect(function() ended += 1 end)
        p.DidLoop:Connect(function() looped += 1 end)
        p.PlayFailed:Connect(function() failed += 1 end)
        p:LoadAsync()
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
            "load Failure false",
            "seek 5",
            "play nil false",
            "pause nil false",
            "unload nil false false 0",
            "media events 0 0 0",
            "connected true 1 true:Output:Feed:Out 1",
            "isolation 0 1 0 2",
            "invalid pin false 2 true:Output:Feed:Out|false:Output:Feed:Out",
            "rewired true 3 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
            "unparented 4 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out",
            "reparented 5 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
            "destroyed 6 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out 0",
            "player destroyed true 0",
        ],
    );
}
