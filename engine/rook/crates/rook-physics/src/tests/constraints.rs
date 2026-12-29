//! Attachment constraints and driven hinges (HingeConstraint actuators,
//! RotateV, RotateP). Expected values were observed in Studio 0.742.

use glam::{Quat, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, CustomPhysicalProperties, PhysicalProperties, Value};

use super::{block, child, make_joints, part, position, run, set, v3};
use crate::{Authority, Physics};

/// A wheel's turn about world Y relative to the base.
fn yaw(dom: &Dom, base: InstanceId, wheel: InstanceId) -> f32 {
    let rel = dom.cframe_property(base, "CFrame").unwrap().inverse()
        * dom.cframe_property(wheel, "CFrame").unwrap();
    let (_, y, _) = rel.to_orientation();
    y
}

fn smooth(dom: &mut Dom, p: InstanceId) {
    for face in ["Top", "Bottom", "Left", "Right", "Front", "Back"] {
        set(dom, p, &format!("{face}Surface"), Value::Enum(0));
    }
}

/// An anchored base with a 2-stud cube resting on it, joined by
/// MakeJoints through the base's top surface of type `surface`.
fn surface_hinge(
    dom: &mut Dom,
    surface: u32,
    input: u32,
    a: f32,
    b: f32,
) -> (InstanceId, InstanceId) {
    let base = part(
        dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::new(4.0, 1.0, 4.0),
        true,
    );
    let wheel = block(dom, Vec3::new(0.0, 1001.5, 0.0), false);
    smooth(dom, base);
    smooth(dom, wheel);
    set(dom, base, "TopSurface", Value::Enum(surface));
    set(dom, base, "TopSurfaceInput", Value::Enum(input));
    set(dom, base, "TopParamA", Value::Float32(a));
    set(dom, base, "TopParamB", Value::Float32(b));
    make_joints(dom, &[wheel]).unwrap();
    (base, wheel)
}

const MOTOR: u32 = 7;
const STEPPING_MOTOR: u32 = 8;
const NO_INPUT: u32 = 0;
const CONSTANT: u32 = 12;
const SIN: u32 = 13;

#[test]
fn rotate_v_turns_at_31_per_unit_of_param_b() {
    for b in [0.1, 1.0] {
        let mut dom = Dom::new();
        let (_, wheel) = surface_hinge(&mut dom, MOTOR, CONSTANT, 0.0, b);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.25);
        let w = dom
            .vector3_property(wheel, "AssemblyAngularVelocity")
            .unwrap();
        assert!((w.y - 31.0 * b).abs() < 0.05 * 31.0 * b, "B {b}: {w}");
    }
}

/// A 40 × 1 × 4 bar (inertia 15,083) on an anchored cube of side `motor`
/// whose top is a Motor surface at ParamB `b`.
fn rotor_on_motor(dom: &mut Dom, motor: f32, b: f32) -> InstanceId {
    let base = part(dom, Vec3::new(0.0, 1000.0, 0.0), Vec3::splat(motor), true);
    let bar = part(
        dom,
        Vec3::new(0.0, 1000.5 + motor / 2.0, 0.0),
        Vec3::new(40.0, 1.0, 4.0),
        false,
    );
    smooth(dom, base);
    smooth(dom, bar);
    set(dom, base, "TopSurface", Value::Enum(MOTOR));
    set(dom, base, "TopSurfaceInput", Value::Enum(CONSTANT));
    set(dom, base, "TopParamB", Value::Float32(b));
    make_joints(dom, &[bar]).unwrap();
    bar
}

#[test]
fn rotate_v_torque_is_limited_by_the_smaller_part() {
    // Observed: on a 2-stud cube at ParamB 10 the bar gains 1,880 rad/s²
    // until it reaches 310; on a 1-stud cube, 32 times less.
    let spin = |motor, seconds| {
        let mut dom = Dom::new();
        let bar = rotor_on_motor(&mut dom, motor, 10.0);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, seconds);
        dom.vector3_property(bar, "AssemblyAngularVelocity")
            .unwrap()
            .y
    };
    let w = spin(2.0, 0.1);
    assert!((w - 178.0).abs() < 25.0, "{w}");
    let w = spin(2.0, 0.5);
    assert!((w - 310.0).abs() < 1.0, "{w}");
    let w = spin(1.0, 1.0);
    assert!((w - 55.0).abs() < 8.0, "{w}");
}

#[test]
fn rotate_v_spins_faster_than_a_quarter_turn_per_step() {
    // Observed: ParamB 50 turns a small part at 1,550 rad/s.
    let mut dom = Dom::new();
    let (_, wheel) = surface_hinge(&mut dom, MOTOR, CONSTANT, 0.0, 50.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.25);
    let w = dom
        .vector3_property(wheel, "AssemblyAngularVelocity")
        .unwrap()
        .y;
    assert!((w - 1550.0).abs() < 10.0, "{w}");
}

