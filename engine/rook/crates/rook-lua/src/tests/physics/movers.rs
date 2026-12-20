use crate::tests::*;

/// BodyPosition's deprecated force readers return the force applied last
/// step as a Vector3; a part that isn't a BodyPosition can't call them.
#[test]
fn body_position_last_force_readers() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Position = Vector3.new(0, 1000, 0)
        p.Parent = workspace
        local b = Instance.new("BodyPosition", p)
        local f = b:GetLastForce()
        print(typeof(f), f.X, f.Y, f.Z)
        print(typeof(b:lastForce()), b:lastForce() == b:GetLastForce())
        local ok, err = pcall(function() return p:GetLastForce() end)
        print(ok, string.find(err, "not a valid member", 1, true) ~= nil)
        "#,
        0,
        &["Vector3 0 0 0", "Vector3 true", "false true"],
    );
}

/// BodyVelocity:GetLastForce is documented to always return the zero
/// vector; lastForce reads the last applied force; non-BodyVelocity
/// receivers are denied.
#[test]
fn body_velocity_last_force_readers() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Position = Vector3.new(0, 1000, 0)
        p.Parent = workspace
        local b = Instance.new("BodyVelocity", p)
        local f = b:GetLastForce()
        print(typeof(f), f.X, f.Y, f.Z)
        print(typeof(b:lastForce()), b:lastForce().X, b:lastForce().Y, b:lastForce().Z)
        local ok, err = pcall(function() return p:lastForce() end)
        print(ok, string.find(err, "not a valid member", 1, true) ~= nil)
        "#,
        0,
        &["Vector3 0 0 0", "Vector3 0 0 0", "false true"],
    );
}
