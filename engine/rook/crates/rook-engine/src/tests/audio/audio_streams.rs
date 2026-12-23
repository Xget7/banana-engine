use super::sounds::tone_options;
use crate::tests::*;

const WIRE: &str = r#"
    local function wire(a, b)
        local w = Instance.new("Wire")
        w.SourceInstance, w.TargetInstance = a, b
        w.Parent = workspace
    end
    local function make(class)
        local i = Instance.new(class)
        if class == "AudioStreamReader" or class == "AudioStreamWriter" then
            i.Layout = Enum.AudioChannelLayout.Stereo
        end
        i.Parent = workspace
        return i
    end
    local function peak(b, frames)
        local top = 0
        for i = 0, frames - 1 do top = math.max(top, math.abs(buffer.readf32(b, i * 4))) end
        return top
    end
"#;

fn allow_streams(session: &Session, index: usize) {
    session
        .client(index)
        .unwrap()
        .runtime()
        .world_mut()
        .fast_flags = std::sync::Arc::new(
        std::iter::once(("RookAudioStreams".to_string(), "true".to_string())).collect(),
    );
}

fn client_lines(name: &str, source: &str) -> Vec<String> {
    let options = tone_options(name);
    let server = DataModel::new(&options).unwrap();
    add_under(
        &server,
        service(&server, "ReplicatedFirst"),
        "LocalScript",
        "Streams",
        &format!("task.wait(0.2)\n{WIRE}{source}"),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    allow_streams(&session, index);
    session.run_for(1.5);
    lines(session.client(index).unwrap())
}

#[test]
fn a_reader_hears_what_is_wired_into_it() {
    let out = client_lines(
        "audio-stream-reader",
        r#"
        local player, reader, analyzer = make("AudioPlayer"), make("AudioStreamReader"), make("AudioAnalyzer")
        player.Asset, player.Looping, player.Volume = "rbxasset://sounds/tone.wav", true, 0.5
        reader.WindowSize = Enum.AudioWindowSize.Large
        wire(player, reader)
        wire(player, analyzer)
        while not player.IsReady do task.wait() end
        player:Play()
        task.wait(0.4)
        local into = { buffer.create(400), buffer.create(400) }
        print("peeked", reader:Peek(into))
        local first = buffer.readf32(into[1], 40)
        print("read", reader:Read(into), buffer.readf32(into[1], 40) == first)
        local moved = { buffer.create(400), buffer.create(400) }
        reader:Read(moved)
        print("moved on", buffer.tostring(moved[1]) ~= buffer.tostring(into[1]))
        local all = { buffer.create(400000), buffer.create(400000) }
        local frames = reader:Read(all)
        print("drained", frames > 0 and frames < 100000, reader:Read(all))
        print("level", math.abs(peak(all[1], frames) - analyzer.PeakLevel) < 0.01, analyzer.PeakLevel > 0.1)
        task.wait(0.1)
        print("filled again", reader:Peek(all) > 0)
        "#,
    );
    assert_eq!(
        out,
        [
            "peeked 100",
            "read 100 true",
            "moved on true",
            "drained true 0",
            "level true true",
            "filled again true",
        ]
    );
}

#[test]
fn a_writer_plays_its_samples_once() {
    let out = client_lines(
        "audio-stream-writer",
        r#"
        local writer, reader = make("AudioStreamWriter"), make("AudioStreamReader")
        writer.WindowSize, reader.WindowSize = Enum.AudioWindowSize.Large, Enum.AudioWindowSize.Large
        wire(writer, reader)
        task.wait(0.2)
        local into = { buffer.create(400000), buffer.create(400000) }
        reader:Read(into)
        local space = writer:Space()
        local left, right = buffer.create(8000), buffer.create(8000)
        for i = 0, 1999 do
            buffer.writef32(left, i * 4, 0.25)
            buffer.writef32(right, i * 4, -0.75)
        end
        print("wrote", writer:Write({ left, right }), space - writer:Space())
        task.wait(0.075)
        print("consumed", writer:Space() == space)
        local frames, loud, last = reader:Read(into), 0, 0
        for i = 0, frames - 1 do
            local l, r = buffer.readf32(into[1], i * 4), buffer.readf32(into[2], i * 4)
            if l == 0.25 and r == -0.75 then loud += 1 last = i end
        end
        print("heard", loud, frames > last + 1)
        "#,
    );
    assert_eq!(out, ["wrote 2000 2000", "consumed true", "heard 2000 true"]);
}

#[test]
fn a_writers_samples_reach_the_mixer() {
    let options = tone_options("audio-stream-mixer");
    let server = DataModel::new(&options).unwrap();
    add_under(
        &server,
        service(&server, "ReplicatedFirst"),
        "LocalScript",
        "Streams",
        &format!(
            "task.wait(0.2)\n{WIRE}{}",
            r#"
            local writer = make("AudioStreamWriter")
            wire(writer, make("AudioDeviceOutput"))
            local samples = buffer.create(3200)
            for i = 0, 799 do buffer.writef32(samples, i * 4, 0.5) end
            game:GetService("RunService").Heartbeat:Connect(function()
                writer:Write({ samples, samples })
            end)
            "#
        ),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, options);
    let index = session.join("Player1", 1).unwrap();
    allow_streams(&session, index);
    session.run_for(0.5);
    let graph = session.client(index).unwrap().audio_graph();
    let mut runner = rook_audio::graph::Runner::new(48_000);
    runner.sync(&graph);
    let mut heard = Vec::new();
    for _ in 0..30 {
        session.run_for(1.0 / 60.0);
        let mut block = vec![[0.0; 2]; 800];
        runner.follow(&graph);
        runner.render(&mut block);
        heard.extend(block);
    }
    let loud = heard.iter().filter(|f| **f == [0.5, 0.5]).count();
    assert!(loud > heard.len() / 2, "{loud} of {}", heard.len());
}
