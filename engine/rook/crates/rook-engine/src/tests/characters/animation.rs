//! Characters' Animate script, installed from the client packages, and
//! the Animators it drives posing joints in a running session
//! (docs/behavior/characters/animation.md). The package files here are
//! stand-ins made by the test: Roblox's own are never copied in.

use crate::tests::*;

const IDENTITY: &str = "<R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22>";

/// An install folder with a stand-in R15 rig (a root part and a lower
/// torso joined by `Root`), a stand-in Animate script, and its children:
/// one StringValue `idle` in a Folder, as the packages' file holds them
/// (Observed: its one root is a Folder `AnimationDefaultChildren`).
fn install(name: &str, animate: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["content/avatar/scripts", "content/avatar/animations"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let rig = format!(
        r#"<roblox version="4"><Item class="Model" referent="M"><Properties><string name="Name">Player</string></Properties>
        <Item class="Part" referent="R"><Properties><string name="Name">HumanoidRootPart</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17</Y><Z>22</Z>{IDENTITY}</CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>2</Y><Z>1</Z></Vector3></Properties></Item>
        <Item class="Part" referent="T"><Properties><string name="Name">LowerTorso</string>
          <CoordinateFrame name="CFrame"><X>0</X><Y>17</Y><Z>22</Z>{IDENTITY}</CoordinateFrame>
          <Vector3 name="size"><X>2</X><Y>1</Y><Z>1</Z></Vector3></Properties>
          <Item class="Motor6D" referent="J"><Properties><string name="Name">Root</string><Ref name="Part0">R</Ref><Ref name="Part1">T</Ref></Properties></Item></Item>
        <Item class="Humanoid" referent="H"><Properties><string name="Name">Humanoid</string><token name="RigType">1</token><float name="HipHeight">2</float></Properties></Item>
        </Item></roblox>"#
    );
    std::fs::write(
        dir.join("content/avatar/characterR15DynamicHeadV2.rbxm"),
        rig,
    )
    .unwrap();
    let health = r#"<roblox version="4"><Item class="Script" referent="S"><Properties><string name="Name">Health</string>
        <ProtectedString name="Source">local humanoid = script.Parent:WaitForChild("Humanoid")
        while true do task.wait(0.1) humanoid.Health += 10 end</ProtectedString></Properties></Item></roblox>"#;
    std::fs::write(
        dir.join("content/avatar/scripts/humanoidHealthRegenScript.rbxmx"),
        health,
    )
    .unwrap();
    std::fs::write(
        dir.join("content/avatar/scripts/humanoidAnimateR15.lua"),
        animate,
    )
    .unwrap();
    let children = r#"<roblox version="4"><Item class="Folder" referent="F"><Properties><string name="Name">AnimationDefaultChildren</string></Properties>
        <Item class="StringValue" referent="I"><Properties><string name="Name">idle</string></Properties></Item></Item></roblox>"#;
    std::fs::write(
        dir.join("content/avatar/animations/humanoidR15AnimateChildren.rbxm"),
        children,
    )
    .unwrap();
    let r6 = format!(
        r#"<roblox version="4"><Item class="LocalScript" referent="A"><Properties><string name="Name">Animate</string>
        <ProtectedString name="Source">{animate}</ProtectedString></Properties>
        <Item class="StringValue" referent="I"><Properties><string name="Name">idle</string></Properties></Item></Item></roblox>"#
    );
    std::fs::write(
        dir.join("content/avatar/scripts/humanoidAnimatePlayEmote.rbxm"),
        r6,
    )
    .unwrap();
    dir
}

fn named(dm: &DataModel, model: InstanceId, name: &str) -> Vec<InstanceId> {
    let dom = &dm.runtime.world().dom;
    (dom.children(model).iter().copied())
        .filter(|&c| dom.name(c) == name)
        .collect()
}

#[test]
fn characters_of_both_rigs_get_the_packages_animate_script() {
    let source = r#"print("animate", script.Parent.Name, script:FindFirstChild("idle") ~= nil)"#;
    let r6 = r#"
        local starter = Instance.new("Model")
        starter.Name = "StarterCharacter"
        local root = Instance.new("Part")
        root.Name, root.Parent = "HumanoidRootPart", starter
        starter.PrimaryPart = root
        local humanoid = Instance.new("Humanoid")
        humanoid.RigType, humanoid.Parent = Enum.HumanoidRigType.R6, starter
        starter.Parent = game:GetService("StarterPlayer")
    "#;
    for (rig, setup) in [("R15", ""), ("R6", r6)] {
        let dir = install(&format!("animate-{rig}"), source);
        let mut session = session_with(setup, &["A"], 0.5, &install_options(&dir));
        let (model, _) = character(session.server(), "A");
        let scripts = named(session.server(), model, "Animate");
        assert_eq!(scripts.len(), 1, "{rig}");
        {
            let w = session.server().runtime.world();
            assert_eq!(w.dom.class_name(scripts[0]), "LocalScript", "{rig}");
            assert_eq!(
                w.dom.string_property(scripts[0], "Source").as_deref(),
                Some(source),
                "{rig}"
            );
        }
        let client = session.client_mut(0).unwrap();
        let out = step_until(client, |out| out.iter().any(|l| l.starts_with("animate")));
        assert!(out.contains(&"animate A true".to_owned()), "{rig} {out:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_wounded_player_regenerates() {
    let dir = install("regenerate", "");
    let setup = r#"
        game.Players.PlayerAdded:Connect(function(player)
            player.CharacterAdded:Connect(function(character)
                local humanoid = character:WaitForChild("Humanoid")
                humanoid.Health = 50
                task.wait(0.5)
                print("regenerated", humanoid.Health > 50)
            end)
        end)
    "#;
    let session = session_with(setup, &["A"], 1.5, &install_options(&dir));
    assert_eq!(lines(session.server()), ["regenerated true"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A place's own child of a default script's name takes the default's
/// place, whatever its class.
#[test]
fn a_starter_character_child_replaces_the_default_script() {
    for (class, name) in [("LocalScript", "Animate"), ("Folder", "Health")] {
        let dir = install(&format!("own-{name}"), r#"print("default")"#);
        let options = install_options(&dir);
        let mut server = Server::new(&options).unwrap();
        let starter = service(&server, "StarterPlayer");
        let scripts = add_under(
            &server,
            starter,
            "StarterCharacterScripts",
            "StarterCharacterScripts",
            "",
        );
        let own = add_under(&server, scripts, class, name, "");
        server.start();
        let mut session = Session::new(server, options);
        session.join("A", 1).unwrap();
        session.run_for(0.5);
        let (model, _) = character(session.server(), "A");
        let found = named(session.server(), model, name);
        assert_eq!(found.len(), 1, "{class} {name}");
        let w = session.server().runtime.world();
        assert_eq!(w.dom.class_name(found[0]), class);
        assert_ne!(found[0], own);
        drop(w);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// An Animate that plays a looping clip, registered by a script or from an
/// asset's file, moves the joint's Transform on the client, frame after
/// frame, and physics carries the posed part.
#[test]
fn a_playing_track_moves_the_characters_joint_on_its_client() {
    let registered = r#"
        local s = Instance.new("KeyframeSequence")
        for i, x in { 0, 1, 0 } do
            local k = Instance.new("Keyframe")
            k.Time = (i - 1) * 0.5
            local top = Instance.new("Pose")
            top.Name = "HumanoidRootPart"
            local pose = Instance.new("Pose")
            pose.Name = "LowerTorso"
            pose.CFrame = CFrame.Angles(0, x, 0)
            top:AddSubPose(pose)
            k:AddPose(top)
            s:AddKeyframe(k)
        end
        local id = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(s)
    "#;
    moves_the_joint("animate-play", registered);
    moves_the_joint("animate-asset", r#"local id = "rbxassetid://5""#);
}

fn turning_clip() -> String {
    let keyframes: String = [(0.0, 0.0f32), (0.5, 1.0), (1.0, 0.0)]
        .map(|(time, yaw)| {
            let (sin, cos) = yaw.sin_cos();
            format!(
                r#"<Item class="Keyframe"><Properties><float name="Time">{time}</float></Properties>
                <Item class="Pose"><Properties><string name="Name">HumanoidRootPart</string></Properties>
                <Item class="Pose"><Properties><string name="Name">LowerTorso</string>
                <CoordinateFrame name="CFrame"><X>0</X><Y>0</Y><Z>0</Z><R00>{cos}</R00><R01>0</R01><R02>{sin}</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>{}</R20><R21>0</R21><R22>{cos}</R22></CoordinateFrame>
                </Properties></Item></Item></Item>"#,
                -sin
            )
        })
        .concat();
    format!(
        r#"<roblox version="4"><Item class="KeyframeSequence"><Properties/>{keyframes}</Item></roblox>"#
    )
}

fn moves_the_joint(name: &str, id: &str) {
    let source = format!(
        r#"{id}
        local a = Instance.new("Animation")
        a.AnimationId = id
        local track = script.Parent:WaitForChild("Humanoid"):LoadAnimation(a)
        track:Play(0)
        repeat task.wait() until track.Length > 0
        print("playing")"#
    );
    let dir = install(name, &source);
    let mut config = rook_content::Config::empty();
    config.cache_dir = Some(dir.join("cache"));
    config.install = rook_content::resolver::install::Install::at(
        &dir,
        rook_content::resolver::install::InstallKind::Custom,
    );
    let resolver = rook_content::Resolver::new(config);
    let cache = resolver.cache().unwrap();
    cache
        .put("asset-5", turning_clip().as_bytes(), "test://5")
        .unwrap();
    let options = Options {
        content: Some(Arc::new(resolver)),
        ..Options::default()
    };
    let mut session = session_with("", &["A"], 0.2, &options);
    let client = session.client_mut(0).unwrap();
    step_until(client, |out| out.iter().any(|l| l == "playing"));
    let joint = |dm: &DataModel| {
        let w = dm.runtime.world();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.find_first_child(players, "A", false).unwrap();
        let model = w.dom.ref_property(player, "Character").unwrap();
        let torso = w.dom.find_first_child(model, "LowerTorso", false).unwrap();
        let joint = w.dom.find_first_child(torso, "Root", false).unwrap();
        let root = w
            .dom
            .find_first_child(model, "HumanoidRootPart", false)
            .unwrap();
        let transform = w.dom.cframe_property(joint, "Transform").unwrap();
        let relative = (w.dom.cframe_property(root, "CFrame").unwrap())
            .to_object_space(w.dom.cframe_property(torso, "CFrame").unwrap());
        (
            transform.to_euler_angles_xyz().1,
            relative.to_euler_angles_xyz().1,
        )
    };
    let mut seen = Vec::new();
    for _ in 0..4 {
        for _ in 0..7 {
            session.step();
        }
        seen.push(joint(session.client(0).unwrap()));
    }
    let yaws: Vec<f32> = seen.iter().map(|s| s.0).collect();
    assert!(yaws.iter().any(|&y| y > 0.2), "{seen:?}");
    assert!(
        yaws.windows(2).all(|w| (w[0] - w[1]).abs() > 1e-3),
        "the pose changes every few frames: {seen:?}"
    );
    // The part follows its joint once physics has stepped.
    let (transform, relative) = *seen.last().unwrap();
    assert!((transform - relative).abs() < 0.05, "{seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
