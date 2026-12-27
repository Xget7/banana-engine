//! PrismaticConstraint and CylindricalConstraint, on a 2×2×2 plastic part
//! (mass 5.6) held to an anchored one. Not measured: what Roblox documents
//! of each, and what is Rook's reading of it, is in
//! `docs/behavior/physics/joints.md`.

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::{block, child, part, position, run, set};
use crate::Physics;

const QUARTER: f32 = std::f32::consts::FRAC_PI_2;
/// `Enum.ActuatorType`.
const MOTOR: u32 = 1;
const SERVO: u32 = 2;

/// An anchored base and a cube 3 studs above it, joined by `class` through
/// an attachment at the cube's center turned `a1` and one in the same
/// place on the base turned `a0`. They slide along the first's X axis.
fn slider(dom: &mut Dom, class: &str, a0: CFrame, a1: CFrame) -> (InstanceId, InstanceId) {
    let base = part(
        dom,
        Vec3::new(0.0, 1000.0, 0.0),
        Vec3::new(4.0, 1.0, 4.0),
        true,
    );
    let cube = block(dom, Vec3::new(0.0, 1003.0, 0.0), false);
    let up = CFrame::from_position(Vec3::new(0.0, 3.0, 0.0));
    let a0 = child(
        dom,
        "Attachment",
        base,
        &[("CFrame", Value::CFrame(up * a0))],
    );
    let a1 = child(dom, "Attachment", cube, &[("CFrame", Value::CFrame(a1))]);
    let held = child(
        dom,
        class,
        base,
        &[
            ("Attachment0", Value::Ref(Some(a0.to_ref()))),
            ("Attachment1", Value::Ref(Some(a1.to_ref()))),
        ],
    );
    (cube, held)
}

/// The attachment frame whose X axis points up.
fn upright() -> CFrame {
    CFrame::angles(0.0, 0.0, QUARTER)
}

fn number(dom: &Dom, id: InstanceId, name: &str) -> f32 {
    dom.float_property(id, name).unwrap()
}

/// How far the cube has turned about world Y.
fn yaw(dom: &Dom, cube: InstanceId) -> f32 {
    dom.cframe_property(cube, "CFrame")
        .unwrap()
        .to_orientation()
        .1
}

#[test]
fn a_prismatic_constraint_holds_all_but_its_axis() {
    // Its axis level, the cube neither falls nor turns.
    let mut dom = Dom::new();
    let (cube, held) = slider(
        &mut dom,
        "PrismaticConstraint",
        CFrame::IDENTITY,
        CFrame::IDENTITY,
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let at = position(&dom, cube);
    assert!((at - Vec3::new(0.0, 1003.0, 0.0)).length() < 0.02, "{at}");
    assert!(yaw(&dom, cube).abs() < 0.01);
    assert!(number(&dom, held, "CurrentPosition").abs() < 0.02);
}

#[test]
fn a_prismatic_constraint_slides_to_its_limit() {
    // Its axis upright, the cube falls along it and stops at the lower
    // limit; CurrentPosition counts along Attachment0's X.
    let mut dom = Dom::new();
    let (cube, held) = slider(&mut dom, "PrismaticConstraint", upright(), upright());
    set(&mut dom, held, "LimitsEnabled", Value::Bool(true));
    set(&mut dom, held, "LowerLimit", Value::Float32(-1.0));
    set(&mut dom, held, "UpperLimit", Value::Float32(2.0));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.05);
    // Falling free along it: 196.2 / 2 × 0.05².
    let fell = 1003.0 - position(&dom, cube).y;
    assert!((fell - 0.245).abs() < 0.05, "{fell}");
    run(&mut physics, &mut dom, 1.0);
    // A stud down, clear of the base.
    let at = position(&dom, cube);
    assert!((at - Vec3::new(0.0, 1002.0, 0.0)).length() < 0.1, "{at}");
    let read = number(&dom, held, "CurrentPosition");
    assert!((read + 1.0).abs() < 0.1, "{read}");
}

