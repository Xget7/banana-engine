use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::aligners::{apart, attachment, constrain, rotation, weightless};
use super::movers::{cube, spin, velocity};
use super::{block, position, run, set, v3};
use crate::Physics;

const MASS: f32 = 5.6;
const INERTIA: f32 = MASS * 4.0 / 6.0;
const WORLD: Value = Value::Enum(2);
const ATTACHMENT1: Value = Value::Enum(1);
const ATTACHMENT0: Value = Value::Enum(0);

fn torque(max: f32) -> (&'static str, Value) {
    ("MaxTorque", Value::Float32(max))
}

fn upright() -> CFrame {
    CFrame::angles(0.0, 0.0, FRAC_PI_2)
}

fn near(a: Vec3, b: Vec3, within: f32) -> bool {
    (a - b).length() < within
}

#[test]
fn the_enum_these_tests_set_means_what_they_say() {
    let mut dom = Dom::new();
    let c = cube(&mut dom, 0.0);
    let a = attachment(&mut dom, c, CFrame::IDENTITY);
    let turner = constrain(&mut dom, "AngularVelocity", a, None, &[]);
    for (value, name) in [
        (WORLD, "World"),
        (ATTACHMENT1, "Attachment1"),
        (ATTACHMENT0, "Attachment0"),
    ] {
        set(&mut dom, turner, "RelativeTo", value);
        assert_eq!(dom.enum_item_property(turner, "RelativeTo"), Some(name));
    }
}

#[test]
fn angular_velocity_turns_its_part_at_the_speed_asked() {
    let cases = [
        (v3(0.0, 3.0, 0.0), WORLD, 1e6, true, Vec3::Y * 3.0),
        (v3(3.0, 0.0, 0.0), ATTACHMENT0, 1e6, true, Vec3::Y * 3.0),
        (v3(0.0, 3.0, 0.0), WORLD, 0.0, true, Vec3::ZERO),
        (v3(0.0, 3.0, 0.0), WORLD, 1e6, false, Vec3::ZERO),
    ];
    for (target, relative, max, enabled, turns) in cases {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let c = cube(&mut dom, 0.0);
        let a = attachment(&mut dom, c, upright());
        constrain(
            &mut dom,
            "AngularVelocity",
            a,
            None,
            &[
                ("AngularVelocity", target.clone()),
                ("RelativeTo", relative.clone()),
                torque(max),
                ("Enabled", Value::Bool(enabled)),
            ],
        );
        run(&mut Physics::new(), &mut dom, 0.5);
        let w = spin(&dom, c);
        assert!(near(w, turns, 0.01), "{target:?} {relative:?} {max}: {w}");
    }
}

#[test]
fn angular_velocity_gains_speed_at_its_torque() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let c = cube(&mut dom, 0.0);
    let a = attachment(&mut dom, c, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "AngularVelocity",
        a,
        None,
        &[
            ("AngularVelocity", v3(0.0, 50.0, 0.0)),
            ("RelativeTo", WORLD),
            torque(2.0 * INERTIA),
        ],
    );
    run(&mut Physics::new(), &mut dom, 1.0);
    let w = spin(&dom, c).y;
    assert!((w - 2.0).abs() < 0.08, "{w}");
}

#[test]
fn angular_velocity_relative_to_another_part_pushes_it_back_only_when_asked() {
    for reaction in [false, true] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let one = cube(&mut dom, 0.0);
        let two = cube(&mut dom, 6.0);
        let a0 = attachment(&mut dom, one, CFrame::IDENTITY);
        let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
        constrain(
            &mut dom,
            "AngularVelocity",
            a0,
            Some(a1),
            &[
                ("AngularVelocity", v3(0.0, 3.0, 0.0)),
                ("RelativeTo", ATTACHMENT1),
                ("ReactionTorqueEnabled", Value::Bool(reaction)),
                torque(1e6),
            ],
        );
        run(&mut Physics::new(), &mut dom, 0.5);
        let (w0, w1) = (spin(&dom, one), spin(&dom, two));
        assert!(near(w0 - w1, Vec3::Y * 3.0, 0.01), "{w0} {w1}");
        let share = if reaction { -1.5 } else { 0.0 };
        assert!((w1.y - share).abs() < 0.05, "{w1}");
    }
}

