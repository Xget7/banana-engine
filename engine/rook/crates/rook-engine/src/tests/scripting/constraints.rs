use crate::tests::*;

fn printed(source: &str, seconds: f64) -> Vec<String> {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(seconds);
    lines(&s)
}

const RIG: &str = r##"
local V = Vector3.new
local at = V(0, 500, 0)
local function block(position, props)
    local part = Instance.new("Part")
    part.Size = V(2, 2, 2)
    part.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
    part.CanCollide = false
    part.CFrame = CFrame.new(position)
    for key, value in props or {} do
        part[key] = value
    end
    part.Parent = workspace
    return part
end
local function hook(part, frame)
    local at = Instance.new("Attachment")
    at.CFrame = frame or CFrame.identity
    at.Parent = part
    return at
end
local function float(part)
    local lift = Instance.new("VectorForce")
    lift.Attachment0 = hook(part)
    lift.RelativeTo = Enum.ActuatorRelativeTo.World
    lift.ApplyAtCenterOfMass = true
    lift.Force = V(0, part:GetMass() * workspace.Gravity, 0)
    lift.Parent = part
    return part
end
local function join(class, a, b, props)
    local joint = Instance.new(class)
    if joint:IsA("Constraint") then
        joint.Attachment0, joint.Attachment1 = hook(a), hook(b)
    else
        joint.Part0, joint.Part1 = a, b
    end
    for key, value in props or {} do
        joint[key] = value
    end
    joint.Parent = a
    return joint
end
local function near(x, step)
    local n = math.round(x / step) * step
    return n == 0 and 0 or n
end
"##;

fn rigged(source: &str, seconds: f64) -> Vec<String> {
    printed(&format!("{RIG}\n{source}"), seconds)
}

#[test]
fn joined_parts_that_do_not_collide_say_so() {
    let source = r##"
        for i, class in { "HingeConstraint", "BallSocketConstraint", "NoCollisionConstraint", "RopeConstraint", "PrismaticConstraint" } do
            local a = block(at + V(i * 50, 0, 0), { Anchored = true, CanCollide = true })
            local b = block(at + V(i * 50 + 20, 0, 0), { Anchored = true, CanCollide = true })
            local other = block(at + V(i * 50, 20, 0), { Anchored = true, CanCollide = true })
            local before = a:CanCollideWith(b)
            local joint = join(class, a, b)
            local held = { a:CanCollideWith(b), b:CanCollideWith(a), a:CanCollideWith(other) }
            joint.Enabled = false
            local off = a:CanCollideWith(b)
            joint.Enabled = true
            joint.Parent = game:GetService("ReplicatedStorage")
            print(class, before, table.concat({ tostring(held[1]), tostring(held[2]), tostring(held[3]) }, " "), off, a:CanCollideWith(b))
        end
    "##;
    assert_eq!(
        rigged(source, 0.1),
        [
            "HingeConstraint true false false true true true",
            "BallSocketConstraint true false false true true true",
            "NoCollisionConstraint true false false true true true",
            "RopeConstraint true true true true true true",
            "PrismaticConstraint true true true true true true",
        ]
    );
}

#[test]
fn hinged_parts_swing_through_each_other() {
    let source = r##"
        for i, class in { "HingeConstraint", "BallSocketConstraint", "RopeConstraint" } do
            local a = block(at + V(i * 50, 0, 0), { Anchored = true, CanCollide = true })
            local b = block(at + V(i * 50 + 1.55, 0, 0), { CanCollide = true, Size = V(1, 1, 1) })
            local joint = join(class, a, b)
            joint.Attachment0.CFrame = CFrame.fromAxisAngle(V(0, 1, 0), math.pi / 2)
            joint.Attachment1.CFrame = CFrame.new(-1.55, 0, 0) * joint.Attachment0.CFrame
            local lowest = 0
            for _ = 1, 40 do
                task.wait()
                lowest = math.min(lowest, b.Position.Y - a.Position.Y)
            end
            print(class, lowest < -1.4 and lowest > -1.7)
        end
    "##;
    assert_eq!(
        rigged(source, 3.0),
        [
            "HingeConstraint true",
            "BallSocketConstraint true",
            "RopeConstraint false"
        ]
    );
}

