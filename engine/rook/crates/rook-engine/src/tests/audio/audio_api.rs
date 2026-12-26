//! The audio API on a client: its default listener, scheduled `Play`,
//! analyzers measuring what reaches them, and listeners hearing emitters
//! by distance.

use super::sounds::tone_options;
use crate::tests::*;

#[test]
fn client_graph_listeners_and_analyzers() {
    let options = tone_options("audio-api");
    let mut server = DataModel::new(&options).unwrap();
    {
        let mut w = server.runtime.world_mut();
        let ss = w.dom.find_service("SoundService").unwrap();
        // ListenerLocation Camera, as Studio's Baseplate has it.
        w.dom
            .set_property_by_name(ss, "DefaultListenerLocation", Value::Enum(3))
            .unwrap();
    }
    let first = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        first,
        "LocalScript",
        "Graph",
        r#"
        local SS = game:GetService('SoundService')
        local function wire(a, b)
            local w = Instance.new('Wire') w.SourceInstance = a w.TargetInstance = b w.Parent = workspace
        end
        local function part(z)
            local p = Instance.new('Part') p.Anchored = true p.CFrame = CFrame.new(0, 500, z)
            p.Parent = workspace return p
        end
        local p = Instance.new('AudioPlayer') p.Asset = 'rbxasset://sounds/tone.wav'
        p.Looping = true p.Volume = 0.5 p.Parent = workspace
        local direct = Instance.new('AudioAnalyzer') direct.Parent = workspace
        wire(p, direct)
        local em = Instance.new('AudioEmitter') em.AudioInteractionGroup = 'test' em.Parent = part(-20)
        local li = Instance.new('AudioListener') li.AudioInteractionGroup = 'test' li.Parent = part(0)
        local heard = Instance.new('AudioAnalyzer') heard.Parent = workspace
        wire(p, em) wire(li, heard)
        while not p.IsReady do task.wait() end
        local id = p:Play(SS:GetMixerTime() + 0.2)
        print('scheduled', typeof(id), p.IsPlaying)
        task.wait(0.4)
        print('playing', p.IsPlaying)
        task.wait(0.3)
        print('direct', direct.PeakLevel > 0.29 and direct.PeakLevel < 0.3, direct.RmsLevel > 0.1)
        print('heard', math.floor(heard.PeakLevel / direct.PeakLevel * 1000 + 0.5) / 1000,
            em:GetAudibilityFor(li), #direct:GetSpectrum())
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.2);
    let client = session.client(index).unwrap();
    let log = lines(client);
    for line in [
        "scheduled number false",
        "playing true",
        "direct true true",
        "heard 0.2 0.20000000298023224 512",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }

    // The default listener: under the camera, wired to an output under
    // SoundService, which the mixer hears.
    let camera = client.current_camera().unwrap();
    let dom = &client.runtime.world().dom;
    assert!(
        dom.find_first_child(camera, "AudioListener", false)
            .is_some()
    );
    let ss = dom.find_service("SoundService").unwrap();
    let output = dom
        .find_first_child(ss, "AudioDeviceOutput", false)
        .unwrap();
    let graph = client.audio_graph();
    assert!(graph.has_output());
    assert!(graph.wires.iter().any(|w| w.to == output));
}

/// A splitter's channel pin wired into an AudioChannelMixer's channel pin
/// carries sound (the mixer wasn't wired at all), and the graph keeps which
/// channel each end of the wire is.
#[test]
fn channel_splitter_into_mixer() {
    let options = tone_options("audio-api-channels");
    let mut server = DataModel::new(&options).unwrap();
    let first = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        first,
        "LocalScript",
        "Graph",
        r#"
        local function wire(a, b, from, to)
            local w = Instance.new('Wire') w.SourceInstance = a w.TargetInstance = b
            if from then w.SourceName = from end
            if to then w.TargetName = to end
            w.Parent = workspace
            return w
        end
        local p = Instance.new('AudioPlayer') p.Asset = 'rbxasset://sounds/tone.wav'
        p.Looping = true p.Parent = workspace
        local split = Instance.new('AudioChannelSplitter') split.Parent = workspace
        local mix = Instance.new('AudioChannelMixer') mix.Parent = workspace
        local heard = Instance.new('AudioAnalyzer') heard.Parent = workspace
        wire(p, split)
        local across = wire(split, mix, 'Left', 'Right')
        wire(mix, heard)
        print('connected', across.Connected, #mix:GetInputPins())
        while not p.IsReady do task.wait() end
        p:Play()
        task.wait(0.3)
        print('heard', heard.PeakLevel > 0.1)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.8);
    let client = session.client(index).unwrap();
    let log = lines(client);
    for line in ["connected true 13", "heard true"] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let graph = client.audio_graph();
    assert!(graph.wires.iter().any(|w| {
        w.from_channel == Some(rook_audio::graph::Channel::Left)
            && w.to_channel == Some(rook_audio::graph::Channel::Right)
    }));
}

#[test]
fn autoplay_starts_a_player_that_enters_the_data_model_with_it_set() {
    let options = tone_options("audio-autoplay");
    let mut server = DataModel::new(&options).unwrap();
    let first = service(&server, "ReplicatedFirst");
    let script = r#"
        local side = game:GetService('RunService'):IsServer() and 'server' or 'client'
        local function make(early)
            local p = Instance.new('AudioPlayer')
            p.Asset = 'rbxasset://sounds/tone.wav'
            p.Looping = true
            if early then p.AutoPlay = true end
            p.Parent = workspace
            p.AutoPlay = true
            return p
        end
        local before, after = make(true), make(false)
        task.wait(0.3)
        print(side, before.IsPlaying, after.IsPlaying)
        "#;
    add_script(&server, "ServerScriptService", "Auto", script);
    add_under(&server, first, "LocalScript", "AutoClient", script);
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.0);
    for (model, line) in [
        (session.server(), "server true false"),
        (session.client(index).unwrap(), "client true false"),
    ] {
        let log = lines(model);
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
}