fn line(dom: &mut Dom, far: f32, anchored: bool, props: &[(&str, Value)]) -> [InstanceId; 2] {
    weightless(dom);
    let one = cube(dom, 0.0);
    let two = block(dom, Vec3::new(far, 1000.0, 0.0), anchored);
    let a0 = attachment(dom, one, CFrame::IDENTITY);
    let a1 = attachment(dom, two, CFrame::IDENTITY);
    let mut all = vec![("Magnitude", Value::Float32(10.0 * MASS))];
    all.extend(props.iter().cloned());
    constrain(dom, "LineForce", a0, Some(a1), &all);
    [one, two]
}

#[test]
fn line_force_pulls_its_part_toward_the_other_attachment() {
    let inverse = |magnitude: f32| {
        vec![
            ("InverseSquareLaw", Value::Bool(true)),
            ("Magnitude", Value::Float32(magnitude)),
        ]
    };
    let mut capped = inverse(4e4 * MASS);
    capped.push(("MaxForce", Value::Float32(10.0 * MASS)));
    let cases = [
        (vec![], 10.0),
        (vec![("Magnitude", Value::Float32(-10.0 * MASS))], -10.0),
        (vec![("Enabled", Value::Bool(false))], 0.0),
        (vec![("MaxForce", Value::Float32(MASS))], 10.0),
        (inverse(4000.0 * MASS), 10.0),
        (capped, 10.0),
    ];
    for (props, gained) in cases {
        let mut dom = Dom::new();
        let [one, _] = line(&mut dom, 20.0, true, &props);
        run(&mut Physics::new(), &mut dom, 0.1);
        let v = velocity(&dom, one);
        assert!(near(v, Vec3::X * gained * 0.1, 0.02), "{props:?}: {v}");
    }
}

#[test]
fn line_force_pulls_the_other_part_only_when_asked() {
    for reaction in [false, true] {
        let mut dom = Dom::new();
        let props = [("ReactionForceEnabled", Value::Bool(reaction))];
        let [one, two] = line(&mut dom, 20.0, false, &props);
        run(&mut Physics::new(), &mut dom, 0.5);
        let (v0, v1) = (velocity(&dom, one), velocity(&dom, two));
        assert!(near(v0, Vec3::X * 5.0, 0.01), "{v0}");
        let back = if reaction { -5.0 } else { 0.0 };
        assert!(near(v1, Vec3::X * back, 0.01), "{v1}");
    }
}

#[test]
fn line_force_pulls_at_its_attachment_unless_told_the_center() {
    for center in [false, true] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let one = cube(&mut dom, 0.0);
        let post = block(&mut dom, Vec3::new(20.0, 1000.0, 0.0), true);
        let a0 = attachment(&mut dom, one, CFrame::from_position(Vec3::Y));
        let a1 = attachment(&mut dom, post, CFrame::from_position(Vec3::Y));
        let props = [
            ("Magnitude", Value::Float32(MASS)),
            ("ApplyAtCenterOfMass", Value::Bool(center)),
        ];
        constrain(&mut dom, "LineForce", a0, Some(a1), &props);
        run(&mut Physics::new(), &mut dom, 0.25);
        let turning = spin(&dom, one).length() > 0.1;
        assert_eq!(turning, !center);
        let rises = velocity(&dom, one).y > 0.005;
        assert_eq!(rises, center);
    }
}

fn twisted(
    dom: &mut Dom,
    degrees: f32,
    anchored: bool,
    props: &[(&str, Value)],
) -> ([InstanceId; 2], InstanceId) {
    weightless(dom);
    let one = block(dom, Vec3::new(0.0, 1000.0, 0.0), anchored);
    let two = block(dom, Vec3::new(5.0, 1000.0, 0.0), false);
    let turned = CFrame::angles(0.0, 0.0, degrees.to_radians());
    let at = CFrame::from_position(position(dom, two)) * turned;
    set(dom, two, "CFrame", Value::CFrame(at));
    let a0 = attachment(dom, one, CFrame::IDENTITY);
    let a1 = attachment(dom, two, CFrame::IDENTITY);
    let spring = constrain(dom, "TorsionSpringConstraint", a0, Some(a1), props);
    ([one, two], spring)
}