#[test]
fn rotate_v_sin_input() {
    // ω = 31 · A · sin(B · t): A 2, B 3 peaks at 62 near 0.52 s.
    let mut dom = Dom::new();
    let (_, wheel) = surface_hinge(&mut dom, MOTOR, SIN, 2.0, 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let w = dom
        .vector3_property(wheel, "AssemblyAngularVelocity")
        .unwrap()
        .y;
    assert!((w - 62.0 * (3.0f32 * 0.5).sin()).abs() < 3.0, "{w}");
}

#[test]
fn rotate_p_steps_to_its_angle() {
    let mut dom = Dom::new();
    let (base, wheel) = surface_hinge(&mut dom, STEPPING_MOTOR, CONSTANT, 0.0, 1.0);
    let mut physics = Physics::new();
    // Observed: 0.01 rad per 240 Hz step, 0.2 rad after 5 frames.
    run(&mut physics, &mut dom, 5.0 / 60.0);
    let a = yaw(&dom, base, wheel);
    assert!((a - 0.2).abs() < 0.03, "{a}");
    run(&mut physics, &mut dom, 1.0);
    let a = yaw(&dom, base, wheel);
    assert!((a - 1.0).abs() < 0.01, "{a}");

    // Live changes apply.
    set(&mut dom, base, "TopParamB", Value::Float32(-0.5));
    run(&mut physics, &mut dom, 1.0);
    let a = yaw(&dom, base, wheel);
    assert!((a + 0.5).abs() < 0.01, "{a}");
}

#[test]
fn motors_without_input_hold_still() {
    for surface in [MOTOR, STEPPING_MOTOR] {
        let mut dom = Dom::new();
        let (base, wheel) = surface_hinge(&mut dom, surface, NO_INPUT, 3.0, 2.0);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        set(
            &mut dom,
            wheel,
            "AssemblyAngularVelocity",
            v3(0.0, 1.0, 0.0),
        );
        run(&mut physics, &mut dom, 0.1);
        let a = yaw(&dom, base, wheel);
        assert!(a.abs() < 0.02, "surface {surface}: {a}");
    }
}

/// A HingeConstraint between an anchored base and a cube above it, turning
/// about world Y (the attachments' X axes point up).
fn hinge(dom: &mut Dom) -> (InstanceId, InstanceId, InstanceId) {
    let base = part(
        dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::new(4.0, 1.0, 4.0),
        true,
    );
    let wheel = block(dom, Vec3::new(0.0, 1003.0, 0.0), false);
    let up = CFrame::angles(0.0, 0.0, std::f32::consts::FRAC_PI_2);
    let a0 = child(
        dom,
        "Attachment",
        base,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 1.5, 0.0)) * up),
        )],
    );
    let a1 = child(
        dom,
        "Attachment",
        wheel,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, -1.5, 0.0)) * up),
        )],
    );
    let h = child(
        dom,
        "HingeConstraint",
        base,
        &[
            ("Attachment0", Value::Ref(Some(a0.to_ref()))),
            ("Attachment1", Value::Ref(Some(a1.to_ref()))),
        ],
    );
    (base, wheel, h)
}

#[test]
fn hinge_constraint_holds_its_attachments_together() {
    let mut dom = Dom::new();
    let (_, wheel, h) = hinge(&mut dom);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    assert!((position(&dom, wheel) - Vec3::new(0.0, 1003.0, 0.0)).length() < 0.02);
    assert!(dom.float_property(h, "CurrentAngle").unwrap().abs() < 0.5);
}

/// A client following another machine's hinged parts makes no joints for
/// them (they only slowed every step), and makes them once it simulates
/// the parts, which then turn as before.
#[test]
fn joints_are_made_only_where_a_side_is_simulated() {
    // A HingeConstraint motor, then a RotateV surface.
    let setups: [fn(&mut Dom) -> InstanceId; 2] = [
        |dom| {
            let (_, wheel, h) = hinge(dom);
            set(dom, h, "ActuatorType", Value::Enum(1));
            set(dom, h, "AngularVelocity", Value::Float32(2.0));
            set(dom, h, "MotorMaxTorque", Value::Float32(1e6));
            wheel
        },
        |dom| surface_hinge(dom, MOTOR, CONSTANT, 0.0, 1.0).1,
    ];
    for setup in setups {
        let mut dom = Dom::new();
        let wheel = setup(&mut dom);
        let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
        run(&mut physics, &mut dom, 0.1);
        assert_eq!(physics.world.impulse_joints.len(), 0);

        physics.set_authority(&dom, Authority::Except(Vec::new()));
        run(&mut physics, &mut dom, 0.25);
        assert_eq!(physics.world.impulse_joints.len(), 1);
        let w = dom
            .vector3_property(wheel, "AssemblyAngularVelocity")
            .unwrap();
        assert!(w.y.abs() > 1.0, "{w}");
    }
}

