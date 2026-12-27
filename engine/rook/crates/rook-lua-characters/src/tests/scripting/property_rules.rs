use crate::tests::*;

#[test]
fn a_humanoid_entering_workspace_stops_its_limbs_colliding() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Test",
        r#"
        local names = { "HumanoidRootPart", "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftFoot", "Extra" }
        local model = Instance.new("Model")
        local parts = {}
        for i, name in names do
            local part = Instance.new("Part", model)
            part.Name = name
            part.Size = Vector3.one
            part.CFrame = CFrame.new(0, 1500 + i, 0)
            parts[name] = part
            if i > 1 then
                local motor = Instance.new("Motor6D", part)
                motor.Part0 = parts.HumanoidRootPart
                motor.Part1 = part
                motor.C0 = CFrame.new(0, i - 1, 0)
            end
        end
        model.PrimaryPart = parts.HumanoidRootPart
        local hat = Instance.new("Accessory", model)
        local handle = Instance.new("Part", hat)
        handle.Name = "Handle"
        handle.Anchored = true
        local humanoid = Instance.new("Humanoid")
        humanoid.RigType = Enum.HumanoidRigType.R15
        humanoid.RequiresNeck = false
        humanoid.BreakJointsOnDeath = false
        humanoid.Parent = model
        local function show()
            local seen = {}
            for i, name in names do
                seen[i] = parts[name].CanCollide and "1" or "0"
            end
            print(table.concat(seen), humanoid:GetState().Name)
        end
        show()
        print(handle.CanCollide)
        model.Parent = workspace
        show()
        print(handle.CanCollide)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 10),
        ["1111111 None", "true", "1111001 Running", "false",]
    );
}
