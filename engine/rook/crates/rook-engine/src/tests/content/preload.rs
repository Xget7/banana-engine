use crate::tests::*;

/// PreloadAsync on a client, as observed in Studio: instances stand for
/// their (and their descendants') content, strings load as images,
/// asset id strings fail, empty strings are skipped, an image property
/// holding a sound fails, and the call returns after the last callback.
#[test]
fn preload_async_on_a_client() {
    let mut client = DataModel::new_client(&content_options("preload")).unwrap();
    client
        .run_extra_script(
            r#"
            local CP = game:GetService("ContentProvider")
            local model = Instance.new("Model")
            Instance.new("Decal", model).Texture = "rbxasset://textures/face.png"
            local sound = Instance.new("Decal")
            sound.Texture = "rbxasset://sounds/hit.wav"
            local results = {}
            task.spawn(function()
                CP:PreloadAsync({"rbxasset://textures/face.png", "rbxasset://sounds/hit.wav",
                    "", "rbxassetid://5", "abc", model, sound}, function(id, status)
                    table.insert(results, id .. " " .. status.Name)
                end)
                table.sort(results)
                print(table.concat(results, ", "))
                print("returned", CP.RequestQueueSize)
            end)
            print("waiting", CP.RequestQueueSize)
            "#,
        )
        .unwrap();
    let out = step_until(&mut client, |out| {
        out.iter().any(|l| l.starts_with("returned"))
    });
    assert_eq!(
        out,
        [
            "waiting 6",
            "abc Failure, rbxasset://sounds/hit.wav Failure, \
             rbxasset://sounds/hit.wav Failure, \
             rbxasset://textures/face.png Success, rbxasset://textures/face.png Success, \
             rbxassetid://5 Failure",
            "returned 0",
        ]
    );
}

/// On a server PreloadAsync never returns once there is anything to
/// fetch, and returns at once when there isn't (observed).
#[test]
fn preload_async_on_a_server() {
    let mut s = Server::new(&content_options("preload-server")).unwrap();
    s.run_extra_script(
        r#"
        local CP = game:GetService("ContentProvider")
        task.spawn(function() CP:PreloadAsync({"abc"}) print("never") end)
        CP:PreloadAsync({"", Instance.new("Folder")})
        print("nothing to fetch")
        for _, bad in {"abc", 5} do
            print(pcall(CP.PreloadAsync, CP, bad))
        end
        print(pcall(CP.PreloadAsync, CP, {true}))
        print(pcall(CP.PreloadAsync, CP, {}, 5))
        print(pcall(CP.PreloadAsync, CP, {{}}))
        print(pcall(CP.PreloadAsync, CP, {}, {x = 1}))
        "#,
    )
    .unwrap();
    s.run_for(0.5);
    assert_eq!(
        lines(&s),
        [
            "nothing to fetch",
            "false Unable to cast string to Array",
            "false Unable to cast double to Array",
            "false Unable to cast bool to ContentId",
            "false Unable to cast double to Function",
            "false Unable to cast Array to ContentId",
            "false Unable to cast Dictionary to Function",
        ]
    );
}

fn wav() -> Vec<u8> {
    let samples = 800u32;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + samples * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
    wav.extend([8000u32, 16000].map(u32::to_le_bytes).concat());
    wav.extend([2u16, 16].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend((samples * 2).to_le_bytes());
    wav.resize(44 + samples as usize * 2, 0);
    wav
}

fn hit_sound(name: &str) -> std::path::PathBuf {
    std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("{name}-{}", std::process::id()))
        .join("content/sounds/hit.wav")
}

#[test]
fn a_preloaded_sound_answers_in_the_frame_that_asks_when_runs_must_repeat() {
    let options = content_options("preload-repeats");
    assert!(options.wait_for_sounds);
    std::fs::write(hit_sound("preload-repeats"), wav()).unwrap();
    let mut s = Server::new(&options).unwrap();
    s.run_extra_script(
        r#"
        local CP = game:GetService("ContentProvider")
        local folder = Instance.new("Folder")
        Instance.new("Decal", folder).Texture = "rbxasset://textures/face.png"
        Instance.new("Sound", folder).SoundId = "rbxasset://sounds/hit.wav"
        task.spawn(function()
            CP:PreloadAsync({ folder }, function(id, status) print(id, status.Name) end)
            print("returned")
        end)
        "#,
    )
    .unwrap();
    s.step();
    assert_eq!(lines(&s), ["rbxasset://sounds/hit.wav Success"]);
}