#[test]
fn a_humanoid_does_not_stand_on_what_it_does_not_collide_with() {
    let source = r##"
        local stands = {}
        for i, case in { "nothing", "root", "limb", "disabled" } do
            local where = at + V(i * 50, 0, 0)
            local floor = block(where - V(0, 1, 0), { Anchored = true, CanCollide = true, Size = V(20, 2, 20) })
            local model = Instance.new("Model")
            local root = block(where + V(0, 3, 0), { Name = "HumanoidRootPart", Size = V(2, 2, 1), CanCollide = true })
            local head = block(where + V(0, 4.5, 0), { Name = "Head", Size = V(1, 1, 1) })
            join("WeldConstraint", root, head)
            root.Parent, head.Parent = model, model
            local humanoid = Instance.new("Humanoid")
            humanoid.RigType = Enum.HumanoidRigType.R15
            humanoid.HipHeight = 2
            humanoid.RequiresNeck = false
            humanoid.Parent = model
            model.Parent = workspace
            if case ~= "nothing" then
                join("NoCollisionConstraint", case == "limb" and head or root, floor, { Enabled = case ~= "disabled" })
            end
            stands[i] = { case, root, humanoid, where.Y }
        end
        task.wait(0.8)
        for _, row in stands do
            local height = row[2].Position.Y - row[4]
            print(row[1], height < -3 and "fell" or near(height, 0.5), row[3].FloorMaterial.Name)
        end
    "##;
    assert_eq!(
        rigged(source, 1.0),
        [
            "nothing 3 Plastic",
            "root fell Air",
            "limb 3 Plastic",
            "disabled 3 Plastic"
        ]
    );
}

#[test]
fn a_weld_constraint_is_active_while_it_holds_its_parts() {
    let source = r##"
        local a, b = block(at), block(at + V(5, 0, 0))
        local weld = Instance.new("WeldConstraint")
        print("new", weld.Active)
        weld.Part0, weld.Part1 = a, b
        weld.Parent = a
        print("in Workspace", weld.Active)
        weld.Enabled = false
        print("disabled", weld.Active)
        weld.Enabled = true
        print("enabled", weld.Active)
        weld.Part1 = nil
        print("without a part", weld.Active)
        weld.Part1 = b
        b.Parent = game:GetService("ReplicatedStorage")
        print("part away", weld.Active)
        b.Parent = workspace
        weld.Parent = game:GetService("ReplicatedStorage")
        print("weld away", weld.Active)
        weld.Parent = b
        task.wait(0.1)
        print("back", weld.Active, a.AssemblyRootPart == b.AssemblyRootPart)
    "##;
    assert_eq!(
        rigged(source, 0.3),
        [
            "new false",
            "in Workspace true",
            "disabled false",
            "enabled true",
            "without a part false",
            "part away false",
            "weld away false",
            "back true true",
        ]
    );
}

#[test]
fn a_hinge_servo_past_half_a_turn_settles_on_that_angle() {
    let source = r##"
        for i, target in { 90, 200, -270, 180, 540 } do
            local a = block(at + V(i * 50, 0, 0), { Anchored = true })
            local b = float(block(at + V(i * 50, 0, 0)))
            local servo = join("HingeConstraint", a, b, {
                ActuatorType = Enum.ActuatorType.Servo,
                AngularSpeed = 20,
                ServoMaxTorque = math.huge,
                TargetAngle = target,
            })
            task.wait(1)
            local off = (servo.CurrentAngle - target + 180) % 360 - 180
            print(target, near(off, 1), near(b.AssemblyAngularVelocity.Magnitude, 0.1))
        end
    "##;
    assert_eq!(
        rigged(source, 6.0),
        ["90 0 0", "200 0 0", "-270 0 0", "180 0 0", "540 0 0"]
    );
}

