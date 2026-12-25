use crate::tests::*;

const PAIR: &str = r#"
        local function pair(class)
            local m = Instance.new("Model")
            local a, b = Instance.new("Part"), Instance.new("Part")
            a.Name, b.Name = "Root", "Limb"
            a.Anchored = true
            a.CFrame, b.CFrame = CFrame.new(0, 50, 0), CFrame.new(0, 56, 0)
            a.Parent, b.Parent = m, m
            m.Parent = workspace
            local joint
            if class == "Motor6D" then
                joint = Instance.new("Motor6D")
                joint.C0, joint.C1 = CFrame.new(0, 1, 0), CFrame.new(0, -1, 0)
                joint.Part0, joint.Part1 = a, b
            else
                local near, far = Instance.new("Attachment"), Instance.new("Attachment")
                near.Position, far.Position = Vector3.new(0, 1, 0), Vector3.new(0, -1, 0)
                near.Parent, far.Parent = a, b
                joint = Instance.new(class)
                if class == "AnimationConstraint" then
                    joint.IsKinematic = true
                end
                joint.Attachment0, joint.Attachment1 = near, far
            end
            joint.Parent = b
            return m, a, b, joint
        end
"#;

#[test]
fn a_part_held_through_attachments_is_joined_as_a_motor_holds_it() {
    let source = format!(
        r#"{PAIR}
        for _, class in {{ "Motor6D", "AnimationConstraint", "RigidConstraint" }} do
            local m, a, b, joint = pair(class)
            print(class, #a:GetJoints(), b:GetJoints()[1] == joint)
            b.CFrame += Vector3.new(0, 0, 3)
            print(a.Position.Z, b.Position - a.Position)
            a.CFrame += Vector3.new(0, 0, 5)
            print(b.Position - a.Position)
            m:BreakJoints()
            print(joint.Parent == b)
            m:Destroy()
        end
        "#
    );
    expect(
        &source,
        0,
        &[
            "Motor6D 1 true",
            "3 0, 2, 0",
            "0, 2, 0",
            "false",
            "AnimationConstraint 1 true",
            "3 0, 2, 0",
            "0, 2, 0",
            "false",
            "RigidConstraint 1 true",
            "3 0, 2, 0",
            "0, 2, 0",
            "true",
        ],
    );
}

#[test]
fn a_kinematic_one_is_active_until_disabled() {
    let source = format!(
        r#"{PAIR}
        local _, _, _, joint = pair("AnimationConstraint")
        print(joint.Active)
        joint.Enabled = false
        print(joint.Active)
        "#
    );
    expect(&source, 0, &["true", "false"]);
}

#[test]
fn a_new_attachment_frame_waits_for_a_step() {
    let source = format!(
        r#"{PAIR}
        local _, a, b, joint = pair("AnimationConstraint")
        print(b.Position - a.Position)
        joint.Attachment0.Position = Vector3.new(0, 2, 0)
        print(b.Position - a.Position)
        "#
    );
    expect(&source, 0, &["0, 2, 0", "0, 2, 0"]);
}

#[test]
fn part0_part1_c0_and_c1_read_its_attachments_and_refuse_writes() {
    let source = format!(
        r#"{PAIR}
        local _, a, b, joint = pair("AnimationConstraint")
        print(joint.Part0 == a, joint.Part1 == b, joint.C0.Position, joint.C1.Position)
        for _, name in {{ "C0", "C1", "Part0", "Part1" }} do
            print(pcall(function() joint[name] = joint[name] end))
        end
        local fired = 0
        joint:GetPropertyChangedSignal("Transform"):Connect(function() fired += 1 end)
        joint.Transform = CFrame.new(1, 0, 0)
        task.wait()
        print(fired)
        joint.Attachment1.Parent = nil
        print(joint.Part1)
        "#
    );
    let refused = |name| format!("false Unable to assign property {name}. Property is read only");
    let (c0, c1, part0, part1) = (
        refused("C0"),
        refused("C1"),
        refused("Part0"),
        refused("Part1"),
    );
    expect(
        &source,
        4,
        &[
            "true true 0, 1, 0 0, -1, 0",
            &c0,
            &c1,
            &part0,
            &part1,
            "0",
            "nil",
        ],
    );
}

#[test]
fn building_a_rig_keeps_the_constraint_that_names_a_joint() {
    expect(
        r#"
        local model = Instance.new("Model")
        local humanoid = Instance.new("Humanoid")
        local parts = {}
        for i, name in { "HumanoidRootPart", "LowerTorso" } do
            local part = Instance.new("Part")
            part.Name, part.CFrame = name, CFrame.new(0, 50 + 9 * i, 0)
            local at = Instance.new("Attachment")
            at.Name, at.Position = "RootRigAttachment", Vector3.new(0, 3 - 2 * i, 0)
            at.Parent, part.Parent = part, model
            parts[i] = part
        end
        local root, torso = parts[1], parts[2]
        local held = Instance.new("AnimationConstraint")
        held.Name, held.IsKinematic, held.Parent = "Root", true, torso
        humanoid.Parent, model.Parent = model, workspace
        humanoid:BuildRigFromAttachments()
        local motors = 0
        for _, d in model:GetDescendants() do
            if d:IsA("Motor6D") then
                motors += 1
            end
        end
        print(motors, held.Part0 == root, held.Part1 == torso, torso.Position - root.Position)
        "#,
        0,
        &["0 true true 0, 2, 0"],
    );
}

#[test]
fn a_position_write_moves_the_assembly_from_its_root_and_nothing_from_the_held_part() {
    let source = format!(
        r#"{PAIR}
        for _, class in {{ "Motor6D", "AnimationConstraint", "RigidConstraint" }} do
            local m, a, b = pair(class)
            local function show()
                print(class, math.round(a.Position.X), math.round(b.Position.X))
            end
            b.Position += Vector3.new(3, 0, 0)
            show()
            b.Orientation = Vector3.new(0, 0, 90)
            print(class, b.Orientation.Z)
            a.Position += Vector3.new(4, 0, 0)
            show()
            a.Anchored = false
            print(class, a.AssemblyRootPart.Name)
            m:Destroy()
        end
        local m, a, b = pair("AnimationConstraint")
        a.Anchored = false
        a.Position += Vector3.new(3, 0, 0)
        print(a.Position.X, b.Position.X)
        b.Position += Vector3.new(5, 0, 0)
        print(a.Position.X, b.Position.X)
        "#
    );
    expect(
        &source,
        0,
        &[
            "Motor6D 0 3",
            "Motor6D 90",
            "Motor6D 4 3",
            "Motor6D Limb",
            "AnimationConstraint 0 0",
            "AnimationConstraint 0",
            "AnimationConstraint 4 4",
            "AnimationConstraint Limb",
            "RigidConstraint 0 0",
            "RigidConstraint 0",
            "RigidConstraint 4 4",
            "RigidConstraint Limb",
            "0 0",
            "5 5",
        ],
    );
}