fn tilt(dom: &Dom, [one, two]: [InstanceId; 2]) -> f32 {
    let (a, b) = (rotation(dom, one).y_axis, rotation(dom, two).y_axis);
    a.angle_between(b).to_degrees()
}

fn torsion(stiffness: f32, damping: f32) -> [(&'static str, Value); 2] {
    [
        ("Stiffness", Value::Float32(stiffness)),
        ("Damping", Value::Float32(damping)),
    ]
}

#[test]
fn a_torsion_spring_brings_the_secondary_axes_into_line() {
    for anchored in [true, false] {
        let mut dom = Dom::new();
        let (pair, _) = twisted(&mut dom, 60.0, anchored, &torsion(60.0, 30.0));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        let started = tilt(&dom, pair);
        assert!(started < 59.0 && started > 30.0, "{started}");
        run(&mut physics, &mut dom, 3.0);
        assert!(tilt(&dom, pair) < 1.0, "{}", tilt(&dom, pair));
        let (w0, w1) = (spin(&dom, pair[0]), spin(&dom, pair[1]));
        assert!((w0 + w1).length() < 0.01 || anchored, "{w0} {w1}");
    }
}

#[test]
fn a_torsion_spring_turns_with_its_stiffness_and_no_more_than_its_torque() {
    let first = |max| {
        let mut dom = Dom::new();
        let mut props = torsion(INERTIA, 0.0).to_vec();
        props.push(torque(max));
        let (pair, _) = twisted(&mut dom, 60.0, true, &props);
        run(&mut Physics::new(), &mut dom, 0.1);
        spin(&dom, pair[1]).z
    };
    let free = first(f32::INFINITY);
    assert!((free + 60f32.to_radians() * 0.1).abs() < 0.004, "{free}");
    let weak = first(INERTIA / 2.0);
    assert!((weak + 0.05).abs() < 0.001, "{weak}");
    assert_eq!(first(0.0), 0.0);
}

#[test]
fn a_torsion_spring_leaves_the_turn_about_its_axis_free() {
    let mut dom = Dom::new();
    let (pair, _) = twisted(&mut dom, 0.0, true, &torsion(60.0, 30.0));
    set(
        &mut dom,
        pair[1],
        "AssemblyAngularVelocity",
        v3(0.0, 2.0, 0.0),
    );
    run(&mut Physics::new(), &mut dom, 0.5);
    let w = spin(&dom, pair[1]);
    assert!(w.y > 1.9, "{w}");
    assert!(apart(rotation(&dom, pair[0]), rotation(&dom, pair[1])) > 0.9);
}

#[test]
fn a_stiff_torsion_spring_does_not_blow_up() {
    let mut dom = Dom::new();
    let (pair, _) = twisted(&mut dom, 60.0, false, &torsion(1e6, 1e4));
    run(&mut Physics::new(), &mut dom, 2.0);
    assert!(tilt(&dom, pair) < 0.5, "{}", tilt(&dom, pair));
    assert!(spin(&dom, pair[1]).length() < 0.5);
}

struct Car {
    body: Vec3,
    axles: [f32; 2],
    diameter: f32,
    torque: f32,
    spins: [f32; 2],
}

fn car(dom: &mut Dom, at: Vec3, car: &Car) -> (InstanceId, Vec<InstanceId>) {
    let floor = block(dom, at - Vec3::Y * 2.0, true);
    set(dom, floor, "Size", v3(400.0, 4.0, 400.0));
    let up = car.diameter * 0.5;
    let chassis = block(dom, at + Vec3::Y * 2.0 * up, false);
    set(dom, chassis, "Size", v3(car.body.x, car.body.y, car.body.z));
    let [x, z] = car.axles;
    let wheels = [(-x, -z), (x, -z), (-x, z), (x, z)]
        .into_iter()
        .map(|(x, z)| {
            let wheel = block(dom, at + Vec3::new(x, up, z), false);
            set(dom, wheel, "Size", v3(1.0, car.diameter, car.diameter));
            set(dom, wheel, "Shape", Value::Enum(2));
            let a0 = attachment(dom, chassis, CFrame::from_position(Vec3::new(x, -up, z)));
            let a1 = attachment(dom, wheel, CFrame::IDENTITY);
            let spin = car.spins[usize::from(x > 0.0)];
            constrain(
                dom,
                "HingeConstraint",
                a0,
                Some(a1),
                &[
                    ("ActuatorType", Value::Enum(1)),
                    ("MotorMaxTorque", Value::Float32(car.torque)),
                    ("AngularVelocity", Value::Float32(spin)),
                ],
            );
            wheel
        })
        .collect();
    (chassis, wheels)
}

#[test]
fn a_motored_wheel_rests_as_deep_as_in_studio() {
    let mut dom = Dom::new();
    let shape = Car {
        body: Vec3::new(6.0, 1.0, 12.0),
        axles: [3.6, 4.0],
        diameter: 3.0,
        torque: 1e5,
        spins: [10.0; 2],
    };
    let (chassis, wheels) = car(&mut dom, Vec3::X * 20.0, &shape);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 3.0);
    for &wheel in &wheels {
        let depth = 1.5 - position(&dom, wheel).y;
        assert!((depth - 0.05).abs() < 0.003, "{depth}");
    }
    let speed = velocity(&dom, chassis).length();
    assert!((speed - 14.75).abs() < 0.03, "{speed}");
}

