use crate::session::host::{ServerHost, ToServer};
use crate::tests::*;
use rook_lua_characters::{TrackChange, TrackMessage};

const NPC: &str = r#"
    local npc = Instance.new("Model")
    npc.Name = "NPC"
    local root = Instance.new("Part")
    root.Name = "HumanoidRootPart"
    root.Anchored = true
    root.Position = Vector3.new(0, 5, 20)
    root.Parent = npc
    local torso = Instance.new("Part")
    torso.Name = "LowerTorso"
    torso.Position = Vector3.new(0, 5, 20)
    torso.Parent = npc
    local joint = Instance.new("Motor6D")
    joint.Name = "Root"
    joint.Part0 = root
    joint.Part1 = torso
    joint.Parent = torso
    local controller = Instance.new("AnimationController")
    controller.Parent = npc
    local animator = Instance.new("Animator")
    animator.Parent = controller
    npc.Parent = workspace
"#;

const PLAY: &str = r#"
    local animation = Instance.new("Animation")
    animation.AnimationId = "rbxassetid://5"
    _G.track = animator:LoadAnimation(animation)
    _G.track.Looped = true
    _G.track:Play(0)
"#;

const NPC_ANIMATOR: &str = "workspace.NPC.AnimationController.Animator";

fn own(player: &str) -> String {
    format!("game.Players.{player}.Character.Humanoid.Animator")
}

fn playing(dm: &DataModel, animator: &str) -> String {
    dm.run_extra_script(&format!(
        r#"
        local speeds = {{}}
        for _, track in {animator}:GetPlayingAnimationTracks() do
            table.insert(speeds, tostring(track.Speed))
        end
        print(table.concat(speeds, " "))
        "#
    ))
    .unwrap();
    lines(dm).pop().unwrap_or_default()
}

fn yaw(dm: &DataModel) -> f32 {
    let w = dm.runtime.world();
    let ws = w.dom.find_service("Workspace").unwrap();
    let npc = w.dom.find_first_child(ws, "NPC", false).unwrap();
    let torso = w.dom.find_first_child(npc, "LowerTorso", false).unwrap();
    let joint = w.dom.find_first_child(torso, "Root", false).unwrap();
    let transform = w.dom.cframe_property(joint, "Transform").unwrap();
    transform.to_euler_angles_xyz().1
}

