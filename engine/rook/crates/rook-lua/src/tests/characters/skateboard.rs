//! SkateboardPlatform:ApplySpecificImpulse adds to Velocity on server
//! and client (creator-docs), and leaves an anchored platform alone.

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
fn skateboard_impulse_adds_to_velocity_and_validates_its_argument() {
    expect(
        r#"
        local board = Instance.new("SkateboardPlatform")
        board.Name = "Board"
        board.Parent = workspace
        local welded = Instance.new("Part")
        welded.Name = "Welded"
        welded.Position = Vector3.new(0, 2, 0)
        welded.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = board
        weld.Part1 = welded
        weld.Parent = board
        print("start", board.ClassName, board.Velocity, board.AssemblyLinearVelocity)
        board:ApplySpecificImpulse(Vector3.new(3, -2, 5))
        print("once", board.Velocity, welded.Velocity)
        board.Velocity = Vector3.new(1, 0, 0)
        board:ApplySpecificImpulse(Vector3.new(0.5, 2, -1))
        print("again", board.Velocity, welded.AssemblyLinearVelocity)
        print("missing", pcall(function() board:ApplySpecificImpulse() end))
        print("wrong", pcall(function() board:ApplySpecificImpulse("up") end))
        print("nan", pcall(function() board:ApplySpecificImpulse(Vector3.new(0/0, 0, 0)) end), board.Velocity)
        local other = Instance.new("Part")
        print("part", pcall(function() other:ApplySpecificImpulse(Vector3.new(1, 0, 0)) end))
        "#,
        0,
        &[
            "start SkateboardPlatform 0, 0, 0 0, 0, 0",
            "once 3, -2, 5 3, -2, 5",
            "again 1.5, 2, -1 1.5, 2, -1",
            "missing false Argument 1 missing or nil",
            "wrong false Unable to cast string to Vector3",
            "nan true 0, 0, 0",
            "part false ApplySpecificImpulse is not a valid member of Part \"Part\"",
        ],
    );
}

#[test]
fn skateboard_impulse_works_on_a_client() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.ClientScript",
        r#"
        local board = Instance.new("SkateboardPlatform")
        board.Parent = workspace
        board:ApplySpecificImpulse(Vector3.new(2, 4, 6))
        print("client", board.Velocity)
        print("bad", pcall(function() board:ApplySpecificImpulse({}) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "client 2, 4, 6",
            "bad false Unable to cast Array to Vector3",
        ]
    );
}