#[test]
fn a_prismatic_motor_and_servo() {
    let mut dom = Dom::new();
    let (cube, held) = slider(
        &mut dom,
        "PrismaticConstraint",
        CFrame::IDENTITY,
        CFrame::IDENTITY,
    );
    set(&mut dom, held, "ActuatorType", Value::Enum(MOTOR));
    set(&mut dom, held, "Velocity", Value::Float32(3.0));
    set(&mut dom, held, "MotorMaxForce", Value::Float32(1e9));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let at = position(&dom, cube);
    assert!((at - Vec3::new(3.0, 1003.0, 0.0)).length() < 0.1, "{at}");
    let read = number(&dom, held, "CurrentPosition");
    assert!((read - 3.0).abs() < 0.1, "{read}");

    // A weak motor speeds up by MotorMaxForce / mass.
    set(&mut dom, held, "MotorMaxForce", Value::Float32(5.6));
    set(&mut dom, held, "Velocity", Value::Float32(100.0));
    let speed = |dom: &Dom| {
        dom.vector3_property(cube, "AssemblyLinearVelocity")
            .unwrap()
            .x
    };
    let before = speed(&dom);
    run(&mut physics, &mut dom, 0.5);
    let gained = speed(&dom) - before;
    assert!((gained - 0.5).abs() < 0.05, "{gained}");

    // The servo goes to its target at its speed, and stays.
    set(&mut dom, held, "ActuatorType", Value::Enum(SERVO));
    set(&mut dom, held, "TargetPosition", Value::Float32(-2.0));
    set(&mut dom, held, "Speed", Value::Float32(4.0));
    set(&mut dom, held, "ServoMaxForce", Value::Float32(1e9));
    let from = position(&dom, cube).x;
    run(&mut physics, &mut dom, 0.5);
    let went = from - position(&dom, cube).x;
    assert!((went - 2.0).abs() < 0.15, "{went}");
    run(&mut physics, &mut dom, 3.0);
    let at = position(&dom, cube);
    assert!((at - Vec3::new(-2.0, 1003.0, 0.0)).length() < 0.05, "{at}");
}

#[test]
fn a_cylindrical_constraint_slides_and_turns_about_its_axis() {
    // Upright: the cube falls to the lower limit, and the angular motor
    // turns it about the axis it slides on.
    let mut dom = Dom::new();
    let (cube, held) = slider(&mut dom, "CylindricalConstraint", upright(), upright());
    set(&mut dom, held, "LimitsEnabled", Value::Bool(true));
    set(&mut dom, held, "LowerLimit", Value::Float32(-1.0));
    set(&mut dom, held, "UpperLimit", Value::Float32(1.0));
    set(&mut dom, held, "AngularActuatorType", Value::Enum(MOTOR));
    set(&mut dom, held, "AngularVelocity", Value::Float32(2.0));
    set(&mut dom, held, "MotorMaxTorque", Value::Float32(1e9));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let at = position(&dom, cube);
    assert!((at - Vec3::new(0.0, 1002.0, 0.0)).length() < 0.1, "{at}");
    let turned = yaw(&dom, cube);
    assert!((turned - 1.0).abs() < 0.05, "{turned}");
    let read = number(&dom, held, "CurrentAngle");
    assert!((read - 57.3).abs() < 3.0, "{read}");

    // Its angular limits stop the turn.
    set(&mut dom, held, "AngularLimitsEnabled", Value::Bool(true));
    set(&mut dom, held, "LowerAngle", Value::Float32(-30.0));
    set(&mut dom, held, "UpperAngle", Value::Float32(80.0));
    run(&mut physics, &mut dom, 1.0);
    let read = number(&dom, held, "CurrentAngle");
    assert!((read - 80.0).abs() < 2.0, "{read}");

    // And its angular servo brings it to an angle.
    set(&mut dom, held, "AngularActuatorType", Value::Enum(SERVO));
    set(&mut dom, held, "TargetAngle", Value::Float32(-20.0));
    set(&mut dom, held, "AngularSpeed", Value::Float32(3.0));
    set(&mut dom, held, "ServoMaxTorque", Value::Float32(1e9));
    run(&mut physics, &mut dom, 2.0);
    let read = number(&dom, held, "CurrentAngle");
    assert!((read + 20.0).abs() < 1.0, "{read}");
}

