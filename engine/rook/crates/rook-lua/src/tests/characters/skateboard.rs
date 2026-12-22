//! SkateboardPlatform:ApplySpecificImpulse waits for the next physics step
//! and leaves an anchored platform alone.

use crate::tests::*;

#[test]
fn skateboard_impulse_leaves_an_anchored_platform_alone() {
    expect(
        r#"
        local board = Instance.new("SkateboardPlatform")
        board.Anchored = true
        board.Parent = workspace
        board:ApplySpecificImpulse(Vector3.new(3, -2, 5))
        print("once", board.Velocity)
        board.Velocity = Vector3.new(1, 0, 0)
        board:ApplySpecificImpulse(Vector3.new(0.5, 2, -1))
        print("again", board.Velocity)
        "#,
        0,
        &["once 0, 0, 0", "again 1, 0, 0"],
    );
}

#[test]
fn skateboard_impulse_changes_no_velocity_at_once_and_validates_its_argument() {
    let source = r#"
        local board = Instance.new("SkateboardPlatform")
        board.Parent = workspace
        board:ApplySpecificImpulse(Vector3.new(3, -2, 5))
        print("once", board.Velocity, board.AssemblyLinearVelocity)
        board.Velocity = Vector3.new(1, 0, 0)
        board:ApplySpecificImpulse(Vector3.new(0.5, 2, -1))
        print("again", board.Velocity, board.AssemblyLinearVelocity)
        print("nan", pcall(function() board:ApplySpecificImpulse(Vector3.new(0/0, 0, 0)) end))
        print("speed", board.Velocity)
        print("missing", pcall(function() board:ApplySpecificImpulse() end))
        print("wrong", pcall(function() board:ApplySpecificImpulse("up") end))
        print("table", pcall(function() board:ApplySpecificImpulse({}) end))
        print("no parent", pcall(function() Instance.new("SkateboardPlatform"):ApplySpecificImpulse(Vector3.one) end))
        local other = Instance.new("Part")
        print("part", pcall(function() other:ApplySpecificImpulse(Vector3.new(1, 0, 0)) end))
    "#;
    let lines = [
        "once 0, 0, 0 0, 0, 0",
        "again 1, 0, 0 1, 0, 0",
        "nan true",
        "speed 1, 0, 0",
        "missing false Argument 1 missing or nil",
        "wrong false Unable to cast string to Vector3",
        "table false Unable to cast Array to Vector3",
        "no parent true",
        "part false ApplySpecificImpulse is not a valid member of Part \"Part\"",
    ];
    expect(source, 0, &lines);
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.ClientScript", source, None)
        .unwrap();
    assert_eq!(finish(&rt, 0), lines);
}
