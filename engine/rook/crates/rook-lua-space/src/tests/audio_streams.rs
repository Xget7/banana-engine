use crate::tests::*;

#[test]
fn audio_streams_have_one_pin_and_fixed_samples() {
    expect(
        r#"
        for _, class in { "AudioStreamReader", "AudioStreamWriter" } do
            local s = Instance.new(class)
            print(class, s.Layout, s.WindowSize, s.SampleFormat, s.SampleRate)
            print(table.concat(s:GetInputPins(), ","), table.concat(s:GetOutputPins(), ","))
            print(pcall(function() s.SampleRate = 44100 end))
            print(pcall(function() s.SampleFormat = Enum.AudioSampleFormat.Int16 end))
            s.Layout, s.WindowSize = Enum.AudioChannelLayout.Mono, Enum.AudioWindowSize.Small
            local copy = s:Clone()
            print(copy.Layout.Name, copy.WindowSize.Name, copy.SampleRate)
        end
        "#,
        0,
        &[
            "AudioStreamReader Enum.AudioChannelLayout.Mono Enum.AudioWindowSize.Medium Enum.AudioSampleFormat.Float32 48000",
            "Input ",
            "false Unable to assign property SampleRate. Property is read only",
            "false Unable to assign property SampleFormat. Property is read only",
            "Mono Small 48000",
            "AudioStreamWriter Enum.AudioChannelLayout.Mono Enum.AudioWindowSize.Medium Enum.AudioSampleFormat.Float32 48000",
            " Output",
            "false Unable to assign property SampleRate. Property is read only",
            "false Unable to assign property SampleFormat. Property is read only",
            "Mono Small 48000",
        ],
    );
}

#[test]
fn audio_stream_wires_connect_and_say_so() {
    expect(
        r#"
        local reader, writer = Instance.new("AudioStreamReader"), Instance.new("AudioStreamWriter")
        reader.Parent, writer.Parent = workspace, workspace
        for _, s in { reader, writer } do
            s.WiringChanged:Connect(function(connected, pin, wire, other)
                print(s.ClassName, connected, pin, wire.ClassName, other.ClassName)
            end)
        end
        local wire = Instance.new("Wire")
        wire.SourceInstance, wire.TargetInstance = writer, reader
        wire.Parent = workspace
        task.wait()
        print(wire.Connected, #reader:GetConnectedWires("Input"), #writer:GetConnectedWires("Output"))
        wire:Destroy()
        task.wait()
        print(#reader:GetConnectedWires("Input"))
        "#,
        4,
        &[
            "AudioStreamWriter true Output Wire AudioStreamReader",
            "AudioStreamReader true Input Wire AudioStreamWriter",
            "true 1 1",
            "AudioStreamWriter false Output Wire AudioStreamReader",
            "AudioStreamReader false Input Wire AudioStreamWriter",
            "0",
        ],
    );
}

#[track_caller]
fn expect_streaming(source: &str, lines: &[&str]) {
    let rt = crate::Runtime::new(
        rook_dom::Dom::new(),
        crate::runtime::scheduler::Clock::Fixed { step: 1.0 / 60.0 },
    )
    .unwrap();
    rt.world_mut().fast_flags = std::sync::Arc::new(
        std::iter::once(("RookAudioStreams".to_string(), "true".to_string())).collect(),
    );
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, 0), lines, "\nsource:\n{source}");
}

#[test]
fn a_stream_is_refused_until_it_is_enabled() {
    expect(
        r#"
        local r, w = Instance.new("AudioStreamReader"), Instance.new("AudioStreamWriter")
        for _, call in {
            function() return r:Read({ buffer.create(4) }) end,
            function() return r:Peek({}) end,
            function() return r:Read(5) end,
            function() return w:Space() end,
            function() return w:Write({ "x" }) end,
            function() return w:Write() end,
        } do
            print(select(2, pcall(call)))
        end
        "#,
        0,
        &[
            "AudioStreamReader is not enabled",
            "AudioStreamReader is not enabled",
            "AudioStreamReader is not enabled",
            "AudioStreamWriter is not enabled",
            "AudioStreamWriter is not enabled",
            "AudioStreamWriter is not enabled",
        ],
    );
}

#[test]
fn a_stream_writer_takes_what_fits() {
    expect_streaming(
        r#"
        local w = Instance.new("AudioStreamWriter")
        w.WindowSize = Enum.AudioWindowSize.Small
        w.Layout = Enum.AudioChannelLayout.Stereo
        local space = w:Space()
        print(space > 0)
        local function buffers(frames, channels)
            local list = {}
            for i = 1, channels do list[i] = buffer.create(frames * 4) end
            return list
        end
        print(w:Write(buffers(100, 2)), space - w:Space())
        print(w:Write(buffers(space, 2)) == space - 100, w:Space(), w:Write(buffers(10, 2)))
        w.Layout = Enum.AudioChannelLayout.Mono
        print(pcall(function() w:Write(buffers(10, 2)) end))
        print(pcall(function() w:Write() end))
        print(pcall(function() w:Write({ "x" }) end))
        w.WindowSize = Enum.AudioWindowSize.Large
        print(w:Space() > space)
        "#,
        &[
            "true",
            "100 100",
            "true 0 0",
            "false AudioStreamWriter:Write takes 1 buffer for the Mono layout, got 2",
            "false Argument 1 missing or nil",
            "false Unable to cast string to buffer",
            "true",
        ],
    );
}

#[test]
fn a_stream_reader_with_nothing_wired_reads_no_frames() {
    expect_streaming(
        r#"
        local r = Instance.new("AudioStreamReader")
        r.Layout = Enum.AudioChannelLayout.Stereo
        local into = { buffer.create(400), buffer.create(400) }
        print(r:Read(into), r:Peek(into))
        print(pcall(function() r:Read({ buffer.create(4) }) end))
        print(pcall(function() r:Peek({}) end))
        "#,
        &[
            "0 0",
            "false AudioStreamReader:Read takes 2 buffers for the Stereo layout, got 1",
            "false AudioStreamReader:Peek takes 2 buffers for the Stereo layout, got 0",
        ],
    );
}
