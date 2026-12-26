//! BodyForce, BodyThrust, RocketPropulsion, VectorForce, Torque and part
//! velocities. Expected values were observed in Studio 0.742 with 2×2×2
//! plastic parts (mass 5.6).

use glam::Vec3;
use rook_dom::Dom;
use rook_types::{CFrame, Value};

use super::movers::{cube, hold, spin, velocity};
use super::{block, child, part, position, run, set, v3};
use crate::assembly::Impulse;
use crate::{Command, Physics};

#[test]
fn body_force_and_thrust() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let f = cube(&mut dom, 0.0);
    child(&mut dom, "BodyForce", f, &[("Force", v3(56.0, 0.0, 0.0))]);
    // A thrust's force is in the part's frame: turned 90° about Y, its X
    // points along world -Z. Off-center it also turns the part.
    let t = cube(&mut dom, 20.0);
    set(
        &mut dom,
        t,
        "CFrame",
        Value::CFrame(
            CFrame::from_position(Vec3::new(20.0, 1000.0, 0.0))
                * CFrame::angles(0.0, std::f32::consts::FRAC_PI_2, 0.0),
        ),
    );
    child(&mut dom, "BodyThrust", t, &[("Force", v3(56.0, 0.0, 0.0))]);
    let r = cube(&mut dom, 40.0);
    set(
        &mut dom,
        r,
        "CFrame",
        Value::CFrame(
            CFrame::from_position(Vec3::new(40.0, 1000.0, 0.0))
                * CFrame::angles(0.0, std::f32::consts::FRAC_PI_2, 0.0),
        ),
    );
    hold(&mut dom, r);
    child(
        &mut dom,
        "BodyThrust",
        r,
        &[
            ("Force", v3(0.0, 0.0, 3.7333)),
            ("Location", v3(0.0, 1.0, 0.0)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    assert!((velocity(&dom, f) - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-3);
    assert!((velocity(&dom, t) - Vec3::new(0.0, 0.0, -5.0)).length() < 1e-3);
    // Observed: -1 rad/s² about world Z.
    let w = spin(&dom, r);
    assert!((w - Vec3::new(0.0, 0.0, -0.5)).length() < 0.02, "{w}");
}

#[test]
fn movers_act_on_the_whole_assembly() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let a = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::splat(4.0),
        false,
    );
    let b = block(&mut dom, Vec3::new(3.0, 1000.0, 0.0), false);
    child(
        &mut dom,
        "WeldConstraint",
        a,
        &[
            ("Part0", Value::Ref(Some(a.to_ref()))),
            ("Part1", Value::Ref(Some(b.to_ref()))),
        ],
    );
    // Total mass 50.4: 1 stud/s² (observed), and no spin.
    child(
        &mut dom,
        "BodyVelocity",
        b,
        &[
            ("Velocity", v3(100.0, 0.0, 0.0)),
            ("MaxForce", v3(50.4, 0.0, 0.0)),
        ],
    );
    // Anchored parts don't move.
    let c = part(&mut dom, Vec3::new(20.0, 1000.0, 0.0), Vec3::ONE, true);
    child(
        &mut dom,
        "BodyPosition",
        c,
        &[("Position", v3(30.0, 1000.0, 0.0))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    assert!((velocity(&dom, a).x - 0.5).abs() < 0.01);
    assert!(spin(&dom, a).length() < 1e-3);
    assert_eq!(position(&dom, c), Vec3::new(20.0, 1000.0, 0.0));
}

#[test]
fn rocket_flies_to_its_target_once_fired() {
    let mut dom = Dom::new();
    let target = part(&mut dom, Vec3::new(100.0, 1000.0, 0.0), Vec3::ONE, true);
    let p = cube(&mut dom, 0.0);
    let rocket = child(
        &mut dom,
        "RocketPropulsion",
        p,
        &[("Target", Value::Ref(Some(target.to_ref())))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    assert!(position(&dom, p).y < 999.5, "falls until fired");
    let start = position(&dom, p);

    physics.command(Command::FireRocket(rocket));
    run(&mut physics, &mut dom, 0.5);
    // Straight at the target at MaxSpeed (observed 28.8 to 30), holding
    // against gravity.
    let v = velocity(&dom, p);
    let dir = (Vec3::new(100.0, 1000.0, 0.0) - position(&dom, p)).normalize();
    assert!((v.length() - 30.0).abs() < 1.5, "{v}");
    assert!(v.normalize().dot(dir) > 0.999, "{v} {dir}");
    assert!(position(&dom, p).y > start.y - 1.0);
    assert!(physics.take_reached().is_empty());

    run(&mut physics, &mut dom, 3.5);
    assert_eq!(physics.take_reached(), vec![rocket]);
    let at = position(&dom, p);
    assert!(at.distance(Vec3::new(100.0, 1000.0, 0.0)) <= 4.0, "{at}");
    // It holds there until aborted.
    run(&mut physics, &mut dom, 0.5);
    assert!(velocity(&dom, p).length() < 0.5);
    physics.command(Command::AbortRocket(rocket));
    run(&mut physics, &mut dom, 0.5);
    assert!(velocity(&dom, p).y < -90.0);
}

#[test]
fn rocket_spends_its_thrust_against_gravity_first() {
    let far_side = Vec3::new(200.0, 0.0, 0.0);
    let far_up = Vec3::new(0.0, 200.0, 0.0);
    for (thrust, offset, wanted) in [
        (4000.0, far_side, Vec3::new(0.0, -107.5, 0.0)),
        (10000.0, far_side, Vec3::new(20.7, 0.0, 0.0)),
        (10000.0, far_up, Vec3::new(0.0, 10.4, 0.0)),
        (40000.0, far_side, Vec3::new(29.6, 0.0, 0.0)),
    ] {
        let mut dom = Dom::new();
        let start = Vec3::new(0.0, 1000.0, 0.0);
        let target = part(&mut dom, start + offset, Vec3::ONE, true);
        let p = part(&mut dom, start, Vec3::splat(4.0), false);
        let rocket = child(
            &mut dom,
            "RocketPropulsion",
            p,
            &[
                ("Target", Value::Ref(Some(target.to_ref()))),
                ("MaxThrust", Value::Float32(thrust)),
            ],
        );
        let mut physics = Physics::new();
        physics.command(Command::FireRocket(rocket));
        run(&mut physics, &mut dom, 1.0);
        let v = velocity(&dom, p);
        assert!(v.distance(wanted) < 2.0, "{thrust} {offset}: {v}");
    }
}

#[test]
fn rocket_too_light_for_its_thrust_holds_it_for_two_steps() {
    for (thrust, travelled) in [(10000.0, -0.1..0.5), (4000.0, 10.0..12.5)] {
        let mut dom = Dom::new();
        let target = part(&mut dom, Vec3::new(4000.0, 1000.0, 0.0), Vec3::ONE, true);
        let p = part(&mut dom, Vec3::new(0.0, 1000.0, 0.0), Vec3::ONE, false);
        let rocket = child(
            &mut dom,
            "RocketPropulsion",
            p,
            &[
                ("Target", Value::Ref(Some(target.to_ref()))),
                ("MaxThrust", Value::Float32(thrust)),
            ],
        );
        let mut physics = Physics::new();
        physics.command(Command::FireRocket(rocket));
        run(&mut physics, &mut dom, 0.5);
        let x = position(&dom, p).x;
        assert!(travelled.contains(&x), "{thrust}: {x}");
    }
}

#[test]
fn rocket_too_weak_to_hover_backs_away_from_a_target_below_it() {
    let mut dom = Dom::new();
    let target = part(&mut dom, Vec3::new(10.0, 1000.0, 0.0), Vec3::ONE, true);
    let p = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::splat(4.0),
        false,
    );
    let rocket = child(
        &mut dom,
        "RocketPropulsion",
        p,
        &[("Target", Value::Ref(Some(target.to_ref())))],
    );
    let mut physics = Physics::new();
    physics.command(Command::FireRocket(rocket));
    run(&mut physics, &mut dom, 1.0);
    let x = position(&dom, p).x;
    assert!((-2.0..-1.0).contains(&x), "{x}");
}

#[test]
fn rocket_faces_between_target_and_thrust() {
    // Observed: CartoonFactor 0 under gravity points it up (its thrust),
    // 1 points it at the target.
    for (cartoon, up) in [(0.0, true), (1.0, false)] {
        let mut dom = Dom::new();
        let target = part(&mut dom, Vec3::new(100.0, 1000.0, 0.0), Vec3::ONE, true);
        let p = cube(&mut dom, 0.0);
        let rocket = child(
            &mut dom,
            "RocketPropulsion",
            p,
            &[
                ("Target", Value::Ref(Some(target.to_ref()))),
                ("CartoonFactor", Value::Float32(cartoon)),
            ],
        );
        let mut physics = Physics::new();
        physics.command(Command::FireRocket(rocket));
        run(&mut physics, &mut dom, 1.5);
        let look = -dom.cframe_property(p, "CFrame").unwrap().rotation.z_axis;
        if up {
            assert!(look.y > 0.95, "{look}");
        } else {
            assert!(look.x > 0.98, "{look}");
        }
    }
}

#[test]
fn rocket_turns_as_fast_as_studio() {
    for (turn_p, turn_d, seconds, pitch) in [
        (3000.0, 500.0, 0.2625, 36.2),
        (12000.0, 500.0, 0.0625, 32.6),
        (3000.0, 2000.0, 0.5, 22.6),
    ] {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        let target = part(&mut dom, Vec3::new(2000.0, 3000.0, 0.0), Vec3::ONE, true);
        let p = part(
            &mut dom,
            Vec3::new(0.0, 1000.0, 0.0),
            Vec3::splat(4.0),
            false,
        );
        let facing = CFrame::from_position(Vec3::new(0.0, 1000.0, 0.0))
            * CFrame::angles(0.0, -std::f32::consts::FRAC_PI_2, 0.0);
        set(&mut dom, p, "CFrame", Value::CFrame(facing));
        let rocket = child(
            &mut dom,
            "RocketPropulsion",
            p,
            &[
                ("Target", Value::Ref(Some(target.to_ref()))),
                ("CartoonFactor", Value::Float32(1.0)),
                ("TurnP", Value::Float32(turn_p)),
                ("TurnD", Value::Float32(turn_d)),
            ],
        );
        let mut physics = Physics::new();
        physics.command(Command::FireRocket(rocket));
        run(&mut physics, &mut dom, seconds);
        let look = -dom.cframe_property(p, "CFrame").unwrap().rotation.z_axis;
        let got = look.y.asin().to_degrees();
        assert!((got - pitch).abs() < 3.0, "{turn_p} {turn_d}: {got}");
    }
}

#[test]
fn rocket_turn_follows_the_place_stepping_method() {
    for (stepping, turn_p, turn_d, frames, expected) in [
        (None, 3000.0, 500.0, 3, -4.533),
        (Some(0), 3000.0, 500.0, 3, -4.533),
        (Some(2), 3000.0, 500.0, 3, -4.533),
        (Some(1), 3000.0, 500.0, 3, -4.492),
        (Some(1), 12000.0, 500.0, 3, -17.146),
        (Some(1), 3000.0, 2000.0, 3, -1.496),
        (Some(1), 3000.0, 2000.0, 24, -1.279),
        (Some(1), 3000.0, 100.0, 3, -6.975),
    ] {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        if let Some(stepping) = stepping {
            set(&mut dom, ws, "PhysicsSteppingMethod", Value::Enum(stepping));
        }
        let target = part(&mut dom, Vec3::new(0.0, 1000.0, 4000.0), Vec3::ONE, true);
        let p = part(
            &mut dom,
            Vec3::new(0.0, 1000.0, 0.0),
            Vec3::splat(4.0),
            false,
        );
        let facing = CFrame::from_position(Vec3::new(0.0, 1000.0, 0.0))
            * CFrame::angles(0.0, -std::f32::consts::FRAC_PI_2, 0.0);
        set(&mut dom, p, "CFrame", Value::CFrame(facing));
        let rocket = child(
            &mut dom,
            "RocketPropulsion",
            p,
            &[
                ("Target", Value::Ref(Some(target.to_ref()))),
                ("MaxThrust", Value::Float32(0.0)),
                ("TurnP", Value::Float32(turn_p)),
                ("TurnD", Value::Float32(turn_d)),
            ],
        );
        let mut physics = Physics::new();
        physics.command(Command::FireRocket(rocket));
        run(&mut physics, &mut dom, f64::from(frames) / 60.0);
        let w = spin(&dom, p).y;
        assert!(
            (w - expected).abs() < (expected.abs() * 0.007f32).max(0.005),
            "{stepping:?} {turn_p} {turn_d} {frames}: {w}"
        );
    }
    for (turn_p, turn_d) in [(1e9, 500.0), (3000.0, 1e9), (13000.0, 500.0)] {
        let [default, fixed] = [0, 1].map(|stepping| {
            let mut dom = Dom::new();
            let ws = dom.get_service("Workspace").unwrap();
            set(&mut dom, ws, "PhysicsSteppingMethod", Value::Enum(stepping));
            let target = part(&mut dom, Vec3::new(0.0, 1000.0, 4000.0), Vec3::ONE, true);
            let p = cube(&mut dom, 0.0);
            let rocket = child(
                &mut dom,
                "RocketPropulsion",
                p,
                &[
                    ("Target", Value::Ref(Some(target.to_ref()))),
                    ("TurnP", Value::Float32(turn_p)),
                    ("TurnD", Value::Float32(turn_d)),
                ],
            );
            let mut physics = Physics::new();
            physics.command(Command::FireRocket(rocket));
            run(&mut physics, &mut dom, 1.0);
            spin(&dom, p)
        });
        assert!(
            fixed.is_finite() && fixed == default,
            "{turn_p} {turn_d}: {fixed} {default}"
        );
    }
}

#[test]
fn light_rocket_keeps_its_nose_level() {
    let mut dom = Dom::new();
    let target = part(&mut dom, Vec3::new(400.0, 1000.0, 0.0), Vec3::ONE, true);
    let p = part(&mut dom, Vec3::new(0.0, 1000.0, 0.0), Vec3::ONE, false);
    let facing = CFrame::from_position(Vec3::new(0.0, 1000.0, 0.0))
        * CFrame::angles(0.0, -std::f32::consts::FRAC_PI_2, 0.0);
    set(&mut dom, p, "CFrame", Value::CFrame(facing));
    let rocket = child(
        &mut dom,
        "RocketPropulsion",
        p,
        &[("Target", Value::Ref(Some(target.to_ref())))],
    );
    let mut physics = Physics::new();
    physics.command(Command::FireRocket(rocket));
    run(&mut physics, &mut dom, 1.0);
    let look = -dom.cframe_property(p, "CFrame").unwrap().rotation.z_axis;
    assert!(look.y.abs() < 0.06, "{look}");
}

#[test]
fn vector_force_and_torque() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let p = cube(&mut dom, 0.0);
    set(
        &mut dom,
        p,
        "CFrame",
        Value::CFrame(
            CFrame::from_position(Vec3::new(0.0, 1000.0, 0.0))
                * CFrame::angles(0.0, std::f32::consts::FRAC_PI_2, 0.0),
        ),
    );
    let a = child(&mut dom, "Attachment", p, &[]);
    // Relative to Attachment0 (the default) and at the center of mass.
    child(
        &mut dom,
        "VectorForce",
        p,
        &[
            ("Attachment0", Value::Ref(Some(a.to_ref()))),
            ("Force", v3(5.6, 0.0, 0.0)),
            ("ApplyAtCenterOfMass", Value::Bool(true)),
        ],
    );
    // Observed: Torque 10 world Y spins a 2-stud cube at 2.68 rad/s².
    child(
        &mut dom,
        "Torque",
        p,
        &[
            ("Attachment0", Value::Ref(Some(a.to_ref()))),
            ("Torque", v3(0.0, 10.0, 0.0)),
            ("RelativeTo", Value::Enum(2)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.25);
    let v = velocity(&dom, p);
    assert!(v.z < -0.2 && v.x.abs() < 0.05, "{v}");
    let w = spin(&dom, p).y / 0.25;
    assert!((w - 2.68).abs() < 0.05, "{w}");
}

#[test]
fn anchored_parts_with_velocity_are_conveyors() {
    // Observed: a belt with Velocity 10 carries a box on it at 10.
    let mut dom = Dom::new();
    let belt = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::new(20.0, 1.0, 4.0),
        true,
    );
    set(&mut dom, belt, "AssemblyLinearVelocity", v3(10.0, 0.0, 0.0));
    let boxed = block(&mut dom, Vec3::new(-5.0, 1001.5, 0.0), false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let v = velocity(&dom, boxed);
    assert!((v.x - 10.0).abs() < 0.2 && v.z.abs() < 0.1, "{v}");
    assert_eq!(position(&dom, belt), Vec3::new(0.0, 1000.0, 0.0));
}

#[test]
fn velocity_is_the_assembly_velocity_at_the_part() {
    // Observed: a 2-stud cube welded 4 studs from a 4-stud cube's center,
    // the assembly spinning at 2 rad/s about Y, reads (0, 0, -7.11).
    let mut dom = Dom::new();
    let root = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::splat(4.0),
        false,
    );
    let arm = block(&mut dom, Vec3::new(4.0, 1000.0, 0.0), false);
    child(
        &mut dom,
        "WeldConstraint",
        root,
        &[
            ("Part0", Value::Ref(Some(root.to_ref()))),
            ("Part1", Value::Ref(Some(arm.to_ref()))),
        ],
    );
    for p in [root, arm] {
        set(&mut dom, p, "AssemblyAngularVelocity", v3(0.0, 2.0, 0.0));
    }
    let physics = Physics::new();
    let v = crate::assembly::part_velocity(&dom, &physics, arm);
    let center = Vec3::new(4.0 / 9.0, 1000.0, 0.0);
    for p in [arm, root] {
        let at = |point| crate::assembly::velocity_at_position(&dom, &physics, p, point);
        assert!(at(center).length() < 0.001);
        assert!((at(position(&dom, arm)) - v).length() < 0.001);
        assert!((at(center + Vec3::Z) - 2.0 * Vec3::X).length() < 0.001);
    }
    assert!((v - Vec3::new(0.0, 0.0, -7.111)).length() < 0.01, "{v}");
}

/// Analytic momentum checks. The cube is simulated by only one authority.
#[test]
fn impulses_reach_the_simulated_assembly() {
    use crate::assembly::Impulse;
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let p = cube(&mut dom, 0.0);
    let mut physics = Physics::new();
    let mass = physics.part_mass(&dom, p);
    let kick = Impulse::Linear(Vec3::X * mass);
    physics.set_authority(&dom, crate::Authority::Only(vec![]));
    physics.apply_impulse(&mut dom, p, kick);
    assert_eq!(velocity(&dom, p), Vec3::ZERO);
    physics.set_authority(&dom, crate::Authority::Only(vec![p]));
    physics.apply_impulse(&mut dom, p, kick);
    assert_eq!(velocity(&dom, p), Vec3::ZERO);
    run(&mut physics, &mut dom, 1.0 / 60.0);
    assert!((velocity(&dom, p) - Vec3::X).length() < 0.001);
    let at = position(&dom, p) + Vec3::Y;
    physics.apply_impulse(&mut dom, p, Impulse::AtPosition(Vec3::X * mass, at));
    assert_eq!(spin(&dom, p), Vec3::ZERO);
    let decay = 0.95_f32.powf(1.0 / 60.0);
    run(&mut physics, &mut dom, 1.0 / 60.0);
    assert!((spin(&dom, p) + 1.5 * decay * Vec3::Z).length() < 1e-4);
    physics.apply_impulse(&mut dom, p, Impulse::Angular(Vec3::Z * mass));
    run(&mut physics, &mut dom, 1.0 / 60.0);
    let residual = Vec3::Z * 1.5 * (1.0 - decay) * decay;
    assert!((spin(&dom, p) - residual).length() < 1e-4);
    run(&mut physics, &mut dom, 0.1);
    assert!((velocity(&dom, p) - Vec3::X * 2.0).length() < 0.01);
}

#[test]
fn a_falling_part_keeps_gaining_speed_past_400() {
    let mut dom = Dom::new();
    let brick = block(&mut dom, Vec3::new(0.0, 2000.0, 0.0), false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 3.05);
    let v = dom
        .vector3_property(brick, "AssemblyLinearVelocity")
        .unwrap();
    assert!((v.y + 598.0).abs() < 4.0, "{v}");
}

#[test]
fn a_thrown_part_keeps_its_speed_past_400() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let p = cube(&mut dom, 0.0);
    set(&mut dom, p, "AssemblyLinearVelocity", v3(1000.0, 0.0, 0.0));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    assert!((velocity(&dom, p).x - 1000.0).abs() < 0.1);
    assert!((position(&dom, p).x - 1000.0).abs() < 1.0);
}

#[test]
fn a_part_past_400_stops_at_a_thin_wall() {
    for speed in [600.0, 1000.0, 3000.0] {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        part(
            &mut dom,
            Vec3::new(0.0, 1000.0, 0.0),
            Vec3::new(0.2, 40.0, 40.0),
            true,
        );
        let p = cube(&mut dom, -20.0);
        set(&mut dom, p, "AssemblyLinearVelocity", v3(speed, 0.0, 0.0));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.5);
        let x = position(&dom, p).x;
        assert!(x < 0.0, "{speed} {x}");
    }
}

#[test]
fn a_bad_force_point_or_goal_removes_the_part_as_in_studio() {
    let push = Vec3::Y * 10.0;
    for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let mut dom = Dom::new();
        let forced = cube(&mut dom, 0.0);
        let a = child(&mut dom, "Attachment", forced, &[]);
        child(
            &mut dom,
            "VectorForce",
            forced,
            &[
                ("Attachment0", Value::Ref(Some(a.to_ref()))),
                ("Force", v3(0.0, bad, 0.0)),
            ],
        );
        let poked = cube(&mut dom, 20.0);
        let struck = cube(&mut dom, 40.0);
        let aligned = cube(&mut dom, 60.0);
        let a = child(&mut dom, "Attachment", aligned, &[]);
        let goal = CFrame::angles(bad, 0.0, 0.0);
        child(
            &mut dom,
            "AlignOrientation",
            aligned,
            &[
                ("Attachment0", Value::Ref(Some(a.to_ref()))),
                ("Mode", Value::Enum(0)),
                ("CFrame", Value::CFrame(goal)),
            ],
        );
        let mut physics = Physics::new();
        physics.sync(&mut dom);
        let at = Vec3::new(bad, 0.0, 0.0);
        physics.apply_impulse(&mut dom, poked, Impulse::AtPosition(push, at));
        physics.apply_impulse(&mut dom, struck, Impulse::Linear(Vec3::Y * bad));
        physics.apply_impulse(&mut dom, struck, Impulse::Angular(Vec3::Y * bad));
        let lost = run(&mut physics, &mut dom, 0.1);
        assert!(lost.contains(&forced) && lost.contains(&poked), "{bad}");
        assert!(lost.contains(&aligned), "{bad}");
        assert!(!lost.contains(&struck), "{bad}");
    }
}