#[test]
fn preload_async_on_a_server_loads_sounds() {
    let options = content_options("preload-server-sound");
    std::fs::write(hit_sound("preload-server-sound"), wav()).unwrap();
    let mut s = Server::new(&options).unwrap();
    s.run_extra_script(
        r#"
        local CP = game:GetService("ContentProvider")
        local folder = Instance.new("Folder")
        Instance.new("Decal", folder).Texture = "rbxasset://textures/face.png"
        local sound = Instance.new("Sound", folder)
        sound.SoundId = "rbxasset://sounds/hit.wav"
        local function preload(label, list)
            CP:PreloadAsync(list, function(id, status) print(label, id, status.Name) end)
            print(label, "returned", CP:GetAssetFetchStatus("rbxasset://textures/face.png").Name)
        end
        task.spawn(preload, "mixed", { folder })
        preload("sound", { sound })
        "#,
    )
    .unwrap();
    let mut out = Vec::new();
    for _ in 0..6000 {
        s.run_for(1.0 / 60.0);
        out.extend(lines(&s));
        if out.iter().any(|l| l.contains("returned")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(
        out,
        [
            "mixed rbxasset://sounds/hit.wav Success",
            "sound rbxasset://sounds/hit.wav Success",
            "sound returned None",
        ]
    );
}

/// AssetFetchStatus and its per-content signal follow the loader's real
/// results: a loaded image ends Success, a file that isn't one Failure.
#[test]
fn fetch_status_and_signal_follow_real_results() {
    let mut client = DataModel::new_client(&content_options("fetch-status")).unwrap();
    client
        .run_extra_script(
            r#"
            local CP = game:GetService("ContentProvider")
            local seen = {}
            for _, id in {"rbxasset://textures/face.png", "rbxasset://sounds/hit.wav"} do
                CP:GetAssetFetchStatusChangedSignal(id):Connect(function(status)
                    table.insert(seen, id:match("[^/]+$") .. " " .. status.Name)
                end)
            end
            print("before", CP:GetAssetFetchStatus("rbxasset://textures/face.png").Name)
            task.spawn(function()
                CP:PreloadAsync({"rbxasset://textures/face.png", "rbxasset://sounds/hit.wav"})
                print("after", CP:GetAssetFetchStatus("rbxasset://textures/face.png").Name,
                    CP:GetAssetFetchStatus("rbxasset://sounds/hit.wav").Name)
                table.sort(seen)
                print("seen", table.concat(seen, ","))
            end)
            "#,
        )
        .unwrap();
    let out = step_until(&mut client, |out| out.iter().any(|l| l.starts_with("seen")));
    assert_eq!(
        out,
        [
            "before None",
            "after Success Failure",
            "seen face.png Loading,face.png Success,hit.wav Failure,hit.wav Loading",
        ]
    );
}

/// The deprecated Preload queues content in the background: the status moves
/// to Success once the loader finishes, a string it can't parse fails at
/// once, and RequestQueueSize counts what is waiting. The loader finishes on
/// its own threads, so the script waits for the queue to drain (bounded)
/// rather than for a fixed delay.
#[test]
fn preload_queues_content_and_updates_status() {
    let mut client = DataModel::new_client(&content_options("preload-status")).unwrap();
    client
        .run_extra_script(
            r#"
            local CP = game:GetService("ContentProvider")
            print("before", CP:GetAssetFetchStatus("rbxasset://textures/face.png").Name)
            CP:Preload("rbxasset://textures/face.png")
            CP:Preload("nonsense")
            print("queued", CP.RequestQueueSize, CP:GetAssetFetchStatus("nonsense").Name)
            -- The loader finishes on other threads: wait for the queue to
            -- drain, bounded so a stuck loader still fails the test.
            local frames = 0
            while CP.RequestQueueSize > 0 and frames < 6000 do
                task.wait()
                frames += 1
            end
            print("after", CP:GetAssetFetchStatus("rbxasset://textures/face.png").Name,
                CP:GetAssetFetchStatus("nonsense").Name, CP.RequestQueueSize)
            print("bad", pcall(CP.Preload, CP, {}))
            "#,
        )
        .unwrap();
    let out = step_until(&mut client, |out| out.iter().any(|l| l.starts_with("bad")));
    assert_eq!(
        out,
        [
            "before None",
            "queued 1 Failure",
            "after Success Failure 0",
            "bad false Unable to cast Array to ContentId",
        ]
    );
}
