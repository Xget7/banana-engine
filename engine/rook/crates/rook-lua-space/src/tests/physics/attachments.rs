use crate::tests::*;

/// Creator Hub Attachment methods: GetAxis/GetSecondaryAxis read the
/// attachment's CFrame axes; SetAxis/SetSecondaryAxis set them keeping the
/// pair orthogonal; GetConstraints snapshots Constraints referencing it.
#[test]
fn attachment_axis_methods_and_constraint_snapshot() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Position = Vector3.new(10, 0, 0)
        local a = Instance.new("Attachment", p)
        local function r(v) local n = math.round(v * 1000) / 1000 if n == 0 then return 0 end return n end
        local function vec(v) return r(v.X) .. "," .. r(v.Y) .. "," .. r(v.Z) end
        print(vec(a:GetAxis()), vec(a:GetSecondaryAxis()))
        a:SetAxis(Vector3.new(0, 0, 1))
        print(vec(a:GetAxis()), vec(a:GetSecondaryAxis()))
        a:SetSecondaryAxis(Vector3.new(1, 1, 0))
        print(vec(a:GetAxis()), vec(a:GetSecondaryAxis()))
        a.Axis = Vector3.new(1, 0, 0)
        print(vec(a:GetAxis()), vec(a:GetSecondaryAxis()))
        a.SecondaryAxis = Vector3.new(0, 0, 1)
        print(vec(a:GetAxis()), vec(a:GetSecondaryAxis()))
        p.CFrame = CFrame.new(10, 0, 0) * CFrame.Angles(0, math.rad(90), 0)
        a.WorldAxis = Vector3.new(0, 0, 1)
        print(vec(a.WorldAxis), vec(a.Axis))
        local function fresh_axis(v)
            local f = Instance.new("Attachment")
            f.Axis = v
            local result = vec(f.Axis) .. " " .. vec(f.SecondaryAxis)
            f:Destroy()
            return result
        end
        print(fresh_axis(Vector3.yAxis))
        print(fresh_axis(Vector3.new(0, -1, 0)))
        print(fresh_axis(Vector3.new(3, 4, 5)))
        print(pcall(a.SetAxis, a, "x"))
        print(pcall(a.SetSecondaryAxis, a))
        local function part(name)
            local q = Instance.new("Part")
            q.Name = name
            q.Parent = workspace
            return q
        end
        local p0, p1 = part("P0"), part("P1")
        local a0, a1 = Instance.new("Attachment", p0), Instance.new("Attachment", p1)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0, hinge.Attachment1 = a0, a1
        hinge.Parent = workspace
        local force = Instance.new("VectorForce")
        force.Attachment0 = a0
        force.Parent = workspace
        local first = a0:GetConstraints()
        print(#first, first[1] == hinge, first[2] == force)
        local extra = Instance.new("RodConstraint")
        extra.Attachment1 = a0
        extra.Parent = workspace
        print(#first, #a0:GetConstraints(), #a1:GetConstraints())
        hinge:Destroy()
        assert(#first == 2 and first[1] == hinge)
        assert(#a0:GetConstraints() == 2 and #a1:GetConstraints() == 0)
        extra.Attachment1 = nil
        assert(#a0:GetConstraints() == 1 and a0:GetConstraints()[1] == force)
        "#,
        0,
        &[
            "1,0,0 0,1,0",
            "0,0,1 0,1,0",
            "0,0,1 0.707,0.707,0",
            "1,0,0 0,1,0",
            "1,0,0 0,0,1",
            "0,0,1 -1,0,0",
            "0,1,0 -1,0,0",
            "0,-1,0 1,0,0",
            "0.424,0.566,0.707 -0.291,0.825,-0.485",
            "false Unable to cast string to Vector3",
            "false Argument 1 missing or nil",
            "2 true true",
            "2 3 1",
        ],
    );
}

#[test]
fn rotation_at_a_quarter_turn_of_yaw_reads_as_in_studio() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Orientation = Vector3.new(0, 90, 0)
        local a = Instance.new("Attachment", p)
        a.Orientation = Vector3.new(0, 90, 0)
        local function r(v)
            if v == 0 then return if 1 / v > 0 then "+0" else "-0" end
            return math.round(v * 100) / 100
        end
        for _, v in { p.Rotation, a.Rotation } do
            print(r(v.X), r(v.Y), r(v.Z))
        end
        "#,
        1,
        &["+0 90 +0", "+0 90 +0"],
    );
}

#[test]
fn a_half_turn_of_yaw_and_roll_reads_positive() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Orientation = Vector3.new(1e12, 0, 0)
        print(math.round(p.Orientation.Y), math.round(p.Orientation.Z))
        "#,
        1,
        &["180 180"],
    );
}
