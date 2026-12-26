use crate::tests::*;

#[test]
fn a_floor_edit_after_the_step_is_reported_before_the_next_one() {
    let cases = [
        ("floor.Parent = nil", "Air"),
        ("floor.CanCollide = false", "Air"),
        (
            "floor.Parent = nil workspace:Raycast(Vector3.new(0, 60, 0), Vector3.new(0, -1, 0))",
            "Air",
        ),
        ("root.CFrame += Vector3.new(0, 15, 0)", "Air"),
        ("root.CFrame += Vector3.new(0, 0, 26)", "Wood"),
    ];
    for (edit, material) in cases {
        let source = format!(
            r#"local RunService = game:GetService("RunService")
            local function part(name, size, at, parent)
                local p = Instance.new("Part")
                p.Name, p.Size, p.Position, p.Anchored = name, size, at, parent == workspace
                p.Parent = parent
                return p
            end
            local floor = part("Floor", Vector3.new(30, 1, 30), Vector3.new(0, -0.5, 0), workspace)
            part("Wood", Vector3.new(12, 1, 12), Vector3.new(0, -0.5, 26), workspace).Material =
                Enum.Material.Wood
            local model = Instance.new("Model")
            local root = part("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), model)
            local humanoid = Instance.new("Humanoid")
            humanoid.HipHeight = 2
            humanoid.Parent = model
            model.PrimaryPart = root
            model.Parent = workspace
            for _ = 1, 90 do RunService.Heartbeat:Wait() end
            local before = humanoid.FloorMaterial.Name
            {edit}
            RunService.PreSimulation:Wait()
            print(before, humanoid.FloorMaterial.Name, humanoid:GetState().Name)"#
        );
        let mut server = Server::new(&Options::default()).unwrap();
        add_script(&server, "ServerScriptService", "Edit", &source);
        server.start();
        let mut session = Session::new(server, Options::default());
        session.run_for(2.0);
        let out = lines(session.server());
        let expected = format!("Plastic {material} Running");
        assert!(out.contains(&expected), "{edit}: {out:?}");
    }
}
