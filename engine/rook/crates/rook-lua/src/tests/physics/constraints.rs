use crate::tests::*;

/// Constraint's deprecated debug accessors return Vector3s for a valid
/// body id and reject missing or non-integer arguments.
#[test]
fn constraint_debug_methods_validate_and_return_vectors() {
    expect(
        r#"
        local p0 = Instance.new("Part")
        p0.Anchored = true
        p0.CanCollide = false
        p0.Position = Vector3.new(0, 1000, 0)
        p0.Parent = workspace
        local p1 = Instance.new("Part")
        p1.CanCollide = false
        p1.Position = Vector3.new(0, 1000, 0)
        p1.Parent = workspace
        local a0 = Instance.new("Attachment", p0)
        local a1 = Instance.new("Attachment", p1)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0, hinge.Attachment1 = a0, a1
        hinge.Parent = workspace
        local f0 = hinge:GetDebugAppliedForce(0)
        local f1 = hinge:GetDebugAppliedForce(1)
        local t0 = hinge:GetDebugAppliedTorque(0)
        print(typeof(f0), f0.X, f0.Y, f0.Z, typeof(t0), typeof(f1))
        print(hinge:GetDebugAppliedForce(-1), hinge:GetDebugAppliedTorque(2))
        print(pcall(hinge.GetDebugAppliedForce, hinge))
        print(pcall(hinge.GetDebugAppliedTorque, hinge, "x"))
        "#,
        0,
        &[
            "Vector3 0 0 0 Vector3 Vector3",
            "0, 0, 0 0, 0, 0",
            "false Argument 1 missing or nil",
            "false Unable to cast string to int64",
        ],
    );
}
