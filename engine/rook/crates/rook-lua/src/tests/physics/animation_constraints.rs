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
