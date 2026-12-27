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

#[test]
fn a_jumpers_floor_is_lost_by_its_hip_height_until_it_lands() {
    let source = r#"local RunService = game:GetService("RunService")
        local function part(name, size, at, parent)
            local p = Instance.new("Part")
            p.Name, p.Size, p.Position, p.Anchored = name, size, at, parent == workspace
            p.Parent = parent
            return p
        end
        local rigs = {}
        for i, hip in { 1, 2, 4 } do
            for j, power in { 36, 40, 45, 50 } do
                local x = (i * 4 + j) * 20
                part("Floor", Vector3.new(12, 1, 12), Vector3.new(x, -0.5, 0), workspace)
                local model = Instance.new("Model")
                local root = part("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(x, hip + 1, 0), model)
                local humanoid = Instance.new("Humanoid")
                humanoid.HipHeight, humanoid.UseJumpPower, humanoid.JumpPower = hip, true, power
                humanoid.Parent = model
                model.PrimaryPart = root
                model.Parent = workspace
                table.insert(rigs, { hip = hip, root = root, humanoid = humanoid })
            end
        end
        task.wait(1.5)
        local waiting = #rigs
        for _, r in rigs do
            task.spawn(function()
                RunService.Heartbeat:Wait()
                local from, before = r.root.Position.Y, 0
                r.humanoid.Jump = true
                local felt, lost, again = 0, math.huge, false
                for _ = 1, 90 do
                    RunService.Heartbeat:Wait()
                    local state = r.humanoid:GetState()
                    if state == Enum.HumanoidStateType.Landed then break end
                    if r.humanoid.FloorMaterial == Enum.Material.Air then
                        if lost == math.huge then lost = before end
                    elseif lost < math.huge then
                        again = true
                    else
                        felt = math.max(felt, before)
                    end
                    before = r.root.Position.Y - from
                end
                local cutoff = ({ [1] = { 1, 1.2 }, [2] = { 1.9, 1.95 }, [4] = { 3.4, 3.6 } })[r.hip]
                print("jump", r.hip, felt <= cutoff[2], lost > cutoff[1], lost < math.huge, again)
                waiting -= 1
            end)
        end
        while waiting > 0 do task.wait() end
        print("done")"#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Jump", source);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(4.0);
    let out = lines(session.server());
    let mut jumps: Vec<&String> = out.iter().filter(|l| l.starts_with("jump")).collect();
    jumps.sort();
    let expected: Vec<String> = [1, 2, 4]
        .iter()
        .flat_map(|hip| vec![format!("jump {hip} true true true false"); 4])
        .collect();
    assert_eq!(jumps, expected.iter().collect::<Vec<_>>(), "{out:?}");
}