#[test]
fn a_limited_servo_reaches_a_target_past_half_a_turn_within_its_limits() {
    let source = r##"
        local a = block(at, { Anchored = true })
        local b = float(block(at))
        local servo = join("HingeConstraint", a, b, {
            ActuatorType = Enum.ActuatorType.Servo,
            AngularSpeed = 20,
            ServoMaxTorque = math.huge,
            LimitsEnabled = true,
            LowerAngle = -170,
            UpperAngle = 170,
            TargetAngle = 160,
        })
        task.wait(1)
        print(near(servo.CurrentAngle, 1))
        servo.TargetAngle = 200
        task.wait(1)
        print(near(servo.CurrentAngle, 1))
    "##;
    assert_eq!(rigged(source, 2.5), ["160", "-160"]);
}

#[test]
fn friction_in_a_ball_socket_holds_a_load_and_slows_a_spin() {
    let source = r##"
        for _, case in { { 0, "falls" }, { 100, "falls" }, { 1e6, "holds" } } do
            at += V(50, 0, 0)
            local a = block(at, { Anchored = true })
            local b = block(at + V(4, 0, 0))
            local joint = join("BallSocketConstraint", a, b, { MaxFrictionTorque = case[1] })
            joint.Attachment0.Position = V(2, 0, 0)
            joint.Attachment1.Position = V(-2, 0, 0)
            task.wait(0.3)
            print(case[1], b.Position.Y - a.Position.Y < -0.5 and "falls" or "holds")
        end
        for _, axis in { V(1, 0, 0), V(0, 1, 0), V(0, 0, 1) } do
            local speeds = {}
            for _, torque in { 0, 10 } do
                at += V(50, 0, 0)
                local a, b = block(at, { Anchored = true }), float(block(at))
                join("BallSocketConstraint", a, b, { MaxFrictionTorque = torque })
                b.AssemblyAngularVelocity = axis * 5
                task.wait(0.5)
                table.insert(speeds, b.AssemblyAngularVelocity:Dot(axis))
            end
            local inertia = 8 * 4 / 6
            print(near((speeds[1] - speeds[2]) * inertia / 10, 0.1))
        end
    "##;
    assert_eq!(
        rigged(source, 5.0),
        ["0 falls", "100 falls", "1000000 holds", "0.5", "0.5", "0.5"]
    );
}

#[test]
fn a_rigid_constraint_follows_its_bones_transform() {
    let source = r##"
        local function rig(nested)
            at += V(50, 0, 0)
            local a, b = block(at, { Anchored = true }), block(at + V(0, 5, 0))
            local bone = Instance.new("Bone")
            bone.CFrame = CFrame.new(0, 2, 0)
            bone.Parent = a
            local held = bone
            if nested then
                held = Instance.new("Bone")
                held.CFrame = CFrame.new(1, 0, 0)
                held.Parent = bone
            end
            local rigid = Instance.new("RigidConstraint")
            rigid.Attachment0, rigid.Attachment1 = held, hook(b)
            rigid.Parent = a
            return a, b, bone
        end
        for _, nested in { false, true } do
            local a, b, bone = rig(nested)
            task.wait(0.1)
            local function tell()
                local way = a.CFrame:PointToObjectSpace(b.Position)
                print(near(way.X, 0.1), near(way.Y, 0.1), near(way.Z, 0.1), near(math.deg(select(3, b.CFrame:ToOrientation())), 1))
            end
            tell()
            bone.Transform = CFrame.new(0, 1, 0) * CFrame.Angles(0, 0, math.pi / 2)
            task.wait(0.1)
            tell()
        end
    "##;
    assert_eq!(
        rigged(source, 1.0),
        ["0 2 0 0", "0 3 0 90", "1 2 0 0", "0 4 0 90"]
    );
}
