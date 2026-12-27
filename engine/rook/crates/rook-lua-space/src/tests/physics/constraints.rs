use crate::tests::*;

#[test]
fn hinge_constraint_debug_queries_report_unsupported() {
    expect(
        r#"
        local p0 = Instance.new("Part")
        p0.Anchored = true
        p0.CanCollide = false
        p0.Position = Vector3.new(0, 1000, 0)
        p0.Parent = workspace
        local p1 = Instance.new("Part")
        p1.Anchored = true
        p1.CanCollide = false
        p1.Position = Vector3.new(4, 1000, 0)
        p1.Parent = workspace
        local a0 = Instance.new("Attachment", p0)
        local a1 = Instance.new("Attachment", p1)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0, hinge.Attachment1 = a0, a1
        hinge.Parent = workspace
        local function attempt(label, fn)
            local ok, value = pcall(fn)
            print(label, value)
        end
        attempt("force-body0", function() return hinge:GetDebugAppliedForce(0) end)
        attempt("force-body1", function() return hinge:GetDebugAppliedForce(1) end)
        attempt("torque-body0", function() return hinge:GetDebugAppliedTorque(0) end)
        attempt("torque-body1", function() return hinge:GetDebugAppliedTorque(1) end)
        attempt("force-negative", function() return hinge:GetDebugAppliedForce(-1) end)
        attempt("force-out-of-range", function() return hinge:GetDebugAppliedForce(2) end)
        attempt("torque-out-of-range", function() return hinge:GetDebugAppliedTorque(2) end)
        attempt("force-fractional", function() return hinge:GetDebugAppliedForce(1.5) end)
        attempt("torque-fractional", function() return hinge:GetDebugAppliedTorque(0.5) end)
        attempt("force-missing", function() return hinge:GetDebugAppliedForce() end)
        attempt("torque-missing", function() return hinge:GetDebugAppliedTorque() end)
        attempt("force-nil", function() return hinge:GetDebugAppliedForce(nil) end)
        attempt("force-string", function() return hinge:GetDebugAppliedForce("x") end)
        attempt("force-extra-arg", function() return hinge:GetDebugAppliedForce(0, "extra") end)
        hinge:Destroy()
        attempt("destroyed-force", function() return hinge:GetDebugAppliedForce(0) end)
        attempt("destroyed-torque", function() return hinge:GetDebugAppliedTorque(0) end)
        "#,
        0,
        &[
            "force-body0 Querying applied forces is not currently supported.",
            "force-body1 Querying applied forces is not currently supported.",
            "torque-body0 Querying applied forces is not currently supported.",
            "torque-body1 Querying applied forces is not currently supported.",
            "force-negative Querying applied forces is not currently supported.",
            "force-out-of-range Querying applied forces is not currently supported.",
            "torque-out-of-range Querying applied forces is not currently supported.",
            "force-fractional Querying applied forces is not currently supported.",
            "torque-fractional Querying applied forces is not currently supported.",
            "force-missing Argument 1 missing or nil",
            "torque-missing Argument 1 missing or nil",
            "force-nil Argument 1 missing or nil",
            "force-string Unable to cast string to int",
            "force-extra-arg Querying applied forces is not currently supported.",
            "destroyed-force Querying applied forces is not currently supported.",
            "destroyed-torque Querying applied forces is not currently supported.",
        ],
    );
}

#[test]
fn constraint_debug_methods_validate_before_reporting_unsupported() {
    expect(
        r#"
        local names={"HingeConstraint","BallSocketConstraint","RodConstraint","RopeConstraint","SpringConstraint","RigidConstraint","PrismaticConstraint","CylindricalConstraint","UniversalConstraint","PlaneConstraint","TorsionSpringConstraint","AlignPosition","AlignOrientation","AngularVelocity","LinearVelocity","VectorForce","Torque","LineForce"}
        for _, name in ipairs(names) do
            local c = Instance.new(name)
            for _, method in ipairs({"GetDebugAppliedForce", "GetDebugAppliedTorque"}) do
                local function check(id, expected)
                    local ok, value = pcall(c[method], c, id)
                    assert(not ok and value == expected, name .. "." .. method .. ": " .. tostring(value))
                end
                check(0, "Querying applied forces is not currently supported.")
                check("x", "Unable to cast string to int")
                check(nil, "Argument 1 missing or nil")
            end
            c:Destroy()
        end
        print(#names)
        "#,
        0,
        &["18"],
    );
}