#[test]
fn hinge_constraint_motor() {
    let mut dom = Dom::new();
    let (base, wheel, h) = hinge(&mut dom);
    set(&mut dom, h, "ActuatorType", Value::Enum(1));
    set(&mut dom, h, "AngularVelocity", Value::Float32(5.0));
    set(&mut dom, h, "MotorMaxTorque", Value::Float32(1e9));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    // Observed: 0.999 rad and 57.2° after 0.2 s.
    let a = yaw(&dom, base, wheel);
    assert!((a - 1.0).abs() < 0.03, "{a}");
    assert!((dom.float_property(h, "CurrentAngle").unwrap() - 57.2).abs() < 2.0);

    // A weak motor speeds up by MotorMaxTorque / inertia (3.73).
    set(&mut dom, h, "MotorMaxTorque", Value::Float32(3.7333));
    set(&mut dom, h, "AngularVelocity", Value::Float32(100.0));
    let before = dom
        .vector3_property(wheel, "AssemblyAngularVelocity")
        .unwrap()
        .y;
    run(&mut physics, &mut dom, 0.5);
    let after = dom
        .vector3_property(wheel, "AssemblyAngularVelocity")
        .unwrap()
        .y;
    let decay = 0.95_f32.powf(0.5);
    let damping = -0.95_f32.ln();
    let expected = before * decay + (1.0 - decay) / damping;
    assert!(
        (after - expected).abs() < 0.02,
        "{before} {after} {expected}"
    );
}

#[test]
fn hinge_constraint_servo_and_limits() {
    let mut dom = Dom::new();
    let (base, wheel, h) = hinge(&mut dom);
    set(&mut dom, h, "ActuatorType", Value::Enum(2));
    set(&mut dom, h, "TargetAngle", Value::Float32(90.0));
    set(&mut dom, h, "AngularSpeed", Value::Float32(2.0));
    set(&mut dom, h, "ServoMaxTorque", Value::Float32(1e9));
    let mut physics = Physics::new();
    // Observed: 2 rad/s, 0.416 rad after 0.2 s, at 90° within 1 s.
    run(&mut physics, &mut dom, 0.2);
    let a = yaw(&dom, base, wheel);
    assert!((a - 0.4).abs() < 0.03, "{a}");
    run(&mut physics, &mut dom, 0.8);
    assert!((dom.float_property(h, "CurrentAngle").unwrap() - 90.0).abs() < 1.0);

    set(&mut dom, h, "LimitsEnabled", Value::Bool(true));
    set(&mut dom, h, "UpperAngle", Value::Float32(30.0));
    set(&mut dom, h, "LowerAngle", Value::Float32(-30.0));
    run(&mut physics, &mut dom, 0.5);
    let a = dom.float_property(h, "CurrentAngle").unwrap();
    assert!((a - 30.0).abs() < 2.0, "{a}");
}

/// A 2-stud cube hanging from an anchored base by `class`.
fn hanging(dom: &mut Dom, class: &str, props: &[(&str, Value)]) -> InstanceId {
    let base = part(
        dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::new(4.0, 1.0, 4.0),
        true,
    );
    let w = block(dom, Vec3::new(0.0, 995.0, 0.0), false);
    let a0 = child(
        dom,
        "Attachment",
        base,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, -0.5, 0.0))),
        )],
    );
    let a1 = child(
        dom,
        "Attachment",
        w,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 1.0, 0.0))),
        )],
    );
    let mut all = vec![
        ("Attachment0", Value::Ref(Some(a0.to_ref()))),
        ("Attachment1", Value::Ref(Some(a1.to_ref()))),
    ];
    all.extend(props.iter().cloned());
    child(dom, class, base, &all);
    w
}

/// A constraint class, its properties, and where the cube rests.
type Case = (&'static str, Vec<(&'static str, Value)>, f32);

#[test]
fn ropes_rods_and_springs_settle_where_studio_does() {
    // Observed resting heights below the base's center: a spring holding
    // its weight (5.6 × 196.2) with Stiffness 1098.72 stretches by 1.
    let cases: [Case; 4] = [
        (
            "SpringConstraint",
            vec![
                ("Stiffness", Value::Float32(1098.72)),
                ("Damping", Value::Float32(50.0)),
                ("FreeLength", Value::Float32(2.0)),
            ],
            -4.5,
        ),
        (
            "RopeConstraint",
            vec![("Length", Value::Float32(6.0))],
            -7.5,
        ),
        ("RodConstraint", vec![("Length", Value::Float32(2.0))], -3.5),
        ("BallSocketConstraint", vec![], -1.5),
    ];
    for (class, props, y) in cases {
        let mut dom = Dom::new();
        let w = hanging(&mut dom, class, &props);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 4.0);
        let at = position(&dom, w).y - 1000.0;
        assert!((at - y).abs() < 0.1, "{class}: {at}");
    }
}

