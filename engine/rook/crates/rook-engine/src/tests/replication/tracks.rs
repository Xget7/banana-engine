use crate::tests::*;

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