#[test]
fn a_car_with_uneven_sides_holds_or_circles_as_in_studio() {
    for (left, right, half, speeds, turns) in [
        (7.5, 0.0, 6.0, 3.3..5.0, 0.36..0.5),
        (15.0, 0.0, 6.0, 9.5..13.7, 0.98..1.36),
        (7.5, 3.75, 5.0, 9.5..12.0, 0.3..0.36),
        (7.5, 3.75, 8.0, 7.3..8.2, 0.0..0.04),
    ] {
        let mut dom = Dom::new();
        let shape = Car {
            body: Vec3::new(4.0, 1.0, 14.0),
            axles: [3.5, half],
            diameter: 4.0,
            torque: 1e6,
            spins: [left, right],
        };
        let (chassis, _) = car(&mut dom, Vec3::ZERO, &shape);
        run(&mut Physics::new(), &mut dom, 5.0);
        let speed = velocity(&dom, chassis).length();
        let turn = spin(&dom, chassis).y.abs();
        assert!(
            speeds.contains(&speed) && turns.contains(&turn),
            "{left} {right} {half}: {speed} {turn}"
        );
    }
}

#[test]
fn a_part_spinning_as_it_slides_is_slowed_at_each_contact() {
    for (size, spin_left, speed_left) in [
        (Vec3::new(4.0, 1.0, 4.0), 4.92, 8.5),
        (Vec3::new(8.0, 1.0, 2.0), 5.21, 9.35),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let floor = block(&mut dom, Vec3::new(0.0, -2.0, 0.0), true);
        set(&mut dom, floor, "Size", v3(400.0, 4.0, 400.0));
        let slab = block(&mut dom, Vec3::Y * 0.5, false);
        set(&mut dom, slab, "Size", v3(size.x, size.y, size.z));
        run(&mut physics, &mut dom, 0.5);
        set(&mut dom, slab, "AssemblyLinearVelocity", v3(0.0, 0.0, 10.0));
        set(
            &mut dom,
            slab,
            "AssemblyAngularVelocity",
            v3(0.0, 10.0, 0.0),
        );
        run(&mut physics, &mut dom, 0.1);
        let (turn, speed) = (spin(&dom, slab).y, velocity(&dom, slab).length());
        assert!(
            (turn - spin_left).abs() < 0.9 && (speed - speed_left).abs() < 0.3,
            "{size}: {turn} {speed}"
        );
    }
}