#[test]
fn a_cylindrical_constraint_turns_about_its_inclined_axis() {
    // The way a wheel hangs from a car: it slides level along X, and at
    // InclinationAngle 90 turns about Attachment0's Y, here straight up,
    // where Attachment1's X points. At -90 the axis points down, and the
    // same motor turns it the other way.
    for (inclination, a1, way) in [(90.0, upright(), 1.0), (-90.0, upright().inverse(), -1.0)] {
        let mut dom = Dom::new();
        let (cube, held) = slider(&mut dom, "CylindricalConstraint", CFrame::IDENTITY, a1);
        set(
            &mut dom,
            held,
            "InclinationAngle",
            Value::Float32(inclination),
        );
        set(&mut dom, held, "AngularActuatorType", Value::Enum(MOTOR));
        set(&mut dom, held, "AngularVelocity", Value::Float32(2.0));
        set(&mut dom, held, "MotorMaxTorque", Value::Float32(1e9));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.5);
        let at = position(&dom, cube);
        assert!(
            (at - Vec3::new(0.0, 1003.0, 0.0)).length() < 0.02,
            "{inclination} {at}"
        );
        let turned = yaw(&dom, cube);
        assert!((turned - way).abs() < 0.05, "{inclination} {turned}");
        let read = number(&dom, held, "CurrentAngle");
        assert!((read - 57.3).abs() < 3.0, "{inclination} {read}");
    }
}

#[test]
fn loaded_axle_on_a_pivot_keeps_its_spin_axis_level() {
    use super::aligners::{attachment, constrain, rotation, weightless};
    use super::holding::{AT, post};
    for (joint, actuator) in [
        ("HingeConstraint", "ActuatorType"),
        ("CylindricalConstraint", "AngularActuatorType"),
    ] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let base = post(&mut dom, AT);
        let arm = part(&mut dom, AT, Vec3::splat(1.2), false);
        set(&mut dom, arm, "CanCollide", Value::Bool(false));
        let mount = attachment(&mut dom, base, upright().inverse());
        let pivot = attachment(&mut dom, arm, upright().inverse());
        constrain(&mut dom, "HingeConstraint", mount, Some(pivot), &[]);
        let (rotor, bearing) = if joint == "HingeConstraint" {
            (
                block(&mut dom, AT, false),
                attachment(&mut dom, arm, CFrame::IDENTITY),
            )
        } else {
            let wheel = part(&mut dom, AT, Vec3::new(0.6, 3.0, 3.0), false);
            set(&mut dom, wheel, "Shape", Value::Enum(2));
            (wheel, pivot)
        };
        let axle = attachment(&mut dom, rotor, CFrame::IDENTITY);
        let drive = constrain(
            &mut dom,
            joint,
            bearing,
            Some(axle),
            &[
                (actuator, Value::Enum(MOTOR)),
                ("AngularVelocity", Value::Float32(100.0)),
                ("MotorMaxTorque", Value::Float32(2_000.0)),
            ],
        );
        if joint == "CylindricalConstraint" {
            set(&mut dom, drive, "InclinationAngle", Value::Float32(90.0));
        }
        let load = attachment(&mut dom, arm, CFrame::IDENTITY);
        constrain(
            &mut dom,
            "Torque",
            axle,
            Some(load),
            &[
                ("Torque", super::v3(0.0, 0.0, 12_500.0)),
                ("RelativeTo", Value::Enum(1)),
            ],
        );
        let mut physics = Physics::new();

        for _ in 0..60 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let axis = rotation(&dom, rotor).x_axis;
            assert!(axis.y.abs() < 10.0_f32.to_radians().sin(), "{joint} {axis}");
        }
    }
}