/// `AudioPlayer:GetWaveformAsync`: a loaded clip's waveform sampled over a
/// `NumberRange` on a client, and nothing on a server; unloaded or failed
/// clips give an empty table, and bad arguments or a player outside the
/// DataModel raise.
#[test]
fn waveform_samples_a_loaded_clip() {
    let options = tone_options("audio-waveform");
    let mut server = DataModel::new(&options).unwrap();
    let first = service(&server, "ReplicatedFirst");
    add_script(
        &server,
        "ServerScriptService",
        "WaveServer",
        r#"
        local p = Instance.new('AudioPlayer')
        p.Asset = 'rbxasset://sounds/tone.wav'
        p.Parent = workspace
        for _ = 1, 100 do
            if p.IsReady then break end
            task.wait(0.05)
        end
        print('server', p.IsReady, #p:GetWaveformAsync(NumberRange.new(0, 1), 8))
        "#,
    );
    add_under(
        &server,
        first,
        "LocalScript",
        "Wave",
        r#"
        local p = Instance.new('AudioPlayer')
        p.Asset = 'rbxasset://sounds/tone.wav'
        print('outside', pcall(function() return p:GetWaveformAsync(NumberRange.new(0, 1), 4) end))
        p.Parent = workspace
        for _ = 1, 100 do
            if p.IsReady then break end
            task.wait(0.05)
        end
        local w = p:GetWaveformAsync(NumberRange.new(0.00475, 1), 8)
        local lo, hi = math.huge, -math.huge
        for _, v in w do lo = math.min(lo, v); hi = math.max(hi, v) end
        print('values', p.IsReady, #w, lo >= -1 and hi <= 1, hi > 0.55 and hi < 0.61)
        print('zero', #p:GetWaveformAsync(NumberRange.new(0, 1), 0))
        print('counts', #p:GetWaveformAsync(NumberRange.new(0, 1), 2.7), #p:GetWaveformAsync(NumberRange.new(0, 0.5), 100000))
        local okBack, backErr = pcall(function() return p:GetWaveformAsync(NumberRange.new(1, 0), 4) end)
        print('backwards', okBack, backErr)
        print('outside clip', #p:GetWaveformAsync(NumberRange.new(5, 6), 4))
        local ok, err = pcall(function() return p:GetWaveformAsync('x', 4) end)
        print('bad range', ok, err)
        local ok2, err2 = pcall(function() return p:GetWaveformAsync(NumberRange.new(0, 1), 'x') end)
        print('bad samples', ok2, err2)
        p.Asset = 'rbxasset://sounds/nope.ogg'
        task.wait()
        print('failed', p.IsReady, #p:GetWaveformAsync(NumberRange.new(0, 1), 4))
        p.Asset = 'rbxasset://sounds/tone.wav'
        for _ = 1, 100 do
            if p.IsReady then break end
            task.wait(0.05)
        end
        print('loaded again', p.IsReady, #p:GetWaveformAsync(NumberRange.new(0, 1), 4))
        p.Parent = nil
        task.wait()
        print('left tree', p.IsReady, pcall(function() return p:GetWaveformAsync(NumberRange.new(0, 1), 4) end))
        print('left tree range', pcall(function() return p:GetWaveformAsync('x', 4) end))
        print('left tree samples', pcall(function() return p:GetWaveformAsync(NumberRange.new(0, 1), 'x') end))
        local late = Instance.new('AudioPlayer')
        late.AutoLoad = false
        late.Asset = 'rbxasset://sounds/tone.wav'
        late.Parent = workspace
        task.wait()
        print('late before', late.IsReady, #late:GetWaveformAsync(NumberRange.new(0, 1), 4))
        late:Play()
        for _ = 1, 100 do
            if late.IsReady then break end
            task.wait(0.05)
        end
        print('late after', late.IsReady, #late:GetWaveformAsync(NumberRange.new(0, 1), 4))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.2);
    let server_log = lines(session.server());
    assert!(
        server_log.contains(&"server true 0".to_owned()),
        "{server_log:?}"
    );
    let client_log = lines(session.client(index).unwrap());
    assert!(
        client_log.contains(&"values true 8 true true".to_owned()),
        "{client_log:?}"
    );
    assert!(client_log.contains(&"zero 0".to_owned()), "{client_log:?}");
    assert!(
        client_log.contains(&"counts 3 8190".to_owned()),
        "{client_log:?}"
    );
    assert!(
        client_log.contains(&"backwards false NumberRange: invalid range".to_owned()),
        "{client_log:?}"
    );
    assert!(
        client_log.contains(&"outside clip 0".to_owned()),
        "{client_log:?}"
    );
    assert!(
        client_log.iter().any(|l| l.starts_with("bad range false")),
        "{client_log:?}"
    );
    assert!(
        client_log
            .iter()
            .any(|l| l.starts_with("bad samples false")),
        "{client_log:?}"
    );
    assert!(
        client_log.contains(&"failed false 0".to_owned()),
        "{client_log:?}"
    );
    assert!(
        client_log.contains(&"loaded again true 4".to_owned()),
        "{client_log:?}"
    );
    for line in [
        "outside false GetWaveformAsync cannot be called on AudioPlayers that are not in a DataModel",
        "left tree false false GetWaveformAsync cannot be called on AudioPlayers that are not in a DataModel",
        "left tree range false GetWaveformAsync cannot be called on AudioPlayers that are not in a DataModel",
        "left tree samples false Unable to cast string to int",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
    assert!(
        client_log.contains(&"late before false 0".to_owned()),
        "{client_log:?}"
    );
    assert!(
        client_log.contains(&"late after true 4".to_owned()),
        "{client_log:?}"
    );
}

/// `AudioFilter:GetGainAt(frequency)`: the gain in decibels at a frequency
/// for each curve, on a server and a client, with bad arguments raising.
/// The archived Studio points are covered in `rook-audio`'s `filter`
/// module; this checks the script API on both sides.
#[test]
fn audio_filter_gain_at() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Filter",
        r#"
        local function fmt(v)
            if math.abs(v) < 0.0005 then v = 0 end
            return string.format('%.3f', v)
        end
        local function near(a, b, tol) return math.abs(a - b) <= tol end
        local T = Enum.AudioFilterType
        local f = Instance.new('AudioFilter')
        print('defaults', f.FilterType, f.Frequency, f.Gain, f.Q, f.Bypass)
        print('peak flat', fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(20)), fmt(f:GetGainAt(20000)))

        f.FilterType = T.Peak
        f.Frequency = 1000
        f.Gain = 6
        f.Q = 2
        print('peak', fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(10)), fmt(f:GetGainAt(100000)))
        print('peak near', near(f:GetGainAt(1000), 6, 1e-4),
            near(f:GetGainAt(10), 0, 0.001), near(f:GetGainAt(100000), 0, 0.001))

        f.FilterType = T.LowShelf
        print('low shelf', fmt(f:GetGainAt(10)), fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(100000)))
        local low_shelf_q = f:GetGainAt(500)
        f.Q = 0.1
        print('low shelf q', low_shelf_q == f:GetGainAt(500))
        f.Q = 2
        f.FilterType = T.HighShelf
        print('high shelf', fmt(f:GetGainAt(10)), fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(100000)))
        local high_shelf_q = f:GetGainAt(500)
        f.Q = 10
        print('high shelf q', high_shelf_q == f:GetGainAt(500))

        f.Gain = 0
        f.Q = math.sqrt(2) / 2
        f.FilterType = T.Lowpass12dB
        print('lp12', fmt(f:GetGainAt(10)), fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(2000)), fmt(f:GetGainAt(4000)))
        f.FilterType = T.Highpass12dB
        print('hp12', fmt(f:GetGainAt(100000)), fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(500)))
        f.FilterType = T.Lowpass24dB
        print('lp24 cutoff', fmt(f:GetGainAt(1000)))
        f.FilterType = T.Lowpass48dB
        print('lp48 cutoff', fmt(f:GetGainAt(1000)))
        f.FilterType = T.Highpass24dB
        print('hp24 cutoff', fmt(f:GetGainAt(1000)))
        f.FilterType = T.Highpass48dB
        print('hp48 cutoff', fmt(f:GetGainAt(1000)))

        f.Frequency = 20
        local function slope(kind)
            f.FilterType = kind
            return f:GetGainAt(2000) - f:GetGainAt(4000)
        end
        print('slopes', fmt(slope(T.Lowpass6dB)), fmt(slope(T.Lowpass12dB)),
            fmt(slope(T.Lowpass24dB)), fmt(slope(T.Lowpass48dB)))
        f.FilterType = T.Lowpass6dB
        local lp6q = f:GetGainAt(1000)
        f.Q = 10
        f.Gain = 20
        print('lp6 fixed', lp6q == f:GetGainAt(1000))

        f.Frequency = 1000
        f.Q = 2
        f.Gain = 0
        f.FilterType = T.Bandpass
        print('bandpass', fmt(f:GetGainAt(1000)), fmt(f:GetGainAt(100)), fmt(f:GetGainAt(10000)))
        local band = f:GetGainAt(1500)
        f.Gain = 12
        print('bandpass gain', f:GetGainAt(1500) == band, fmt(f:GetGainAt(1000)))
        f.FilterType = T.Notch
        local notch = f:GetGainAt(1000)
        print('notch', notch <= -80, fmt(f:GetGainAt(100)), fmt(f:GetGainAt(10000)))

        f.FilterType = T.Lowpass12dB
        f.Q = math.sqrt(2) / 2
        f.Gain = 0
        local at_neg = f:GetGainAt(-2000)
        print('edges', fmt(f:GetGainAt(0)), at_neg == f:GetGainAt(2000),
            f:GetGainAt(math.huge) == f:GetGainAt(50000), f:GetGainAt(0 / 0) ~= f:GetGainAt(0))

        f.FilterType = T.Peak
        f.Gain = 6
        f.Q = 2
        local by_default = f:GetGainAt(1000)
        f.Bypass = true
        print('bypass', fmt(f:GetGainAt(1000)), f:GetGainAt(1000) == by_default)

        local ok, err = pcall(function() return f:GetGainAt() end)
        print('missing', ok, err)
        local ok_nil, err_nil = pcall(function() return f:GetGainAt(nil) end)
        print('nil', ok_nil, err_nil)
        local ok_bad, err_bad = pcall(function() return f:GetGainAt('x') end)
        print('bad', ok_bad, err_bad)
        local first = f:GetGainAt(1000)
        f:GetGainAt(200)
        f:GetGainAt(5000)
        print('repeat', first == f:GetGainAt(1000), f.FilterType == T.Peak,
            f.Frequency, f.Gain, f.Q)
        "#,
    );
    add_local_script(
        &server,
        "FilterClient",
        r#"
        local f = Instance.new('AudioFilter')
        f.FilterType = Enum.AudioFilterType.Lowpass12dB
        f.Frequency = 1000
        f.Q = math.sqrt(2) / 2
        print('client', string.format('%.3f', f:GetGainAt(1000)),
            f:GetGainAt(math.huge) == f:GetGainAt(50000))
        local ok, err = pcall(function() return f:GetGainAt('x') end)
        print('client bad', ok, err)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.3);
    let log = lines(session.server());
    for line in [
        "defaults Enum.AudioFilterType.Peak 2000 0 0.7070000171661377 false",
        "peak flat 0.000 0.000 0.000",
        "peak 6.000 0.000 0.000",
        "peak near true true true",
        "low shelf 6.000 3.000 0.000",
        "low shelf q true",
        "high shelf 0.000 3.000 6.000",
        "high shelf q true",
        "lp12 0.000 -3.010 -12.375 -24.476",
        "hp12 0.000 -3.010 -12.322",
        "lp24 cutoff -3.010",
        "lp48 cutoff -3.010",
        "hp24 cutoff -3.010",
        "hp48 cutoff -3.010",
        "slopes 5.946 12.345 24.690 49.381",
        "lp6 fixed true",
        "bandpass 0.000 -25.957 -27.334",
        "bandpass gain true 0.000",
        "notch true -0.011 -0.008",
        "edges 0.000 false true true",
        "bypass 6.000 true",
        "missing false Argument 1 missing or nil",
        "nil false Argument 1 missing or nil",
        "bad false Unable to cast string to float",
        "repeat true true 1000 6 2",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client -3.010 true",
        "client bad false Unable to cast string to float",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `AudioEmitter` members: scriptable properties and their readback, pins,
/// attenuation curves, audibility and interacting listeners, invalid
/// arguments, internal property denials, and `WiringChanged` on server and
/// client.
#[test]
fn audio_emitter_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Emitter",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local T = Enum.DistanceAttenuationMode
        local emitter = Instance.new("AudioEmitter")
        local part = Instance.new("Part")
        part.Anchored = true
        part.CFrame = CFrame.new(0, 10, 0)
        part.Parent = workspace
        local listenerPart = Instance.new("Part")
        listenerPart.Anchored = true
        listenerPart.CFrame = CFrame.new(0, 10, 20)
        listenerPart.Parent = workspace
        local listener = Instance.new("AudioListener")
        listener.Parent = listenerPart
        emitter.Parent = part
        print("identity", emitter.ClassName, emitter:IsA("AudioEmitter"), emitter:IsA("Instance"))
        print("defaults", emitter.AcousticSimulationEnabled, emitter.AudioInteractionGroup,
            emitter.DistanceAttenuationBounds.Min, emitter.DistanceAttenuationBounds.Max,
            emitter.DistanceAttenuationMode, emitter.PositionInstance, emitter.PositionType,
            emitter.SimulationFidelity)
        print("pins", table.concat(emitter:GetInputPins(), ","), #emitter:GetOutputPins())
        print("wires", #emitter:GetConnectedWires("Input"), #emitter:GetConnectedWires("Output"))
        print("no curve", next(emitter:GetDistanceAttenuation()) == nil,
            next(emitter:GetAngleAttenuation()) == nil)
        emitter:SetDistanceAttenuation({ [10] = 1, [20] = 0.5 })
        emitter:SetAngleAttenuation({ [0] = 1, [180] = 0.25 })
        print("curves", emitter:GetDistanceAttenuation()[20], emitter:GetAngleAttenuation()[180])
        print("bad set", try(function() emitter:SetDistanceAttenuation({ a = 1 }) end))
        print("bad getaud", try(function() return emitter:GetAudibilityFor("x") end))
        print("missing getaud", try(function() return emitter:GetAudibilityFor() end))
        print("nil getaud", emitter:GetAudibilityFor(nil))
        print("aud", string.format("%.3f", emitter:GetAudibilityFor(listener)))

        local other = Instance.new("AudioListener")
        other.AudioInteractionGroup = "other"
        other.Parent = listenerPart
        print("interacting", #emitter:GetInteractingListeners())
        emitter.AudioInteractionGroup = "other"
        print("interacting2", #emitter:GetInteractingListeners(),
            emitter:GetInteractingListeners()[1] == other)
        emitter.AudioInteractionGroup = ""
        other:Destroy()

        emitter.AcousticSimulationEnabled = true
        emitter.DistanceAttenuationBounds = NumberRange.new(10, 100)
        emitter.DistanceAttenuationMode = Enum.DistanceAttenuationMode.Linear
        emitter.PositionInstance = listenerPart
        emitter.PositionType = Enum.EmitterPositionType.Instance
        emitter.SimulationFidelity = Enum.AudioSimulationFidelity.Automatic
        print("set", emitter.AcousticSimulationEnabled, emitter.DistanceAttenuationBounds.Min,
            emitter.DistanceAttenuationBounds.Max, emitter.DistanceAttenuationMode,
            emitter.PositionInstance == listenerPart, emitter.PositionType,
            emitter.SimulationFidelity)

        local function denied(key, write)
            local ok, err = pcall(function()
                if write then emitter[key] = "x" else return emitter[key] end
            end)
            return ok, err
        end
        print("denied read Angle", denied("AngleAttenuation", false))
        print("denied read Distance", denied("DistanceAttenuation", false))
        print("denied write Angle", denied("AngleAttenuation", true))
        print("denied write Distance", denied("DistanceAttenuation", true))
        print("restricted GetWorldCFrame", try(function() return emitter:GetWorldCFrame() end))

        local events = {}
        local function watch(label, inst)
            inst.WiringChanged:Connect(function(connected, pin, wire, other)
                table.insert(events, string.format("%s:%s:%s:%s:%s",
                    label, tostring(connected), pin, wire.Name, other.Name))
            end)
        end
        local player = Instance.new("AudioPlayer")
        player.Name = "Player"
        player.Parent = workspace
        watch("em", emitter)
        watch("li", listener)
        local wire = Instance.new("Wire")
        wire.Name = "W"
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = emitter
        print("wired", wire.Connected, #events, table.concat(events, "|"))
        wire.TargetName = "Nope"
        print("bad pin", wire.Connected, #events, table.concat(events, "|"))
        wire.TargetName = "Input"
        wire.Parent = nil
        print("unparented", wire.Connected, #events, table.concat(events, "|"))
        wire.Parent = workspace
        wire:Destroy()
        print("destroyed", #events, table.concat(events, "|"))

        -- A listener's own WiringChanged and audibility for emitter.
        local selfEvents = {}
        listener.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(selfEvents, string.format("li:%s:%s:%s:%s", tostring(connected), pin, wire.Name, other.Name))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Name = "Output"
        output.Parent = workspace
        local outWire = Instance.new("Wire")
        outWire.Name = "Out"
        outWire.Parent = workspace
        outWire.SourceInstance = listener
        outWire.TargetInstance = output
        print("listener wired", outWire.Connected, #selfEvents, table.concat(selfEvents, "|"))
        "#,
    );
    add_local_script(
        &server,
        "EmitterClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local emitter = Instance.new("AudioEmitter")
        local part = Instance.new("Part")
        part.Anchored = true
        part.Parent = workspace
        emitter.Parent = part
        print("client pins", table.concat(emitter:GetInputPins(), ","), #emitter:GetOutputPins())
        print("client denied", try(function() return emitter.AngleAttenuation end))
        print("client denied distance", try(function() return emitter.DistanceAttenuation end))
        local okA, errA = try(function() emitter.AngleAttenuation = "x" end)
        local okD, errD = try(function() emitter.DistanceAttenuation = "x" end)
        print("client denied write", okA, errA, okD, errD)
        local events = {}
        emitter.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.ClassName))
        end)
        local player = Instance.new("AudioPlayer")
        player.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = emitter
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.3);
    let log = lines(session.server());
    for line in [
        "identity AudioEmitter true true",
        "defaults true  4 10000 Enum.DistanceAttenuationMode.Custom nil Enum.EmitterPositionType.Parent Enum.AudioSimulationFidelity.Automatic",
        "pins Input 0",
        "wires 0 0",
        "no curve true true",
        "curves 0.5 0.25",
        "bad set false AudioEmitter:SetDistanceAttenuation: numeric key expected.",
        "bad getaud false Unable to cast value to Object",
        "missing getaud false Argument 1 missing or nil",
        "nil getaud 0",
        "aud 0.125",
        "interacting 1",
        "interacting2 1 true",
        "set true 10 100 Enum.DistanceAttenuationMode.Linear true Enum.EmitterPositionType.Instance Enum.AudioSimulationFidelity.Automatic",
        "denied read Angle false The current thread cannot read 'AngleAttenuation' (lacking capability RobloxEngine)",
        "denied read Distance false The current thread cannot read 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "denied write Angle false The current thread cannot write 'AngleAttenuation' (lacking capability RobloxEngine)",
        "denied write Distance false The current thread cannot write 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "restricted GetWorldCFrame false The current thread cannot call 'GetWorldCFrame' (lacking capability RobloxScript)",
        "wired true 1 em:true:Input:W:Player",
        "bad pin false 2 em:true:Input:W:Player|em:false:Input:W:Player",
        "unparented false 4 em:true:Input:W:Player|em:false:Input:W:Player|em:true:Input:W:Player|em:false:Input:W:Player",
        "destroyed 6 em:true:Input:W:Player|em:false:Input:W:Player|em:true:Input:W:Player|em:false:Input:W:Player|em:true:Input:W:Player|em:false:Input:W:Player",
        "listener wired true 1 li:true:Output:Out:Output",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins Input 0",
        "client denied false The current thread cannot read 'AngleAttenuation' (lacking capability RobloxEngine)",
        "client denied distance false The current thread cannot read 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "client denied write false The current thread cannot write 'AngleAttenuation' (lacking capability RobloxEngine) false The current thread cannot write 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "client wired true 1 c:true:Input:AudioPlayer",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `AudioListener` members: scriptable properties and readback, pins,
/// attenuation curves, audibility and orientation, interacting emitters,
/// invalid arguments, internal property and restricted method denials, and
/// `WiringChanged` on server and client.
#[test]
fn audio_listener_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Listener",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local emitter = Instance.new("AudioEmitter")
        local emitterPart = Instance.new("Part")
        emitterPart.Anchored = true
        emitterPart.CFrame = CFrame.new(0, 10, 0)
        emitterPart.Parent = workspace
        emitter.Parent = emitterPart

        local part = Instance.new("Part")
        part.Anchored = true
        part.CFrame = CFrame.new(0, 10, 20)
        part.Parent = workspace
        local listener = Instance.new("AudioListener")
        listener.Parent = part
        print("identity", listener.ClassName, listener:IsA("AudioListener"), listener:IsA("Instance"))
        print("defaults", listener.AcousticSimulationEnabled, listener.AudioInteractionGroup,
            listener.PositionInstance, listener.PositionType, listener.SimulationFidelity)
        print("pins", #listener:GetInputPins(), table.concat(listener:GetOutputPins(), ","))
        print("wires", #listener:GetConnectedWires("Output"), #listener:GetConnectedWires("Input"))
        print("wires missing", try(function() return listener:GetConnectedWires() end))
        print("no curves", next(listener:GetDistanceAttenuation()) == nil,
            next(listener:GetAngleAttenuation()) == nil)

        local bad, badErr = try(function() listener:SetDistanceAttenuation({ a = 1 }) end)
        print("bad set", bad, badErr)
        local badAngle, badAngleErr = try(function() listener:SetAngleAttenuation({ a = 1 }) end)
        print("bad angle set", badAngle, badAngleErr)
        listener:SetDistanceAttenuation({ [10] = 1, [20] = 0.5 })
        listener:SetAngleAttenuation({ [0] = 1, [180] = 0.25 })
        print("curves", listener:GetDistanceAttenuation()[20], listener:GetAngleAttenuation()[180])
        listener:SetDistanceAttenuation(nil)
        listener:SetAngleAttenuation({})
        print("cleared", next(listener:GetDistanceAttenuation()) == nil,
            next(listener:GetAngleAttenuation()) == nil)
        listener:SetDistanceAttenuation({ [10] = 1, [20] = 0.5 })
        listener:SetAngleAttenuation({ [0] = 1, [180] = 0.25 })

        emitter:SetDistanceAttenuation({ [10] = 1, [20] = 0.5 })
        emitter:SetAngleAttenuation({ [0] = 1, [180] = 0.25 })
        print("aud", string.format("%.5f", listener:GetAudibilityFor(emitter)),
            string.format("%.5f", emitter:GetAudibilityFor(listener)))
        part.CFrame = CFrame.new(0, 10, 20) * CFrame.Angles(0, math.pi, 0)
        print("aud turned", string.format("%.5f", listener:GetAudibilityFor(emitter)))
        part.CFrame = CFrame.new(0, 10, 20)
        print("bad aud", try(function() return listener:GetAudibilityFor("x") end))
        print("missing aud", try(function() return listener:GetAudibilityFor() end))
        print("nil aud", listener:GetAudibilityFor(nil))

        local other = Instance.new("AudioEmitter")
        other.AudioInteractionGroup = "other"
        other.Parent = emitterPart
        print("interacting", #listener:GetInteractingEmitters())
        listener.AudioInteractionGroup = "other"
        print("interacting2", #listener:GetInteractingEmitters(),
            listener:GetInteractingEmitters()[1] == other)
        listener.AudioInteractionGroup = ""
        other:Destroy()

        listener.AcousticSimulationEnabled = false
        listener.PositionInstance = emitterPart
        listener.PositionType = Enum.ListenerPositionType.Instance
        listener.SimulationFidelity = Enum.AudioSimulationFidelity.None
        print("set", listener.AcousticSimulationEnabled,
            listener.PositionInstance == emitterPart, listener.PositionType,
            listener.SimulationFidelity)

        local function denied(key, write)
            local ok, err = pcall(function()
                if write then listener[key] = "x" else return listener[key] end
            end)
            return ok, err
        end
        print("denied read Angle", denied("AngleAttenuation", false))
        print("denied read Distance", denied("DistanceAttenuation", false))
        print("denied write Angle", denied("AngleAttenuation", true))
        print("denied write Distance", denied("DistanceAttenuation", true))
        print("restricted GetWorldCFrame", try(function() return listener:GetWorldCFrame() end))
        print("restricted Reset", try(function() return listener:Reset() end))

        local events = {}
        listener.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Name = "Output"
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Out"
        wire.Parent = workspace
        wire.SourceInstance = listener
        wire.TargetInstance = output
        print("wired", wire.Connected, #events, table.concat(events, "|"))
        wire.SourceName = "Nope"
        print("bad pin", wire.Connected, #events, table.concat(events, "|"))
        wire.SourceName = "Output"
        wire:Destroy()
        print("destroyed", #events, table.concat(events, "|"))
        "#,
    );
    add_local_script(
        &server,
        "ListenerClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local emitter = Instance.new("AudioEmitter")
        emitter.Parent = workspace
        local part = Instance.new("Part")
        part.Anchored = true
        part.CFrame = CFrame.new(0, 0, 10)
        part.Parent = workspace
        local listener = Instance.new("AudioListener")
        listener.Parent = part
        print("client pins", #listener:GetInputPins(), table.concat(listener:GetOutputPins(), ","))
        print("client denied", try(function() return listener.AngleAttenuation end))
        print("client denied distance", try(function() return listener.DistanceAttenuation end))
        local okA, errA = try(function() listener.AngleAttenuation = "x" end)
        local okD, errD = try(function() listener.DistanceAttenuation = "x" end)
        print("client denied write", okA, errA, okD, errD)
        print("client restricted Reset", try(function() return listener:Reset() end))
        print("client aud", listener:GetAudibilityFor(emitter) > 0)
        local events = {}
        listener.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.ClassName))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = listener
        wire.TargetInstance = output
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.3);
    let log = lines(session.server());
    for line in [
        "identity AudioListener true true",
        "defaults true  nil Enum.ListenerPositionType.Parent Enum.AudioSimulationFidelity.Automatic",
        "pins 0 Output",
        "wires 0 0",
        "wires missing false Argument 1 missing or nil",
        "no curves true true",
        "bad set false AudioListener:SetDistanceAttenuation: numeric key expected.",
        "bad angle set false AudioListener:SetAngleAttenuation: numeric key expected.",
        "curves 0.5 0.25",
        "cleared true true",
        "aud 0.06250 0.06250",
        "aud turned 0.01562",
        "bad aud false Unable to cast value to Object",
        "missing aud false Argument 1 missing or nil",
        "nil aud 0",
        "interacting 1",
        "interacting2 1 true",
        "set false true Enum.ListenerPositionType.Instance Enum.AudioSimulationFidelity.None",
        "denied read Angle false The current thread cannot read 'AngleAttenuation' (lacking capability RobloxEngine)",
        "denied read Distance false The current thread cannot read 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "denied write Angle false The current thread cannot write 'AngleAttenuation' (lacking capability RobloxEngine)",
        "denied write Distance false The current thread cannot write 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "restricted GetWorldCFrame false The current thread cannot call 'GetWorldCFrame' (lacking capability RobloxScript)",
        "restricted Reset false The current thread cannot call 'Reset' (lacking capability RobloxScript)",
        "wired true 1 true:Output:Out:Output",
        "bad pin false 2 true:Output:Out:Output|false:Output:Out:Output",
        "destroyed 4 true:Output:Out:Output|false:Output:Out:Output|true:Output:Out:Output|false:Output:Out:Output",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins 0 Output",
        "client denied false The current thread cannot read 'AngleAttenuation' (lacking capability RobloxEngine)",
        "client denied distance false The current thread cannot read 'DistanceAttenuation' (lacking capability RobloxEngine)",
        "client restricted Reset false The current thread cannot call 'Reset' (lacking capability RobloxScript)",
        "client aud true",
        "client wired true 1 c:true:Output:AudioDeviceOutput",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `SoundService` members: identity, scriptable properties, listener
/// methods, mixer clock, local sounds on server and client, invalid
/// arguments, restricted members and the unavailable `VolumetricAudio`.
#[test]
fn sound_service_api() {
    let options = tone_options("audio-sound-service");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Service",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local SS = game:GetService("SoundService")
        print("identity", SS.ClassName, SS:IsA("SoundService"), SS:IsA("Instance"), SS.Name)
        print("defaults", SS.AmbientReverb, SS.RespectFilteringEnabled, SS.RolloffScale,
            string.format("%.2f", SS.DistanceFactor), SS.DopplerScale,
            SS.AcousticSimulationEnabled, SS.ListenerType, SS.ListenerCFrame,
            SS.ListenerObject, SS.CharacterSoundsUseNewApi)
        local part = Instance.new("Part")
        SS.AcousticSimulationEnabled = false
        SS.AmbientReverb = Enum.ReverbType.Cave
        SS.RespectFilteringEnabled = false
        SS.RolloffScale = 2
        SS.DistanceFactor = 4
        SS.DopplerScale = 0
        SS.ListenerType = Enum.ListenerType.CFrame
        SS.ListenerCFrame = CFrame.new(1, 2, 3)
        SS.ListenerObject = part
        print("set", SS.AcousticSimulationEnabled, SS.AmbientReverb,
            SS.RespectFilteringEnabled, SS.RolloffScale, SS.DistanceFactor, SS.DopplerScale,
            SS.ListenerType, SS.ListenerCFrame, SS.ListenerObject == part)

        print("denied read Volumetric", try(function() return SS.VolumetricAudio end))
        print("denied write Volumetric", try(function() SS.VolumetricAudio = "x" end))
        print("restricted DefaultListenerLocation", try(function() return SS.DefaultListenerLocation end))
        local okWrite, errWrite = try(function() SS.CharacterSoundsUseNewApi = 1 end)
        print("restricted write CharacterSoundsUseNewApi", okWrite, errWrite)

        print("listener camera", SS:GetListener())
        SS:SetListener(Enum.ListenerType.CFrame, CFrame.new(4, 5, 6))
        local kind, value = SS:GetListener()
        print("listener cframe", kind, value.Position.X, value.Position.Y, value.Position.Z)
        SS:SetListener(Enum.ListenerType.ObjectPosition, part)
        kind, value = SS:GetListener()
        print("listener object position", kind, value == part)
        SS:SetListener(Enum.ListenerType.ObjectCFrame, part)
        kind, value = SS:GetListener()
        print("listener object cframe", kind, value == part)
        SS:SetListener(Enum.ListenerType.Camera)
        print("listener back", SS:GetListener())
        print("bad listener type", try(function() SS:SetListener(99) end))
        print("bad listener object", try(function() SS:SetListener(Enum.ListenerType.ObjectPosition, "x") end))
        print("missing listener", try(function() SS:SetListener(Enum.ListenerType.ObjectPosition) end))
        print("bad listener cframe", try(function() SS:SetListener(Enum.ListenerType.CFrame, part) end))

        local t0 = SS:GetMixerTime()
        task.wait(0.1)
        local t1 = SS:GetMixerTime()
        print("mixer", type(t0), type(t1), t1 > t0)
        local sound = Instance.new("Sound")
        local part2 = Instance.new("Part")
        print("local server sound", try(function() return SS:PlayLocalSound(sound) end))
        print("local server part", try(function() return SS:PlayLocalSound(part2) end))
        print("local server nil", try(function() return SS:PlayLocalSound(nil) end))
        print("local server missing", try(function() return SS:PlayLocalSound() end))
        print("restricted attenuation editor", try(function() return SS:OpenAttenuationCurveEditor({}) end))
        print("restricted direction editor", try(function() return SS:OpenDirectionalCurveEditor({}) end))
        "#,
    );
    add_local_script(
        &server,
        "ServiceClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local SS = game:GetService("SoundService")
        print("client identity", SS.ClassName, SS:IsA("SoundService"))
        print("client denied", try(function() return SS.VolumetricAudio end))
        local okW, errW = try(function() SS.VolumetricAudio = "x" end)
        print("client denied write", okW, errW)
        SS:SetListener(Enum.ListenerType.CFrame, CFrame.new(4, 5, 6))
        local kind, value = SS:GetListener()
        print("client listener", kind, value.Position.Y)
        local t0 = SS:GetMixerTime()
        task.wait(0.05)
        print("client mixer", SS:GetMixerTime() > t0)
        local sound = Instance.new("Sound")
        sound.SoundId = "rbxasset://sounds/tone.wav"
        sound.Looped = true
        sound.Parent = workspace
        task.wait(0.1)
        SS:PlayLocalSound(sound)
        print("client local", sound.Playing, sound.TimePosition)
        print("client bad local", try(function() return SS:PlayLocalSound(Instance.new("Part")) end))
        print("client missing local", try(function() return SS:PlayLocalSound() end))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in [
        "identity SoundService true true SoundService",
        "defaults Enum.ReverbType.NoReverb true 1 3.33 1 false Enum.ListenerType.Camera 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1 nil Enum.RolloutState.Default",
        "set false Enum.ReverbType.Cave false 2 4 0.0010000000474974513 Enum.ListenerType.CFrame 1, 2, 3, 1, 0, 0, 0, 1, 0, 0, 0, 1 true",
        "denied read Volumetric false VolumetricAudio is not a valid member of SoundService \"SoundService\"",
        "denied write Volumetric false VolumetricAudio is not a valid member of SoundService \"SoundService\"",
        "restricted DefaultListenerLocation false The current thread cannot read 'DefaultListenerLocation' (lacking capability PluginOrOpenCloud)",
        "restricted write CharacterSoundsUseNewApi false The current thread cannot write 'CharacterSoundsUseNewApi' (lacking capability Plugin)",
        "listener camera Enum.ListenerType.Camera nil",
        "listener cframe Enum.ListenerType.CFrame 4 5 6",
        "listener object position Enum.ListenerType.ObjectPosition true",
        "listener object cframe Enum.ListenerType.ObjectCFrame true",
        "listener back Enum.ListenerType.Camera nil",
        "bad listener type false Unable to cast double to ListenerType",
        "bad listener object false SoundService:SetListener value given is not a valid instance",
        "missing listener false SoundService:SetListener called with an incorrect argument.",
        "mixer number number true",
        "local server sound false SoundService:PlayLocalSound only works on a client.",
        "local server part false SoundService:PlayLocalSound only works on a client.",
        "local server nil false SoundService:PlayLocalSound only works on a client.",
        "local server missing false Argument 1 missing or nil",
        "restricted attenuation editor false The current thread cannot call 'OpenAttenuationCurveEditor' (lacking capability Plugin)",
        "restricted direction editor false The current thread cannot call 'OpenDirectionalCurveEditor' (lacking capability Plugin)",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client identity SoundService true",
        "client denied false VolumetricAudio is not a valid member of SoundService \"SoundService\"",
        "client denied write false VolumetricAudio is not a valid member of SoundService \"SoundService\"",
        "client listener Enum.ListenerType.CFrame 5",
        "client mixer true",
        "client local false 0",
        "client bad local false SoundService:PlayLocalSound expects a Sound object.",
        "client missing local false Argument 1 missing or nil",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `AudioDeviceInput`: identity, property scriptability and clamping,
/// Output pin and wiring event, user ID access list on server and client
/// and its replication, invalid arguments and denied members. No device
/// is opened or recorded.
#[test]
fn audio_device_input_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Device",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local d = Instance.new("AudioDeviceInput")
        print("identity", d.ClassName, d:IsA("AudioDeviceInput"), d:IsA("Instance"))
        print("defaults", d.AccessType, d.Active, d.Muted, d.Player, d.Volume)
        print("pins", #d:GetInputPins(), table.concat(d:GetOutputPins(), ","))
        print("wires", #d:GetConnectedWires("Output"), #d:GetConnectedWires("Input"))
        print("wires missing", try(function() return d:GetConnectedWires() end))

        d.AccessType = Enum.AccessModifierType.Allow
        d.Muted = true
        d.Volume = -1
        local low = d.Volume
        d.Volume = 10
        print("properties", d.AccessType, d.Muted, low, d.Volume)
        print("denied Active read", pcall(function() return d.Active end))
        print("denied Active write", try(function() d.Active = true end))
        print("denied IsReady", try(function() return d.IsReady end))
        print("denied AccessList read", try(function() return d.AccessList end))
        local okList, errList = try(function() d.AccessList = "x" end)
        print("denied AccessList write", okList, errList)

        print("access empty", #d:GetUserIdAccessList())
        print("access set", d:SetUserIdAccessList({ 111, 222, 333 }),
            table.concat(d:GetUserIdAccessList(), ","))
        local function kept(ids)
            d:SetUserIdAccessList(ids)
            return table.concat(d:GetUserIdAccessList(), ",")
        end
        print("access orders", kept({ 30, 20, 40, 10, 50 }), kept({ 0, -1, 5, -7 }), kept({ 4, 4, 4 }))
        print("access numbers only", kept({ "12", 13 }), kept({ 1, "x", 3 }), #d:Clone():GetUserIdAccessList())
        d:SetUserIdAccessList({})
        print("access cleared", #d:GetUserIdAccessList())
        print("bad list type", try(function() return d:SetUserIdAccessList("x") end))
        print("missing list", try(function() return d:SetUserIdAccessList() end))
        print("list element", try(function() return d:SetUserIdAccessList({ 1, "x" }) end))
        print("list negative", try(function() return d:SetUserIdAccessList({ -1 }) end))
        print("list fraction", try(function() return d:SetUserIdAccessList({ 1.5 }) end))
        print("access rounded", table.concat(d:GetUserIdAccessList(), ","))

        d.Parent = workspace
        local events = {}
        d.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local analyzer = Instance.new("AudioAnalyzer")
        analyzer.Name = "Analyzer"
        analyzer.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Mic"
        wire.Parent = workspace
        wire.SourceInstance = d
        wire.TargetInstance = analyzer
        print("wired", wire.Connected, #events, table.concat(events, "|"))
        wire:Destroy()
        print("unwired", #events, table.concat(events, "|"))

        local shared = Instance.new("AudioDeviceInput")
        shared.Name = "SharedDevice"
        shared.Parent = workspace
        shared:SetUserIdAccessList({ 111, 222, 333 })
        "#,
    );
    add_local_script(
        &server,
        "DeviceClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local d = Instance.new("AudioDeviceInput")
        print("client defaults", d.AccessType, d.Active, d.Muted, d.Volume)
        print("client pins", #d:GetInputPins(), table.concat(d:GetOutputPins(), ","))
        local player = game:GetService("Players").LocalPlayer
        d.Player = player
        print("client player", d.Player == player)
        d:SetUserIdAccessList({ 7, 8 })
        print("client access", table.concat(d:GetUserIdAccessList(), ","))
        local shared = workspace:WaitForChild("SharedDevice", 2)
        if shared then
            print("replicated access", table.concat(shared:GetUserIdAccessList(), ","))
        else
            print("replicated missing")
        end
        d.Parent = workspace
        local events = {}
        d.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.Name))
        end)
        local analyzer = Instance.new("AudioAnalyzer")
        analyzer.Name = "ClientAnalyzer"
        analyzer.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = d
        wire.TargetInstance = analyzer
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in [
        "identity AudioDeviceInput true true",
        "defaults Enum.AccessModifierType.Deny false false nil 1",
        "pins 0 Output",
        "wires 0 0",
        "wires missing false Argument 1 missing or nil",
        "properties Enum.AccessModifierType.Allow true 0 3",
        "denied Active read true false",
        "denied Active write false The current thread cannot write 'Active' (lacking capability RobloxScript)",
        "denied IsReady false The current thread cannot read 'IsReady' (lacking capability RobloxScript)",
        "denied AccessList read false AccessList is not a valid member of AudioDeviceInput \"AudioDeviceInput\"",
        "denied AccessList write false AccessList is not a valid member of AudioDeviceInput \"AudioDeviceInput\"",
        "access empty 0",
        "access set nil 333,111,222",
        "access orders 40,10,50,20,30 0,5,-1,-7 4",
        "access numbers only 13 1,3 0",
        "access cleared 0",
        "bad list type false Unable to cast string to Array",
        "missing list false Argument 1 missing or nil",
        "list element true nil",
        "list negative true nil",
        "list fraction true nil",
        "access rounded 2",
        "wired true 1 true:Output:Mic:Analyzer",
        "unwired 2 true:Output:Mic:Analyzer|false:Output:Mic:Analyzer",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client defaults Enum.AccessModifierType.Deny false false 1",
        "client pins 0 Output",
        "client player true",
        "client access 8,7",
        "replicated access 333,111,222",
        "client wired true 1 c:true:Output:ClientAnalyzer",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `AudioSpeechToText`: identity, scriptable properties, restricted
/// properties, Input pin and wiring event on server and client, invalid
/// arguments. No speech recognition or external service is exercised.
#[test]
fn audio_speech_to_text_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Speech",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local stt = Instance.new("AudioSpeechToText")
        print("identity", stt.ClassName, stt:IsA("AudioSpeechToText"), stt:IsA("Instance"))
        print("defaults", stt.Enabled, stt.Text, stt.VoiceDetected)
        stt.Enabled = true
        stt.Text = "hello"
        local voice = stt.VoiceDetected
        local okVoice, errVoice = try(function() stt.VoiceDetected = not voice end)
        print("properties", stt.Enabled, stt.Text, voice, okVoice, errVoice,
            stt.VoiceDetected ~= voice)
        print("denied Locale", try(function() return stt.Locale end))
        print("pins", table.concat(stt:GetInputPins(), ","), #stt:GetOutputPins())
        print("wires", #stt:GetConnectedWires("Input"), #stt:GetConnectedWires("Output"))
        print("wires missing", try(function() return stt:GetConnectedWires() end))

        stt.Parent = workspace
        local events = {}
        stt.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local player = Instance.new("AudioPlayer")
        player.Name = "Player"
        player.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = stt
        print("wired", wire.Connected, #events, table.concat(events, "|"))
        wire:Destroy()
        print("unwired", #events, table.concat(events, "|"))
        "#,
    );
    add_local_script(
        &server,
        "SpeechClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local stt = Instance.new("AudioSpeechToText")
        stt.Parent = workspace
        print("client defaults", stt.Enabled, stt.Text, stt.VoiceDetected)
        print("client pins", table.concat(stt:GetInputPins(), ","), #stt:GetOutputPins())
        print("client denied", try(function() return stt.Locale end))
        local events = {}
        stt.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.ClassName))
        end)
        local player = Instance.new("AudioPlayer")
        player.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = stt
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in log.clone() {
        println!("{line}");
    }
    for line in [
        "identity AudioSpeechToText true true",
        "defaults false  false",
        "properties true hello false false Unable to assign property VoiceDetected. Property is read only false",
        "denied Locale false The current thread cannot read 'Locale' (lacking capability RobloxScript)",
        "pins Input 0",
        "wires 0 0",
        "wires missing false Argument 1 missing or nil",
        "wired true 1 true:Input:Feed:Player",
        "unwired 2 true:Input:Feed:Player|false:Input:Feed:Player",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client defaults false  false",
        "client pins Input 0",
        "client denied false The current thread cannot read 'Locale' (lacking capability RobloxScript)",
        "client wired true 1 c:true:Input:AudioPlayer",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `VideoDisplay`: identity, scriptable video properties, Input pin and
/// wiring event on server and client, invalid arguments. No video asset is
/// loaded or displayed.
#[test]
fn video_display_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Display",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local d = Instance.new("VideoDisplay")
        print("identity", d.ClassName, d:IsA("VideoDisplay"), d:IsA("GuiObject"))
        print("defaults", d.ResampleMode, d.ScaleType, d.TileSize, d.VideoColor3,
            d.VideoRectOffset, d.VideoRectSize, d.VideoTransparency)
        d.ResampleMode = Enum.ResamplerMode.Pixelated
        d.ScaleType = Enum.ScaleType.Tile
        d.TileSize = UDim2.fromOffset(20, 30)
        d.VideoColor3 = Color3.new(1, 0.5, 0)
        d.VideoRectOffset = Vector2.new(1, 2)
        d.VideoRectSize = Vector2.new(30, 40)
        d.VideoTransparency = 0.25
        print("set", d.ResampleMode, d.ScaleType, d.TileSize.X.Offset, d.TileSize.Y.Offset,
            d.VideoColor3, d.VideoRectOffset, d.VideoRectSize, d.VideoTransparency)
        print("pins", table.concat(d:GetInputPins(), ","), #d:GetOutputPins())
        print("wires", #d:GetConnectedWires("Input"), #d:GetConnectedWires("Output"))
        print("wires missing", try(function() return d:GetConnectedWires() end))

        d.Parent = workspace
        local events = {}
        d.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local player = Instance.new("VideoPlayer")
        player.Name = "Player"
        player.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = d
        print("wired", wire.Connected, #events, table.concat(events, "|"))
        wire:Destroy()
        print("unwired", #events, table.concat(events, "|"))
        "#,
    );
    add_local_script(
        &server,
        "DisplayClient",
        r#"
        local d = Instance.new("VideoDisplay")
        d.Parent = workspace
        print("client pins", table.concat(d:GetInputPins(), ","), #d:GetOutputPins())
        local events = {}
        d.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.ClassName))
        end)
        local player = Instance.new("VideoPlayer")
        player.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = player
        wire.TargetInstance = d
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in log.clone() {
        println!("{line}");
    }
    for line in [
        "identity VideoDisplay true true",
        "defaults Enum.ResamplerMode.Default Enum.ScaleType.Stretch {1, 0}, {1, 0} 1, 1, 1 0, 0 0, 0 0",
        "set Enum.ResamplerMode.Pixelated Enum.ScaleType.Tile 20 30 1, 0.5, 0 1, 2 30, 40 0.25",
        "pins Input 0",
        "wires 0 0",
        "wires missing false Argument 1 missing or nil",
        "wired true 1 true:Input:Feed:Player",
        "unwired 2 true:Input:Feed:Player|false:Input:Feed:Player",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins Input 0",
        "client wired true 1 c:true:Input:VideoPlayer",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// A synthetic 48 kHz mono sine WAV in a private temporary install, for
/// measuring the graph's effects against a known frequency.
fn sine_options(name: &str, frequency: f64) -> Options {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/sounds")).unwrap();
    let (rate, frames) = (48_000u32, 96_000u32);
    let mut wav = Vec::with_capacity(44 + frames as usize * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(frames * 2).to_le_bytes());
    for i in 0..frames {
        let t = i as f64 / f64::from(rate);
        let sample = 0.5 * f64::from(i16::MAX) * (std::f64::consts::TAU * frequency * t).sin();
        wav.extend_from_slice(&(sample.round() as i16).to_le_bytes());
    }
    std::fs::write(dir.join("content/sounds/filter-sine.wav"), wav).unwrap();
    install_options(&dir)
}

/// `AudioFilter` in a client's graph processes the player's samples:
/// a 2 kHz sine through a 1 kHz flat Lowpass12dB settles at the curve's
/// gain, bypass returns it unchanged, and reconnecting the wire filters
/// it again. The pass-through control is the direct analyzer's level.
#[test]
fn audio_filter_processes_graph_audio() {
    use rook_audio::effects::Effect;
    use rook_audio::filter::Curve;
    use rook_audio::graph::NodeKind;
    let options = sine_options("audio-filter-mix", 2000.0);
    let mut server = DataModel::new(&options).unwrap();
    let first = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        first,
        "LocalScript",
        "Filter",
        r#"
        local function wire(a, b)
            local w = Instance.new('Wire') w.SourceInstance = a w.TargetInstance = b
            w.Parent = workspace return w
        end
        local p = Instance.new('AudioPlayer') p.Asset = 'rbxasset://sounds/filter-sine.wav'
        p.Looping = true p.Volume = 1 p.Parent = workspace
        local direct = Instance.new('AudioAnalyzer') direct.Parent = workspace
        wire(p, direct)
        local filter = Instance.new('AudioFilter')
        filter.FilterType = Enum.AudioFilterType.Lowpass12dB
        filter.Frequency = 1000
        filter.Q = math.sqrt(2) / 2
        filter.Parent = workspace
        local filtered = Instance.new('AudioAnalyzer') filtered.Parent = workspace
        local feed = wire(p, filter) wire(filter, filtered)
        while not p.IsReady do task.wait() end
        p:Play()
        task.wait(0.4)
        local expected = 10 ^ (filter:GetGainAt(2000) / 20)
        local active = filtered.RmsLevel / direct.RmsLevel
        print('active', string.format('%.4f', active), string.format('%.4f', expected),
            direct.RmsLevel > 0.3)
        filter.Bypass = true
        task.wait(0.3)
        print('bypass', string.format('%.4f', filtered.RmsLevel / direct.RmsLevel))
        filter.Bypass = false
        task.wait(0.3)
        print('again', string.format('%.4f', filtered.RmsLevel / direct.RmsLevel))
        feed.Parent = nil
        task.wait(0.1)
        print('disconnected', filtered.RmsLevel < 0.0001, direct.RmsLevel > 0.3)
        feed.Parent = workspace
        task.wait(0.3)
        print('reconnected', string.format('%.4f', filtered.RmsLevel / direct.RmsLevel))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(2.0);
    let client = session.client(index).unwrap();
    let log = lines(client);
    println!("{log:?}");
    let ratio = |prefix: &str| -> f64 {
        let line = log
            .iter()
            .find(|l| l.starts_with(&format!("{prefix} ")))
            .unwrap_or_else(|| panic!("{prefix}: {log:?}"));
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    // Lowpass12dB at 2 kHz through a 1 kHz cutoff: -12.304 dB, 0.2425.
    let active = ratio("active");
    assert!((active - 0.2425).abs() < 0.005, "{log:?}");
    assert!((ratio("bypass") - 1.0).abs() < 0.01, "{log:?}");
    assert!((ratio("again") - 0.2425).abs() < 0.005, "{log:?}");
    assert!((ratio("reconnected") - 0.2425).abs() < 0.005, "{log:?}");
    assert!(
        log.iter().any(|l| l.starts_with("disconnected true")),
        "{log:?}"
    );
    let graph = client.audio_graph();
    let filter = graph
        .nodes
        .iter()
        .find(|n| matches!(n.kind, NodeKind::Effect(Some(Effect::Filter { .. }))))
        .unwrap_or_else(|| panic!("filter node: {:?}", graph.nodes));
    let NodeKind::Effect(Some(Effect::Filter {
        curve,
        cutoff,
        gain,
        q,
    })) = filter.kind
    else {
        unreachable!()
    };
    assert_eq!(curve, Curve::Lowpass12);
    assert!((cutoff - 1000.0).abs() < 0.01);
    assert!(gain.abs() < 1e-6);
    assert!((q - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
}

/// AudioFlanger, AudioTremolo, AudioLimiter and AudioGate enter the client
/// graph as their effects, with Studio's default settings and the values
/// scripts set. Their DSP is tested with synthetic PCM in `rook-audio`.
#[test]
fn audio_graph_remaining_effects_are_wired() {
    use rook_audio::effects::Effect;
    use rook_audio::graph::NodeKind;
    let options = tone_options("audio-graph-effects");
    let mut server = DataModel::new(&options).unwrap();
    let first = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        first,
        "LocalScript",
        "Effects",
        r#"
        local function make(class, name)
            local e = Instance.new(class) e.Name = name e.Parent = workspace return e
        end
        make('AudioFlanger', 'Flanger')
        make('AudioTremolo', 'Tremolo')
        local limiter = make('AudioLimiter', 'Limiter')
        limiter.MaxLevel = -6 limiter.Release = 0.05
        local gate = make('AudioGate', 'Gate')
        gate.Threshold = NumberRange.new(-40, -20)
        gate.Attack = 0.02 gate.Release = 0.2
        print('made', gate.Threshold.Min, gate.Threshold.Max)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.3);
    let client = session.client(index).unwrap();
    assert!(lines(client).contains(&"made -40 -20".to_owned()));
    let graph = client.audio_graph();
    let dom = &client.runtime.world().dom;
    let kind = |name: &str| {
        graph
            .nodes
            .iter()
            .find(|n| dom.name(n.key) == name)
            .unwrap_or_else(|| panic!("{name}: {:?}", graph.nodes))
            .kind
            .clone()
    };
    let NodeKind::Effect(Some(Effect::Flanger { depth, mix, rate })) = kind("Flanger") else {
        panic!("Flanger")
    };
    assert!((depth - 0.45).abs() < 1e-6 && (mix - 0.85).abs() < 1e-6 && (rate - 5.0).abs() < 1e-6);
    let NodeKind::Effect(Some(Effect::Tremolo {
        depth,
        duty,
        frequency,
        shape,
        skew,
        square,
    })) = kind("Tremolo")
    else {
        panic!("Tremolo")
    };
    assert!((depth - 1.0).abs() < 1e-6 && (duty - 0.5).abs() < 1e-6);
    assert!((frequency - 5.0).abs() < 1e-6 && shape == 0.0 && skew == 0.0 && square == 0.0);
    let NodeKind::Effect(Some(Effect::Limiter { max_level, release })) = kind("Limiter") else {
        panic!("Limiter")
    };
    assert!((max_level + 6.0).abs() < 1e-6 && (release - 0.05).abs() < 1e-6);
    let NodeKind::Effect(Some(Effect::Gate {
        threshold,
        attack,
        release,
    })) = kind("Gate")
    else {
        panic!("Gate")
    };
    assert_eq!(threshold, [-40.0, -20.0]);
    assert!((attack - 0.02).abs() < 1e-6 && (release - 0.2).abs() < 1e-6);
}

/// `AudioTextToSpeech`: identity, scriptable properties, restricted
/// properties, Output pin and wiring event on server and client, invalid
/// pins, and the offline lifecycle of `LoadAsync`, `Play`, `Pause`,
/// `Unload` and `GetWaveformAsync`.
#[test]
fn audio_text_to_speech_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Speech",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local tts = Instance.new("AudioTextToSpeech")
        print("identity", tts.ClassName, tts:IsA("AudioTextToSpeech"), tts:IsA("Instance"))
        print("defaults", tts.AutoLocalize, tts.IsLoaded, tts.IsPlaying, tts.Looping,
            tts.Pitch, tts.PlaybackSpeed, tts.Speed, tts.Text, tts.TimeLength,
            tts.TimePosition, tts.VoiceId, tts.Volume)
        tts.AutoLocalize = false
        tts.Looping = true
        tts.Pitch = -12
        tts.PlaybackSpeed = 2
        tts.Speed = 0.5
        tts.Text = "hello"
        tts.TimePosition = 1.5
        tts.VoiceId = "2"
        tts.Volume = 3
        print("set", tts.AutoLocalize, tts.Looping, tts.Pitch, tts.PlaybackSpeed,
            tts.Speed, tts.Text, tts.TimePosition, tts.VoiceId, tts.Volume)
        tts.Pitch = -1e9 tts.PlaybackSpeed = 1e9 tts.Speed = 1e9 tts.Volume = 1e9
        print("clamped", tts.Pitch, tts.PlaybackSpeed, tts.Speed, tts.Volume)
        print("denied IsPlaying", try(function() tts.IsPlaying = true end))
        print("denied TimeLength", try(function() tts.TimeLength = 1 end))
        print("pins", #tts:GetInputPins(), table.concat(tts:GetOutputPins(), ","))
        print("wires", #tts:GetConnectedWires("Output"), #tts:GetConnectedWires("Input"),
            #tts:GetConnectedWires("output"), #tts:GetConnectedWires(1))
        print("wires missing", try(function() return tts:GetConnectedWires() end))

        print("load", tts:LoadAsync().Name, tts.IsLoaded)
        print("waveform", try(function() return tts:GetWaveformAsync(NumberRange.new(0, 1), 10) end))
        print("waveform zero", try(function() return tts:GetWaveformAsync(NumberRange.new(0, 1), 0) end))
        print("waveform bad range", try(function() return tts:GetWaveformAsync(0, 10) end))
        print("waveform bad samples",
            try(function() return tts:GetWaveformAsync(NumberRange.new(0, 1), "x") end))
        print("waveform missing", try(function() return tts:GetWaveformAsync() end))

        print("loaded write", try(function() tts.IsLoaded = true end), tts.IsLoaded)
        print("play", tts:Play(), tts.IsPlaying)
        print("pause", tts:Pause(), tts.IsPlaying)
        print("unload", tts:Unload(), tts.IsLoaded, tts.IsPlaying)
        tts:Play()
        for _, name in {"Pause", "Unload", "LoadAsync"} do
            print(name, "missing", (pcall(function() tts[name]() end)),
                tts.IsPlaying, tts.IsLoaded, tts.TimePosition)
            print(name, "foreign", (pcall(function() tts[name](workspace) end)),
                tts.IsPlaying, tts.IsLoaded, tts.TimePosition)
        end
        tts:Pause()

        tts.Parent = workspace
        print("waveform in tree", #tts:GetWaveformAsync(NumberRange.new(0, 1), 10))
        local events = {}
        tts.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Name = "Out"
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = tts
        wire.TargetInstance = output
        print("wired", wire.Connected, #events, table.concat(events, "|"),
            #tts:GetConnectedWires("Output"))
        wire.SourceName = "Bogus"
        print("invalid pin", wire.Connected, #events, table.concat(events, "|"))
        wire.SourceName = "Output"
        print("rewired", wire.Connected, #events, table.concat(events, "|"))
        wire.Parent = nil
        print("unparented", wire.Connected, #events, table.concat(events, "|"))
        wire.Parent = workspace
        print("reparented", wire.Connected, #events, table.concat(events, "|"))
        wire:Destroy()
        print("destroyed", #events, table.concat(events, "|"))
        "#,
    );
    add_local_script(
        &server,
        "SpeechClient",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local tts = Instance.new("AudioTextToSpeech")
        tts.Parent = workspace
        print("client pins", #tts:GetInputPins(), table.concat(tts:GetOutputPins(), ","))
        print("client denied", try(function() tts.IsPlaying = true end))
        print("client load", tts:LoadAsync().Name, tts.IsLoaded)
        local events = {}
        tts.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s",
                tostring(connected), pin, other.ClassName))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = tts
        wire.TargetInstance = output
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in [
        "identity AudioTextToSpeech true true",
        "defaults true false false false 0 1 1  0 0  1",
        "set false true -12 2 0.5 hello 1.5 2 3",
        "clamped -12 20 2 3",
        "denied IsPlaying false The current thread cannot write 'IsPlaying' (lacking capability RobloxEngine)",
        "denied TimeLength false Unable to assign property TimeLength. Property is read only",
        "pins 0 Output",
        "wires 0 0 0 0",
        "wires missing false Argument 1 missing or nil",
        "load Failure false",
        "waveform false GetWaveformAsync cannot be called on AudioTextToSpeechs that are not in a DataModel",
        "waveform zero false GetWaveformAsync cannot be called on AudioTextToSpeechs that are not in a DataModel",
        "waveform in tree 0",
        "waveform bad range false Unable to cast double to NumberRange",
        "waveform bad samples false Unable to cast string to int",
        "waveform missing false Argument 1 missing or nil",
        "loaded write false false",
        "play nil true",
        "pause nil false",
        "unload nil false false",
        "Pause missing false true false 1.5",
        "Pause foreign false true false 1.5",
        "Unload missing false true false 1.5",
        "Unload foreign false true false 1.5",
        "LoadAsync missing false true false 1.5",
        "LoadAsync foreign false true false 1.5",
        "wired true 1 true:Output:Feed:Out 1",
        "invalid pin false 2 true:Output:Feed:Out|false:Output:Feed:Out",
        "rewired true 3 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
        "unparented false 4 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out",
        "reparented true 5 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
        "destroyed 6 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins 0 Output",
        "client denied false The current thread cannot write 'IsPlaying' (lacking capability RobloxEngine)",
        "client load Failure false",
        "client wired true 1 c:true:Output:AudioDeviceOutput",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

/// `AudioWindSynthesizer`: identity, scriptable properties, Output pin and
/// wiring event on server and client, invalid pins. No wind audio is
/// synthesized.
#[test]
fn audio_wind_synthesizer_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Wind",
        r#"
        local function try(f) local ok, e = pcall(f) return ok, e end
        local ws = Instance.new("AudioWindSynthesizer")
        print("identity", ws.ClassName, ws:IsA("AudioWindSynthesizer"), ws:IsA("Instance"))
        print("defaults", ws.Enabled, ws.PositionInstance, ws.PositionType, ws.Profile,
            ws.Volume)
        ws.Enabled = false
        ws.PositionType = Enum.AudioPositionType.Instance
        ws.Profile = Enum.WindSoundProfile.Whistle
        ws.Volume = 0.5
        print("set", ws.Enabled, ws.PositionType, ws.Profile, ws.Volume)
        print("pins", #ws:GetInputPins(), table.concat(ws:GetOutputPins(), ","))
        print("wires", #ws:GetConnectedWires("Output"), #ws:GetConnectedWires("Input"),
            #ws:GetConnectedWires(1))
        print("wires missing", try(function() return ws:GetConnectedWires() end))

        ws.Parent = workspace
        local events = {}
        ws.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, other.Name))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Name = "Out"
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = ws
        wire.TargetInstance = output
        print("wired", wire.Connected, #events, table.concat(events, "|"),
            #ws:GetConnectedWires("Output"))
        wire.SourceName = "Bogus"
        print("invalid pin", wire.Connected, #events, table.concat(events, "|"))
        wire.SourceName = "Output"
        print("rewired", wire.Connected, #events, table.concat(events, "|"))
        wire:Destroy()
        print("destroyed", #events, table.concat(events, "|"))
        "#,
    );
    add_local_script(
        &server,
        "WindClient",
        r#"
        local ws = Instance.new("AudioWindSynthesizer")
        ws.Parent = workspace
        print("client pins", #ws:GetInputPins(), table.concat(ws:GetOutputPins(), ","))
        local events = {}
        ws.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s",
                tostring(connected), pin, other.ClassName))
        end)
        local output = Instance.new("AudioDeviceOutput")
        output.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = ws
        wire.TargetInstance = output
        print("client wired", wire.Connected, #events, table.concat(events, "|"))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in [
        "identity AudioWindSynthesizer true true",
        "defaults true nil Enum.AudioPositionType.Parent Enum.WindSoundProfile.Turbulence 1",
        "set false Enum.AudioPositionType.Instance Enum.WindSoundProfile.Whistle 0.5",
        "pins 0 Output",
        "wires 0 0 0",
        "wires missing false Argument 1 missing or nil",
        "wired true 1 true:Output:Feed:Out 1",
        "invalid pin false 2 true:Output:Feed:Out|false:Output:Feed:Out",
        "rewired true 3 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out",
        "destroyed 4 true:Output:Feed:Out|false:Output:Feed:Out|true:Output:Feed:Out|false:Output:Feed:Out",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins 0 Output",
        "client wired true 1 c:true:Output:AudioDeviceOutput",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

#[test]
fn audio_recorder_api() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Recorder",
        r#"
        local function try(f)
            local ok, value = pcall(f)
            return tostring(ok) .. " " .. tostring(value)
        end
        local r = Instance.new("AudioRecorder")
        print("identity", r.ClassName, r:IsA("AudioRecorder"), r:IsA("Instance"))
        print("defaults", r.IsRecording, r.TimeLength)
        print("denied recording", try(function() r.IsRecording = true end))
        print("denied time", try(function() r.TimeLength = 5 end))
        local before = r.Layout
        r.Layout = Enum.AudioChannelLayout.Mono
        print("layout", before, r.Layout, r.IsRecording, r.TimeLength)
        print("pins", table.concat(r:GetInputPins(), ","), #r:GetOutputPins())
        print("wires", #r:GetConnectedWires("Input"), #r:GetConnectedWires("Output"),
            #r:GetConnectedWires("input"), #r:GetConnectedWires(1))
        print("wires missing", try(function() return r:GetConnectedWires() end))
        print("wires table", try(function() return #r:GetConnectedWires({}) end))
        print("can record", try(function() return r:CanRecordAsync() end))
        print("record", try(function() return r:RecordAsync() end))
        print("after record", r.IsRecording, r.TimeLength)
        print("stop", r:Stop(), r.IsRecording, r.TimeLength)
        print("clear", r:Clear(), r.IsRecording, r.TimeLength)
        local content = r:GetTemporaryContent()
        print("content", tostring(content.SourceType), tostring(content.Uri),
            content == Content.none, tostring(content))
        print("unrecordable", try(function() return r:GetUnrecordableInstancesAsync() end))
        "#,
    );
    add_local_script(
        &server,
        "RecorderClient",
        r#"
        local function try(f)
            local ok, value = pcall(f)
            return tostring(ok) .. " " .. tostring(value)
        end
        local r = Instance.new("AudioRecorder")
        r.Parent = workspace
        print("client pins", table.concat(r:GetInputPins(), ","), #r:GetOutputPins())
        print("client defaults", r.IsRecording, r.TimeLength)
        print("client denied", try(function() r.IsRecording = true end))
        print("client can record", try(function() return r:CanRecordAsync() end))
        print("client content", tostring(r:GetTemporaryContent().SourceType))
        local events = {}
        r.WiringChanged:Connect(function(connected, pin, wire, other)
            table.insert(events, string.format("c:%s:%s:%s", tostring(connected), pin, other.ClassName))
        end)
        local device = Instance.new("AudioDeviceInput")
        device.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Parent = workspace
        wire.SourceInstance = device
        wire.TargetInstance = r
        print("client wired", wire.Connected, #r:GetConnectedWires("Input"),
            try(function() return r:GetUnrecordableInstancesAsync() end), #events, table.concat(events, "|"))
        wire:Destroy()
        print("client unwired", #r:GetConnectedWires("Input"), #events)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.4);
    let log = lines(session.server());
    for line in [
        "identity AudioRecorder true true",
        "defaults false 0",
        "denied recording false The current thread cannot write 'IsRecording' (lacking capability RobloxEngine)",
        "denied time false Unable to assign property TimeLength. Property is read only",
        "layout Enum.AudioChannelLayout.Stereo Enum.AudioChannelLayout.Mono false 0",
        "pins Input 0",
        "wires 0 0 0 0",
        "wires missing false Argument 1 missing or nil",
        "wires table true 0",
        "can record false AudioRecorder is not enabled yet",
        "record false AudioRecorder is not enabled yet",
        "after record false 0",
        "stop nil false 0",
        "clear nil false 0",
        "content Enum.ContentSourceType.None nil true Content{SourceType=None}",
        "unrecordable false AudioRecorder is not enabled yet",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
    let client = session.client(index).unwrap();
    let client_log = lines(client);
    for line in [
        "client pins Input 0",
        "client defaults false 0",
        "client denied false The current thread cannot write 'IsRecording' (lacking capability RobloxEngine)",
        "client can record false AudioRecorder is not enabled yet",
        "client content Enum.ContentSourceType.None",
        "client wired true 1 false AudioRecorder is not enabled yet 1 c:true:Input:AudioDeviceInput",
        "client unwired 0 2",
    ] {
        assert!(
            client_log.contains(&line.to_owned()),
            "{line}: {client_log:?}"
        );
    }
}

#[test]
fn audio_recorder_graph_isolation_and_cleanup() {
    let options = Options::default();
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "RecorderGraph",
        r#"
        local recorder = Instance.new("AudioRecorder")
        recorder.Name = "Recorder"
        recorder.Parent = workspace
        local other = Instance.new("AudioRecorder")
        other.Name = "Other"
        other.Parent = workspace
        local events = {}
        recorder.WiringChanged:Connect(function(connected, pin, wire, instance)
            table.insert(events, string.format("%s:%s:%s:%s",
                tostring(connected), pin, wire.Name, instance.Name))
        end)
        local source = Instance.new("AudioPlayer")
        source.Name = "Source"
        source.Parent = workspace
        local wire = Instance.new("Wire")
        wire.Name = "Feed"
        wire.Parent = workspace
        wire.SourceInstance = source
        wire.TargetInstance = recorder
        print("connected", wire.Connected, #events, table.concat(events, "|"),
            #recorder:GetConnectedWires("Input"), #recorder:GetConnectedWires("Output"),
            #other:GetConnectedWires("Input"))
        wire.TargetName = "Output"
        print("invalid target", wire.Connected, #events, table.concat(events, "|"),
            #recorder:GetConnectedWires("Input"))
        wire.TargetName = "Input"
        print("reconnected", wire.Connected, #events, table.concat(events, "|"),
            #recorder:GetConnectedWires("Input"))
        wire.Parent = nil
        print("unparented", #events, table.concat(events, "|"),
            #recorder:GetConnectedWires("Input"))
        wire.Parent = workspace
        print("reparented", wire.Connected, #events, table.concat(events, "|"),
            #recorder:GetConnectedWires("Input"))

        local device = Instance.new("AudioDeviceInput")
        device.Name = "Mic"
        device.Parent = workspace
        local otherDevice = Instance.new("AudioDeviceInput")
        otherDevice.Name = "OtherMic"
        otherDevice.Parent = workspace
        local effect = Instance.new("AudioFader")
        effect.Name = "Boost"
        effect.Parent = workspace
        local micToEffect = Instance.new("Wire")
        micToEffect.Name = "MicToEffect"
        micToEffect.Parent = workspace
        micToEffect.SourceInstance = device
        micToEffect.TargetInstance = effect
        local effectToRecorder = Instance.new("Wire")
        effectToRecorder.Name = "EffectToRecorder"
        effectToRecorder.Parent = workspace
        effectToRecorder.SourceInstance = effect
        effectToRecorder.TargetInstance = recorder
        local direct = Instance.new("Wire")
        direct.Name = "Direct"
        direct.Parent = workspace
        direct.SourceInstance = device
        direct.TargetInstance = recorder
        local otherWire = Instance.new("Wire")
        otherWire.Name = "OtherWire"
        otherWire.Parent = workspace
        otherWire.SourceInstance = otherDevice
        otherWire.TargetInstance = other
        print("devices", micToEffect.Connected, effectToRecorder.Connected, direct.Connected,
            otherWire.Connected)
        print("unrecordable", pcall(function() return recorder:GetUnrecordableInstancesAsync() end))

        direct.TargetName = "Bogus"
        print("direct off", direct.Connected, #events, table.concat(events, "|"))
        effectToRecorder.Parent = nil
        print("effect off", #events, table.concat(events, "|"))
        effectToRecorder.Parent = workspace
        print("effect on", effectToRecorder.Connected, #events, table.concat(events, "|"))
        device:Destroy()
        micToEffect:Destroy()
        print("device cleaned", #other:GetConnectedWires("Input"))

        local last = Instance.new("Wire")
        last.Name = "Last"
        last.Parent = workspace
        last.SourceInstance = source
        last.TargetInstance = recorder
        print("last connected", last.Connected, #recorder:GetConnectedWires("Input"))
        recorder:Destroy()
        print("recorder cleaned", last.Connected, #source:GetConnectedWires("Output"),
            #other:GetConnectedWires("Input"), #events, table.concat(events, "|"))
        last:Destroy()
        local otherEvents = {}
        source.WiringChanged:Connect(function(connected, pin, wire, instance)
            table.insert(otherEvents, string.format("s:%s:%s:%s", tostring(connected), pin, instance.Name))
        end)
        local final = Instance.new("Wire")
        final.Name = "Final"
        final.Parent = workspace
        final.SourceInstance = source
        final.TargetInstance = other
        print("other wired", final.Connected, #otherEvents, table.concat(otherEvents, "|"),
            #other:GetConnectedWires("Input"))
        final:Destroy()
        print("other cleaned", #otherEvents, table.concat(otherEvents, "|"),
            #other:GetConnectedWires("Input"))
        "#,
    );
    server.start();
    server.run_for(0.2);
    let log = lines(&server);
    for line in [
        "connected true 1 true:Input:Feed:Source 1 0 0",
        "invalid target false 2 true:Input:Feed:Source|false:Input:Feed:Source 0",
        "reconnected true 3 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source 1",
        "unparented 4 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source 0",
        "reparented true 5 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source 1",
        "devices true true true true",
        "unrecordable false AudioRecorder is not enabled yet",
        "direct off false 8 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|true:Input:EffectToRecorder:Boost|true:Input:Direct:Mic|false:Input:Direct:Mic",
        "effect off 9 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|true:Input:EffectToRecorder:Boost|true:Input:Direct:Mic|false:Input:Direct:Mic|false:Input:EffectToRecorder:Boost",
        "effect on true 10 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|true:Input:EffectToRecorder:Boost|true:Input:Direct:Mic|false:Input:Direct:Mic|false:Input:EffectToRecorder:Boost|true:Input:EffectToRecorder:Boost",
        "device cleaned 1",
        "last connected true 3",
        "recorder cleaned false 0 1 14 true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|false:Input:Feed:Source|true:Input:Feed:Source|true:Input:EffectToRecorder:Boost|true:Input:Direct:Mic|false:Input:Direct:Mic|false:Input:EffectToRecorder:Boost|true:Input:EffectToRecorder:Boost|true:Input:Last:Source|false:Input:Feed:Source|false:Input:EffectToRecorder:Boost|false:Input:Last:Source",
        "other wired true 1 s:true:Output:Other 2",
        "other cleaned 2 s:true:Output:Other|s:false:Output:Other 1",
    ] {
        assert!(log.contains(&line.to_owned()), "{line}: {log:?}");
    }
}