#[test]
fn disabling_a_constraint_frees_its_parts() {
    let mut dom = Dom::new();
    let w = hanging(
        &mut dom,
        "RopeConstraint",
        &[("Length", Value::Float32(6.0))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let rope = dom
        .descendants(dom.find_service("Workspace").unwrap())
        .into_iter()
        .find(|i| dom.class_name(*i) == "RopeConstraint")
        .unwrap();
    set(&mut dom, rope, "Enabled", Value::Bool(false));
    run(&mut physics, &mut dom, 0.5);
    assert!(position(&dom, w).y < 980.0);
}

/// Observed: a 4 × 10 × 4 block hung by a HingeConstraint motor from an
/// anchored part, saved overlapping an anchored floor by 1 stud, is pushed
/// up 0.05 studs and then rests still. A rigid joint fought the contact
/// and buzzed 0.04 studs a frame; with dozens of such contacts (a laser
/// spinner on its beam) the solver diverged and threw the parts about.
#[test]
fn hinge_held_part_overlapping_an_anchored_one_rests() {
    let mut dom = Dom::new();
    let top = block(&mut dom, Vec3::new(0.0, 30.0, 0.0), true);
    let block = part(
        &mut dom,
        Vec3::new(0.0, 24.0, 0.0),
        Vec3::new(4.0, 10.0, 4.0),
        false,
    );
    part(
        &mut dom,
        Vec3::new(0.0, 19.0, 0.0),
        Vec3::new(8.0, 2.0, 8.0),
        true,
    );
    let up = CFrame::angles(0.0, 0.0, std::f32::consts::FRAC_PI_2);
    let at = |y| Value::CFrame(CFrame::from_position(Vec3::new(0.0, y, 0.0)) * up);
    let a0 = child(&mut dom, "Attachment", top, &[("CFrame", at(-1.0))]);
    let a1 = child(&mut dom, "Attachment", block, &[("CFrame", at(5.0))]);
    child(
        &mut dom,
        "HingeConstraint",
        block,
        &[
            ("Attachment0", Value::Ref(Some(a0.to_ref()))),
            ("Attachment1", Value::Ref(Some(a1.to_ref()))),
            ("ActuatorType", Value::Enum(1)),
            ("MotorMaxTorque", Value::Float32(1.5e9)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 2.0);
    let rest = position(&dom, block);
    assert!((rest - Vec3::new(0.0, 24.0, 0.0)).length() < 0.1, "{rest}");
    let mut most: f32 = 0.0;
    for _ in 0..30 {
        let before = position(&dom, block);
        run(&mut physics, &mut dom, 1.0 / 60.0);
        most = most.max((position(&dom, block) - before).length());
    }
    assert!(most < 0.005, "moves {most} a frame");
}

/// Moving an anchored part reads no constraint again and makes no joint
/// again: the joint holding it takes its new place, and what hangs from it
/// follows.
#[test]
fn moving_a_part_moves_its_joints_in_place() {
    let mut dom = Dom::new();
    let rope = [("Length", Value::Float32(6.0))];
    hanging(&mut dom, "RopeConstraint", &rope);
    let moved = hanging(&mut dom, "RopeConstraint", &rope);
    let ropes: Vec<InstanceId> = dom
        .descendants(dom.find_service("Workspace").unwrap())
        .into_iter()
        .filter(|&i| dom.class_name(i) == "RopeConstraint")
        .collect();
    let base = dom.parent(ropes[1]).unwrap();
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let at = CFrame::from_position(Vec3::new(4.0, 1000.0, 0.0));
    set(&mut dom, base, "CFrame", Value::CFrame(at));
    physics.reread.clear();
    let joint = physics.constraints[&ropes[1]].joints.clone();
    run(&mut physics, &mut dom, 1.0 / 60.0);
    assert_eq!(physics.reread, []);
    assert_eq!(physics.constraints[&ropes[1]].joints, joint);
    run(&mut physics, &mut dom, 3.0);
    // Pulled along, it hangs within the rope (6) and its attachment (1)
    // of the base.
    let rope_end = position(&dom, moved) - Vec3::new(4.0, 999.5, 0.0);
    assert!(rope_end.length() < 7.05, "{rope_end}");
}

/// A rope between two anchored parts moves nothing, so no joint is made
/// for it, and moving either part reads nothing again; once an end can
/// move, the rope is read and holds it.
#[test]
fn a_constraint_that_holds_nothing_is_not_reread() {
    let mut dom = Dom::new();
    let weight = hanging(
        &mut dom,
        "RopeConstraint",
        &[("Length", Value::Float32(6.0))],
    );
    set(&mut dom, weight, "Anchored", Value::Bool(true));
    let ws = dom.find_service("Workspace").unwrap();
    let mut ropes = dom.descendants(ws).into_iter();
    let rope = ropes.find(|&i| dom.class_name(i) == "RopeConstraint");
    let base = dom.parent(rope.unwrap()).unwrap();
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    let to = |dom: &mut Dom, x: f32| {
        let at = CFrame::from_position(Vec3::new(x, 1000.0, 0.0));
        set(dom, base, "CFrame", Value::CFrame(at));
    };
    physics.reread.clear();
    for x in 1..4 {
        to(&mut dom, x as f32);
        run(&mut physics, &mut dom, 1.0 / 60.0);
    }
    assert_eq!(physics.reread, []);

    set(&mut dom, weight, "Anchored", Value::Bool(false));
    to(&mut dom, 4.0);
    run(&mut physics, &mut dom, 3.0);
    assert!(physics.reread.contains(&rope.unwrap()));
    let rope_end = position(&dom, weight) - Vec3::new(4.0, 999.5, 0.0);
    assert!(rope_end.length() < 7.05, "{rope_end}");
}

/// Constraint:GetDebugAppliedForce/GetDebugAppliedTorque report the last
/// step's supporting impulse in world coordinates: the part on the other
/// side of the attachment carries its weight, and a bar held by two ball
/// sockets has opposite torques at its two ends.
#[test]
fn debug_applied_force_and_torque_follow_the_supporting_impulses() {
    let mut dom = Dom::new();
    let base = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::splat(2.0),
        true,
    );
    set(&mut dom, base, "CanCollide", Value::Bool(false));
    let free = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
    set(&mut dom, free, "CanCollide", Value::Bool(false));
    let a0 = child(&mut dom, "Attachment", base, &[]);
    let a1 = child(&mut dom, "Attachment", free, &[]);
    let hinge = child(
        &mut dom,
        "HingeConstraint",
        base,
        &[
            ("Attachment0", Value::Ref(Some(a0.to_ref()))),
            ("Attachment1", Value::Ref(Some(a1.to_ref()))),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    let weight = 5.6 * 196.2;
    let (f0, t0) = physics.constraint_debug(hinge, 0);
    let (f1, t1) = physics.constraint_debug(hinge, 1);
    assert!(
        (f1 - Vec3::new(0.0, weight, 0.0)).length() < weight * 0.08,
        "free side force {f1:?}"
    );
    assert!(
        (f0 + Vec3::new(0.0, weight, 0.0)).length() < weight * 0.08,
        "anchor side force {f0:?}"
    );
    assert!(t0.length() < weight * 0.1, "anchor torque {t0:?}");
    assert!(t1.length() < weight * 0.1, "free torque {t1:?}");
    assert_eq!(physics.constraint_debug(hinge, 2), (Vec3::ZERO, Vec3::ZERO));

    // A 4x1x1 plastic bar (mass 2.8) held horizontally at x = 2 by two
    // ball sockets at its ends: each end carries half the weight at a
    // lever arm of 2 studs, so each torque is 2 * (weight / 2) = weight,
    // with opposite signs about Z.
    let mut dom = Dom::new();
    let base = part(
        &mut dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::splat(2.0),
        true,
    );
    set(&mut dom, base, "CanCollide", Value::Bool(false));
    let bar = part(
        &mut dom,
        Vec3::new(2.0, 1000.0, 0.0),
        Vec3::new(4.0, 1.0, 1.0),
        false,
    );
    set(&mut dom, bar, "CanCollide", Value::Bool(false));
    let left0 = child(
        &mut dom,
        "Attachment",
        base,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 0.0, 0.0))),
        )],
    );
    let left1 = child(
        &mut dom,
        "Attachment",
        bar,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(-2.0, 0.0, 0.0))),
        )],
    );
    let right0 = child(
        &mut dom,
        "Attachment",
        base,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(4.0, 0.0, 0.0))),
        )],
    );
    let right1 = child(
        &mut dom,
        "Attachment",
        bar,
        &[(
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(2.0, 0.0, 0.0))),
        )],
    );
    let mk = |dom: &mut Dom, a0: InstanceId, a1: InstanceId| {
        child(
            dom,
            "BallSocketConstraint",
            base,
            &[
                ("Attachment0", Value::Ref(Some(a0.to_ref()))),
                ("Attachment1", Value::Ref(Some(a1.to_ref()))),
            ],
        )
    };
    let left = mk(&mut dom, left0, left1);
    let right = mk(&mut dom, right0, right1);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    let (_, tl) = physics.constraint_debug(left, 1);
    let (_, tr) = physics.constraint_debug(right, 1);
    let expected = 2.8 * 196.2;
    assert!(
        (tl.z + expected).abs() < expected * 0.15,
        "left torque {tl:?}"
    );
    assert!(
        (tr.z - expected).abs() < expected * 0.15,
        "right torque {tr:?}"
    );
}

