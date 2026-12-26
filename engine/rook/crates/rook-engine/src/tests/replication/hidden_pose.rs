use super::delayed::{Delayed, Lag};
use crate::tests::*;

const SETUP: &str = r#"
    local floor = Instance.new("Part")
    floor.Name = "Floor"
    floor.Anchored = true
    floor.Size = Vector3.new(400, 1, 400)
    floor.Position = Vector3.new(0, -0.5, 0)
    floor.Parent = workspace
    local keep = Instance.new("Camera")
    keep.Name = "Keep"
    keep.Parent = workspace
"#;

const DRIVE: &str = r#"
    game:GetService("RunService").Heartbeat:Connect(function()
        local handle = workspace:FindFirstChild("Handle")
        if handle then handle.CFrame += Vector3.new(1, 0, 0) end
    end)
"#;

fn named(dm: &DataModel, name: &str) -> InstanceId {
    let w = dm.runtime.world();
    let ws = w.dom.find_service("Workspace").unwrap();
    (w.dom.descendants(ws).into_iter())
        .find(|&d| w.dom.name(d) == name)
        .unwrap()
}

#[test]
fn a_late_pose_moves_only_an_assembly_its_owner_can_still_see_part_of() {
    for welded_to_a_visible_part in [false, true] {
        let mut server = Server::new(&Options::default()).unwrap();
        use_r6(&server);
        add_script(&server, "ServerScriptService", "Setup", SETUP);
        add_local_script(&server, "Drive", DRIVE);
        server.start();
        let mut s = Delayed::new(server, &[Lag::frames(1, 12)]);
        s.join("A", 1);
        s.run(60);
        s.server()
            .run_extra_script(&format!(
                r#"
                local function part(name, x)
                    local p = Instance.new("Part")
                    p.Name = name
                    p.Size = Vector3.new(2, 2, 2)
                    p.Position = Vector3.new(x, 600, 20)
                    p.Parent = workspace
                    return p
                end
                local handle = part("Handle", 30)
                if {welded_to_a_visible_part} then
                    local w = Instance.new("WeldConstraint")
                    w.Part0, w.Part1 = handle, part("Probe", 32)
                    w.Parent = handle
                end
                handle:SetNetworkOwner(game.Players.A)
                "#
            ))
            .unwrap();
        s.run(40);
        let hidden = if welded_to_a_visible_part {
            "Probe"
        } else {
            "Handle"
        };
        let x = |s: &Delayed| position(s.server(), named(s.server(), hidden)).x;
        let start = if welded_to_a_visible_part { 32.0 } else { 30.0 };
        assert!(x(&s) > start + 5.0, "the client's poses arrive: {}", x(&s));

        s.server()
            .run_extra_script(&format!("workspace.{hidden}.Parent = workspace.Keep"))
            .unwrap();
        let hidden_at = x(&s);
        s.run(40);
        if welded_to_a_visible_part {
            assert!(x(&s) > hidden_at + 5.0, "a part still shows: {}", x(&s));
            continue;
        }
        assert_eq!(x(&s), hidden_at, "poses sent before it was hidden");

        s.server()
            .run_extra_script("workspace.Keep.Handle.Parent = workspace")
            .unwrap();
        s.run(60);
        assert!(
            x(&s) > hidden_at + 5.0,
            "shown again, it is driven: {}",
            x(&s)
        );
    }
}