fn settle(session: &mut Session, mut done: impl FnMut(&Session) -> bool) {
    let give_up = std::time::Instant::now() + Duration::from_secs(30);
    while !done(session) {
        assert!(std::time::Instant::now() < give_up, "never settled");
        session.step();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_server_track_poses_the_npc_for_clients_there_and_late() {
    let dir = std::env::temp_dir().join(format!("rook-tracks-server-{}", std::process::id()));
    let options = clip_options(&dir);
    let mut session = session_with(&format!("{NPC}{PLAY}"), &["A"], 0.2, &options);
    settle(&mut session, |s| yaw(s.client(0).unwrap()) > 0.2);
    session.join("B", 2).unwrap();
    settle(&mut session, |s| yaw(s.client(1).unwrap()) > 0.2);
    for (change, expected) in [("_G.track:AdjustSpeed(2)", "2"), ("_G.track:Stop(0)", "")] {
        session.server().run_extra_script(change).unwrap();
        session.run_for(0.2);
        for i in 0..2 {
            let client = session.client(i).unwrap();
            assert_eq!(playing(client, NPC_ANIMATOR), expected, "{change} {i}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clients_hold_one_track_per_animation_and_none_played_out_of_their_sight() {
    let dir = std::env::temp_dir().join(format!("rook-tracks-shared-{}", std::process::id()));
    let mut session = session_with(&format!("{NPC}{PLAY}"), &["A"], 0.2, &clip_options(&dir));
    settle(&mut session, |s| yaw(s.client(0).unwrap()) > 0.2);
    let storage = r#"game:GetService("ServerStorage")"#;
    let load = format!(
        r#"
        local animation = Instance.new("Animation")
        animation.AnimationId = "rbxassetid://5"
        _G.other = {NPC_ANIMATOR}:LoadAnimation(animation)
        _G.other:Play(0, 1, 3)
        "#
    );
    for (change, expected) in [
        (load, "3"),
        ("_G.track:AdjustSpeed(2)".to_owned(), "2"),
        ("_G.other:Stop(0)".to_owned(), ""),
        (
            format!(
                "_G.npc = workspace.NPC _G.npc.Parent = {storage} _G.track:Play(0) _G.npc.Parent = workspace"
            ),
            "",
        ),
        ("_G.track:Play(0)".to_owned(), "1"),
        (format!("_G.npc.Parent = {storage}"), "gone"),
        ("_G.npc.Parent = workspace".to_owned(), "1"),
    ] {
        session.server().run_extra_script(&change).unwrap();
        session.run_for(0.3);
        let client = session.client(0).unwrap();
        if expected != "gone" {
            assert_eq!(playing(client, NPC_ANIMATOR), expected, "{change}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_players_own_character_tracks_reach_the_others() {
    let mut session = session_with(NPC, &["A", "B"], 1.0, &Options::default());
    let play = format!(
        r#"
        local animation = Instance.new("Animation")
        animation.AnimationId = "rbxassetid://5"
        _G.track = {}:LoadAnimation(animation)
        _G.track:Play(0)
        {NPC_ANIMATOR}:LoadAnimation(animation):Play(0)
        "#,
        own("A")
    );
    session.client(0).unwrap().run_extra_script(&play).unwrap();
    for (change, expected) in [
        ("", "1"),
        ("_G.track:AdjustSpeed(3)", "3"),
        ("_G.track:Stop(0)", ""),
    ] {
        session.client(0).unwrap().run_extra_script(change).unwrap();
        session.run_for(0.3);
        let seen = [
            session.server(),
            session.client(0).unwrap(),
            session.client(1).unwrap(),
        ];
        for (i, dm) in seen.into_iter().enumerate() {
            assert_eq!(playing(dm, &own("A")), expected, "{change} {i}");
        }
        assert_eq!(playing(session.server(), NPC_ANIMATOR), "", "{change}");
        assert_eq!(
            playing(session.client(1).unwrap(), NPC_ANIMATOR),
            "",
            "{change}"
        );
    }
}

#[test]
fn the_server_bounds_what_a_client_says_about_tracks() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Setup", NPC);
    server.start();
    let mut host = ServerHost::new(server);
    let (a, _) = host.join("A", 1).unwrap();
    let (b, _) = host.join("B", 2).unwrap();
    for _ in 0..60 {
        host.step();
        let _ = host.updates();
    }
    let animator = |path: &str| {
        let w = host.server().runtime.world();
        let mut names = path.split('.');
        let first = w.dom.find_service(names.next().unwrap()).unwrap();
        names.fold(first, |at, name| {
            let child = w.dom.find_first_child(at, name, false);
            child
                .or_else(|| w.dom.ref_property(at, name))
                .unwrap_or_else(|| panic!("{path}"))
        })
    };
    let of_a = animator("Players.A.Character.Humanoid.Animator");
    let of_b = animator("Players.B.Character.Humanoid.Animator");
    let npc = animator("Workspace.NPC.AnimationController.Animator");
    let id = |n: u64| InstanceId::from_ref(rook_types::InstanceRef((1 << 32) | n));
    let play = |track: u64, animator, asset: String, weight: f32, speed: f32, time: f32| {
        ToServer::Track(TrackMessage {
            track: id(track),
            change: TrackChange::Play {
                animator,
                animation: asset,
                looped: Some(true),
                priority: None,
                fade: 0.0,
                weight,
                speed,
                time,
            },
        })
    };
    let change = |track: u64, change| {
        ToServer::Track(TrackMessage {
            track: id(track),
            change,
        })
    };
    let asset = || "rbxassetid://5".to_owned();
    for (name, message) in [
        ("an NPC", play(1, npc, asset(), 1.0, 1.0, 0.0)),
        ("another player's", play(1, of_b, asset(), 1.0, 1.0, 0.0)),
        (
            "endless weight",
            play(1, of_a, asset(), f32::INFINITY, 1.0, 0.0),
        ),
        ("no speed", play(1, of_a, asset(), 1.0, f32::NAN, 0.0)),
        ("negative time", play(1, of_a, asset(), 1.0, 1.0, -1.0)),
        ("huge id", play(1, of_a, "x".repeat(600), 1.0, 1.0, 0.0)),
    ] {
        host.deliver(a, message);
        for animator_path in [own("A"), own("B"), NPC_ANIMATOR.to_owned()] {
            assert_eq!(playing(host.server(), &animator_path), "", "{name}");
        }
    }
    host.deliver(a, play(1, of_a, asset(), 1.0, 1.0, 0.0));
    host.deliver(b, change(1, TrackChange::Stop { fade: 0.0 }));
    host.deliver(a, change(1, TrackChange::Speed(f32::NAN)));
    assert_eq!(playing(host.server(), &own("A")), "1");

    for n in 0..300 {
        host.deliver(b, play(100 + n, of_b, asset(), 1.0, 1.0, 0.0));
        if n % 100 == 99 {
            for _ in 0..60 {
                host.step();
                let _ = host.updates();
            }
        }
    }
    host.deliver(b, change(399, TrackChange::Stop { fade: 0.0 }));
    host.step();
    assert_eq!(playing(host.server(), &own("B")), "1", "past the limit");
    host.deliver(b, change(100, TrackChange::Stop { fade: 0.0 }));
    host.step();
    assert_eq!(playing(host.server(), &own("B")), "");
    host.deliver(b, play(500, of_b, asset(), 1.0, 1.0, 0.0));
    assert_eq!(playing(host.server(), &own("B")), "1", "room again");

    for n in 0..150 {
        host.deliver(
            a,
            play(1, of_a, format!("rbxassetid://{}", 100 + n), 1.0, 1.0, 0.0),
        );
    }
    assert_eq!(playing(host.server(), &own("A")), "1", "one track per id");
    for _ in 0..60 {
        host.step();
        let _ = host.updates();
    }
    for n in 0..150 {
        host.deliver(
            a,
            play(1, of_a, format!("rbxassetid://{}", 1000 + n), 1.0, 1.0, 0.0),
        );
    }
    host.deliver(a, play(2, of_a, asset(), 1.0, 7.0, 0.0));
    assert_eq!(
        playing(host.server(), &own("A")).split(' ').count(),
        2,
        "a known id still plays past the limit"
    );
    host.deliver(
        a,
        play(3, of_a, "rbxassetid://9999".to_owned(), 1.0, 9.0, 0.0),
    );
    assert!(
        !playing(host.server(), &own("A")).contains('9'),
        "too many ids"
    );

    for n in 1..=600 {
        host.deliver(a, change(2, TrackChange::Speed(n as f32)));
    }
    let speeds = playing(host.server(), &own("A"));
    assert!(!speeds.split(' ').any(|s| s == "600"), "rate: {speeds}");
}

const REGISTER: &str = r#"
    local function register(keyframes, turn)
        local sequence = Instance.new("KeyframeSequence")
        for i = 1, keyframes do
            local keyframe = Instance.new("Keyframe")
            keyframe.Time = (i - 1) / 2
            local root = Instance.new("Pose")
            root.Name = "HumanoidRootPart"
            local lower = Instance.new("Pose")
            lower.Name = "LowerTorso"
            lower.CFrame = CFrame.Angles(0, turn * (i % 2), 0)
            root:AddSubPose(lower)
            keyframe:AddPose(root)
            sequence:AddKeyframe(keyframe)
        end
        return game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
    end
    local function play(animator, id)
        local animation = Instance.new("Animation")
        animation.AnimationId = id
        local track = animator:LoadAnimation(animation)
        track:Play(0)
        return track
    end
"#;

fn run(dm: &DataModel, script: &str) -> String {
    dm.run_extra_script(&format!("{REGISTER}{script}")).unwrap();
    lines(dm).pop().unwrap_or_default()
}

#[test]
fn a_registered_clip_reaches_the_other_side_and_is_bounded() {
    let setup = format!("{NPC}{REGISTER} play(animator, register(3, 1))");
    let mut session = session_with(&setup, &["A"], 0.5, &Options::default());
    session.join("B", 2).unwrap();
    for i in 0..2 {
        settle(&mut session, |s| yaw(s.client(i).unwrap()).abs() > 0.2);
    }

    let id = run(
        session.client(0).unwrap(),
        &format!(
            "local id = register(3, 0.5) play({}, id) print(id)",
            own("A")
        ),
    );
    run(
        session.client(0).unwrap(),
        &format!(
            "register(5000, 1) for i = 1, 70 do play({}, register(3, 1 + i / 100)) end",
            own("A")
        ),
    );
    session.run_for(0.5);
    let count = format!(
        "local n = 0 for _, t in {}:GetPlayingAnimationTracks() do if t.Length > 0 then n += 1 end end print(n)",
        own("A")
    );
    assert_eq!(run(session.server(), &count), "64", "clips of one client");
    assert_eq!(run(session.client(1).unwrap(), &count), "64");

    let read = format!(
        r#"print((pcall(function()
            return game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync("{id}")
        end)))"#
    );
    assert_eq!(run(session.server(), &read), "true");
    session.leave(0);
    session.run_for(0.2);
    assert_eq!(
        run(session.server(), &read),
        "false",
        "dropped with its player"
    );
}

#[test]
fn a_received_registered_clip_reads_unloaded_only_until_first_fetched() {
    let setup = format!("{NPC}{REGISTER}");
    let mut session = session_with(&setup, &["A"], 0.5, &Options::default());
    let listen = format!(
        r#"{NPC_ANIMATOR}.AnimationPlayed:Connect(function(t)
            print(t.Looped)
            task.wait(0.5)
            print(t.Looped)
        end)"#
    );
    session
        .client(0)
        .unwrap()
        .run_extra_script(&listen)
        .unwrap();
    for script in [
        "_G.id = register(3, 1) _G.track = play(animator, _G.id)",
        "_G.track:Stop(0)",
        "_G.track:Play(0)",
    ] {
        run_on(
            &mut session,
            &format!("local animator = {NPC_ANIMATOR} {script}"),
        );
    }
    let heard = lines(session.client(0).unwrap());
    assert_eq!(heard, ["false", "true", "true", "true"]);
}

fn run_on(session: &mut Session, script: &str) {
    session
        .server()
        .run_extra_script(&format!("{REGISTER}{script}"))
        .unwrap();
    session.run_for(1.0);
}