#[test]
fn free_parts_sunk_along_a_held_axis_part_within_the_plane() {
    let mut dom = Dom::new();
    let at = Vec3::new(28360.0, 500.0, 28000.0);
    let parts = [at, at + Vec3::X].map(|p| block(&mut dom, p, true));
    let properties = CustomPhysicalProperties::new(1.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    let ends = [(parts[0], 0.5), (parts[1], -0.5)].map(|(part, x)| {
        let solid = PhysicalProperties::Custom(properties);
        let solid = Value::PhysicalProperties(solid);
        set(&mut dom, part, "CustomPhysicalProperties", solid);
        let push = child(&mut dom, "Attachment", part, &[]);
        child(
            &mut dom,
            "VectorForce",
            part,
            &[
                ("Attachment0", Value::Ref(Some(push.to_ref()))),
                ("RelativeTo", Value::Enum(2)),
                ("ApplyAtCenterOfMass", Value::Bool(true)),
                ("Force", v3(0.0, 8.0 * 196.2, 0.0)),
            ],
        );
        let frame = CFrame::from_position(Vec3::X * x);
        child(
            &mut dom,
            "Attachment",
            part,
            &[("CFrame", Value::CFrame(frame))],
        )
    });
    child(
        &mut dom,
        "PlaneConstraint",
        parts[0],
        &[
            ("Attachment0", Value::Ref(Some(ends[0].to_ref()))),
            ("Attachment1", Value::Ref(Some(ends[1].to_ref()))),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0 / 60.0);
    for part in parts {
        set(&mut dom, part, "Anchored", Value::Bool(false));
    }
    run(&mut physics, &mut dom, 1.5);
    let off = position(&dom, parts[1]) - position(&dom, parts[0]);
    assert!((off.y - 1.93).abs() < 0.05, "{off}");
    for part in parts {
        let v = dom.vector3_property(part, "AssemblyLinearVelocity");
        assert!(v.unwrap().length() < 0.05, "{off}");
    }
}

#[test]
fn a_rod_limit_at_the_antipode_turns_nothing() {
    let mut dom = Dom::new();
    let at = Vec3::new(24000.0, 500.0, 24000.0);
    let base = block(&mut dom, at, true);
    let load = block(&mut dom, at - Vec3::Y * 6.0, false);
    let down = CFrame::angles(0.0, 0.0, -std::f32::consts::FRAC_PI_2);
    let ends = [load, base].map(|p| {
        child(
            &mut dom,
            "Attachment",
            p,
            &[("CFrame", Value::CFrame(down))],
        )
    });
    child(
        &mut dom,
        "RodConstraint",
        base,
        &[
            ("Attachment0", Value::Ref(Some(ends[0].to_ref()))),
            ("Attachment1", Value::Ref(Some(ends[1].to_ref()))),
            ("Length", Value::Float32(6.0)),
            ("LimitsEnabled", Value::Bool(true)),
            ("LimitAngle0", Value::Float32(20.0)),
            ("LimitAngle1", Value::Float32(180.0)),
        ],
    );
    let held = child(&mut dom, "Attachment", load, &[]);
    child(
        &mut dom,
        "AngularVelocity",
        load,
        &[
            ("Attachment0", Value::Ref(Some(held.to_ref()))),
            ("MaxTorque", Value::Float32(1e6)),
            ("RelativeTo", Value::Enum(2)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 4.0);
    let up = dom.cframe_property(load, "CFrame").unwrap().rotation * Vec3::Y;
    assert!(up.angle_between(Vec3::Y) < 0.02, "{up}");
    let away = position(&dom, load) - at;
    assert!((away - Vec3::Y * -6.0).length() < 0.1, "{away}");
}

const SHOULDER: [[f32; 12]; 2] = [
    [
        -1.125, 0.5, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0,
    ],
    [
        1.5, 0.375, 0.0, 0.0, -1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0,
    ],
];

struct Hung {
    anchor: InstanceId,
    arm: InstanceId,
    outer: [InstanceId; 2],
    ends: [InstanceId; 2],
    joint: InstanceId,
}

fn attach(dom: &mut Dom, parent: InstanceId, frame: CFrame) -> InstanceId {
    child(
        dom,
        "Attachment",
        parent,
        &[("CFrame", Value::CFrame(frame))],
    )
}

/// An arm hung beside a support by a constraint whose ends are on
/// attachments turned as a shoulder's are, `nested` under the two plain
/// ones or directly on the parts.
fn hung(dom: &mut Dom, class: &str, nested: [bool; 2], anchored: bool) -> Hung {
    let ws = dom.get_service("Workspace").unwrap();
    let [outer0, outer1] = SHOULDER.map(|c| CFrame::from_position(Vec3::new(c[0], c[1], c[2])));
    let turns = SHOULDER.map(|mut c| {
        c[..3].fill(0.0);
        CFrame::from_components(c)
    });
    let top = Vec3::new(0.0, 100.0, 0.0);
    let anchor = part(dom, top, Vec3::new(2.0, 1.5, 1.0), anchored);
    let at = top + outer0.position - outer1.position;
    let arm = part(dom, at, Vec3::new(1.0, 1.25, 1.0), false);
    let outer = [attach(dom, anchor, outer0), attach(dom, arm, outer1)];
    let ends = [0, 1].map(|i| {
        if nested[i] {
            attach(dom, outer[i], turns[i])
        } else {
            let part = [anchor, arm][i];
            attach(dom, part, [outer0, outer1][i] * turns[i])
        }
    });
    let joint = child(
        dom,
        class,
        ws,
        &[
            ("Attachment0", Value::Ref(Some(ends[0].to_ref()))),
            ("Attachment1", Value::Ref(Some(ends[1].to_ref()))),
        ],
    );
    Hung {
        anchor,
        arm,
        outer,
        ends,
        joint,
    }
}

/// How far the arm's pivot is from the support's.
fn gap(dom: &Dom, hung: &Hung, support: InstanceId) -> f32 {
    let pivot = |part: InstanceId, side: usize| {
        let frame = SHOULDER[side];
        let own = dom.cframe_property(hung.outer[side], "CFrame").unwrap();
        let at = if side == 1 {
            Vec3::new(frame[0], frame[1], frame[2])
        } else {
            own.position
        };
        let cf = dom.cframe_property(part, "CFrame").unwrap();
        cf.position + cf.rotation * at
    };
    (pivot(hung.arm, 1) - pivot(support, 0)).length()
}

#[test]
fn a_ball_socket_holds_through_one_nested_attachment_and_follows_its_parent() {
    let socket = "BallSocketConstraint";
    for (class, nested, holds) in [
        (socket, [false, false], true),
        (socket, [true, true], true),
        (socket, [true, false], true),
        (socket, [false, true], true),
        ("HingeConstraint", [true, true], false),
    ] {
        let case = format!("{class} {nested:?}");
        let mut dom = Dom::new();
        let mut hung = hung(&mut dom, class, nested, true);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.5);
        assert_eq!(gap(&dom, &hung, hung.anchor) < 0.1, holds, "{case}");
        if !holds {
            continue;
        }

        let moved = CFrame::from_position(Vec3::new(-3.125, 1.5, 0.0));
        set(&mut dom, hung.outer[0], "CFrame", Value::CFrame(moved));
        if !nested[0] {
            let turned = dom.cframe_property(hung.ends[0], "CFrame").unwrap();
            let turned = CFrame {
                position: moved.position,
                ..turned
            };
            set(&mut dom, hung.ends[0], "CFrame", Value::CFrame(turned));
        }
        run(&mut physics, &mut dom, 0.5);
        assert!(gap(&dom, &hung, hung.anchor) < 0.15, "moved {case}");

        let other = part(&mut dom, Vec3::new(2.0, 101.0, 3.0), Vec3::ONE, true);
        let support_side = if nested[0] {
            hung.outer[0]
        } else {
            hung.ends[0]
        };
        if !nested[0] {
            hung.outer[0] = hung.ends[0];
        }
        dom.set_parent(support_side, Some(other)).unwrap();
        run(&mut physics, &mut dom, 0.5);
        assert!(gap(&dom, &hung, other) < 0.15, "reparented {case}");

        dom.destroy(support_side).unwrap();
        let held = position(&dom, hung.arm).y;
        run(&mut physics, &mut dom, 0.5);
        assert!(position(&dom, hung.arm).y < held - 10.0, "released {case}");
    }
}

#[test]
fn parts_joined_by_a_nested_ball_socket_pass_each_other_and_stay_tied() {
    for (class, nested, joined) in [
        ("BallSocketConstraint", [false, false], true),
        ("BallSocketConstraint", [true, true], true),
        ("HingeConstraint", [true, true], false),
    ] {
        let case = format!("{class} {nested:?}");
        let mut dom = Dom::new();
        let hung = hung(&mut dom, class, nested, false);
        let ws = dom.find_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        let inside = Vec3::new(-2.625, 100.125, 0.0) + Vec3::new(0.4, 0.0, 0.0);
        set(
            &mut dom,
            hung.anchor,
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 100.0, 0.0))),
        );
        set(&mut dom, hung.anchor, "Size", v3(6.0, 1.5, 1.0));
        set(
            &mut dom,
            hung.arm,
            "CFrame",
            Value::CFrame(CFrame::from_position(inside - Vec3::new(0.4, 0.0, 0.0))),
        );
        let apart = |dom: &Dom| (position(dom, hung.arm) - position(dom, hung.anchor)).length();
        let before = apart(&dom);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.25);
        assert_eq!((apart(&dom) - before).abs() < 0.05, joined, "apart {case}");
        assert_eq!(
            crate::joined_without_collision(&dom, ws, hung.anchor, hung.arm),
            joined,
            "lookup {case}"
        );
        assert_eq!(
            crate::assembly::mechanism(&dom, hung.arm).contains(&hung.anchor),
            joined,
            "tied {case}"
        );

        dom.destroy(hung.joint).unwrap();
        assert!(
            !crate::joined_without_collision(&dom, ws, hung.anchor, hung.arm),
            "removed {case}"
        );
        for x in [20.0, -2.645] {
            let at = CFrame::from_position(Vec3::new(x, inside.y, 0.0));
            set(&mut dom, hung.arm, "CFrame", Value::CFrame(at));
            run(&mut physics, &mut dom, 0.25);
        }
        assert!((apart(&dom) - before).abs() > 0.05, "collides again {case}");
    }
}

#[test]
fn parts_a_script_pulls_off_their_joint_come_back_without_speed_as_in_studio() {
    let away = |x: f32, y: f32| CFrame::from_position(Vec3::new(x, y, 0.0));
    let turned = CFrame {
        rotation: glam::Mat3::from_rotation_z(20f32.to_radians()),
        ..CFrame::IDENTITY
    };
    let slider = "PrismaticConstraint";
    for (class, moves_holder, by, moved, angle) in [
        (
            "BallSocketConstraint",
            false,
            away(-0.2, 0.0),
            [-0.109, 0.001],
            1.562,
        ),
        (
            "BallSocketConstraint",
            false,
            away(-1.0, 0.0),
            [-0.541, 0.037],
            7.777,
        ),
        (
            "BallSocketConstraint",
            false,
            away(-2.2, 0.0),
            [-1.156, 0.171],
            16.796,
        ),
        (
            "BallSocketConstraint",
            false,
            away(0.0, 2.0),
            [0.0, 0.0],
            0.0,
        ),
        ("BallSocketConstraint", false, turned, [0.637, 0.051], 9.161),
        (
            "BallSocketConstraint",
            true,
            away(1.0, 0.0),
            [0.459, 0.037],
            7.777,
        ),
        ("HingeConstraint", false, away(-2.2, 0.0), [0.0, 0.0], 0.0),
        ("HingeConstraint", false, turned, [0.0, 0.0], 0.0),
        (
            "PlaneConstraint",
            false,
            away(-1.0, 0.0),
            [-0.545, 0.0],
            7.826,
        ),
        ("PlaneConstraint", false, away(0.0, -1.0), [0.0, -1.0], 0.0),
        (slider, false, away(-1.0, 0.0), [-1.0, 0.0], 0.0),
        (slider, false, away(0.0, -1.0), [0.0, 0.0], 0.0),
        (slider, true, away(0.0, 0.2), [0.0, 0.2], 0.0),
    ] {
        let case = format!("{class} {moves_holder} {}", by.position);
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let at = Vec3::Y * 50.0;
        let holder = part(&mut dom, at + Vec3::Y * 12.0, Vec3::ONE, true);
        let free = part(&mut dom, at, Vec3::splat(2.0), false);
        joined(
            &mut dom,
            class,
            [(holder, Vec3::Y * -8.0), (free, Vec3::Y * 4.0)],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        let target = if moves_holder { holder } else { free };
        let was = dom.cframe_property(target, "CFrame").unwrap();
        let goal = CFrame::from_position(was.position) * by;
        set(&mut dom, target, "CFrame", Value::CFrame(goal));
        run(&mut physics, &mut dom, 0.1);
        let end = dom.cframe_property(free, "CFrame").unwrap();
        let off = end.position - at - Vec3::new(moved[0], moved[1], 0.0);
        let turn = Quat::from_mat3(&end.rotation).to_axis_angle().1;
        assert!(off.length() < 0.015, "{case}: {}", end.position - at);
        assert!((turn.to_degrees() - angle).abs() < 0.2, "{case}: {turn}");
        assert!(speed(&dom, free) < 0.01, "{case}: {}", speed(&dom, free));
    }
}

#[test]
fn a_part_pulled_off_loose_ones_shares_the_way_back_with_them_as_in_studio() {
    let cube = Vec3::splat(2.0);
    let wheel = Vec3::new(1.0, 2.0, 2.0);
    let side = |x: f32, z: f32| (wheel, Vec3::new(x, 0.0, z), Vec3::new(x, 0.0, z));
    for (class, body, others, by, ends) in [
        (
            "BallSocketConstraint",
            cube,
            vec![(Vec3::splat(4.0), Vec3::Y * 6.0, Vec3::Y * 3.0)],
            Vec3::NEG_X,
            [-0.544, -0.195],
        ),
        (
            "HingeConstraint",
            Vec3::new(6.0, 1.0, 8.0),
            vec![
                side(-4.0, -3.0),
                side(-4.0, 3.0),
                side(4.0, -3.0),
                side(4.0, 3.0),
            ],
            Vec3::Z * -2.0,
            [-0.639, -0.639],
        ),
    ] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let at = Vec3::Y * 50.0;
        let body = part(&mut dom, at, body, false);
        set(&mut dom, body, "CanCollide", Value::Bool(false));
        let others: Vec<_> = others
            .into_iter()
            .map(|(size, spot, joint)| {
                let other = part(&mut dom, at + spot, size, false);
                set(&mut dom, other, "CanCollide", Value::Bool(false));
                let ends = [(body, joint), (other, joint - spot)];
                joined(&mut dom, class, ends);
                (other, at + spot)
            })
            .collect();
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        set(
            &mut dom,
            body,
            "CFrame",
            Value::CFrame(CFrame::from_position(at + by)),
        );
        run(&mut physics, &mut dom, 0.1);
        let along = by.normalize();
        let moved = |p, from: Vec3| (position(&dom, p) - from).dot(along);
        for (p, from, end) in std::iter::once((body, at, ends[0]))
            .chain(others.iter().map(|&(p, from)| (p, from, ends[1])))
        {
            let off = moved(p, from) + end;
            assert!(off.abs() < 0.06, "{class}: {}", moved(p, from));
            assert!(speed(&dom, p) < 0.01, "{class}: {}", speed(&dom, p));
        }
    }
}

fn joined(dom: &mut Dom, class: &str, ends: [(InstanceId, Vec3); 2]) {
    let [a, b] =
        ends.map(|(part, at)| super::aligners::attachment(dom, part, CFrame::from_position(at)));
    super::aligners::constrain(dom, class, a, Some(b), &[]);
}

fn speed(dom: &Dom, part: InstanceId) -> f32 {
    super::movers::velocity(dom, part).length()
}
