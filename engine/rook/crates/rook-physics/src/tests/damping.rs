use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::{block, child, part, position, run, set, v3};
use crate::assembly::Impulse;
use crate::{Authority, Physics};

fn weightless(dom: &mut Dom) {
    let ws = dom.get_service("Workspace").unwrap();
    set(dom, ws, "Gravity", Value::Float32(0.0));
}

fn velocity(dom: &Dom, id: InstanceId) -> Vec3 {
    dom.vector3_property(id, "AssemblyLinearVelocity").unwrap()
}

fn spin(dom: &Dom, id: InstanceId) -> Vec3 {
    dom.vector3_property(id, "AssemblyAngularVelocity").unwrap()
}

fn boxed(dom: &mut Dom, at: Vec3) -> InstanceId {
    part(dom, at, Vec3::new(3.0, 4.0, 6.0), false)
}

fn hinge(dom: &mut Dom) -> (InstanceId, InstanceId, InstanceId) {
    weightless(dom);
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
fn angular_damping_retains_95_percent_per_second_at_any_frame_rate() {
    let expected = 1.5 * 0.95_f32.powf(1.0);
    for dt in [
        1.0_f64 / 240.0,
        1.0 / 120.0,
        1.0 / 60.0,
        1.0 / 30.0,
        1.0 / 144.0,
    ] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let p = boxed(&mut dom, Vec3::new(0.0, 1000.0, 0.0));
        set(&mut dom, p, "AssemblyAngularVelocity", v3(0.0, 1.5, 0.0));
        let mut physics = Physics::new();
        let frames = (1.0 / dt).round() as u32;
        for _ in 0..frames {
            physics.sync(&mut dom);
            physics.step(dt);
            physics.write_back(&mut dom);
        }
        let w = spin(&dom, p);
        assert!((w.y - expected).abs() < 2e-4, "dt {dt}: {w}");
        assert!(w.x.abs() < 1e-6 && w.z.abs() < 1e-6, "dt {dt}: {w}");
    }
}

#[test]
fn angular_damping_is_general_across_axes_sizes_and_spin_speeds() {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        for size in [2.0f32, 3.0, 4.0] {
            for speed in [0.5f32, 3.0, 8.0] {
                let mut dom = Dom::new();
                weightless(&mut dom);
                let p = part(
                    &mut dom,
                    Vec3::new(0.0, 1000.0, 0.0),
                    Vec3::splat(size),
                    false,
                );
                let initial = axis * speed;
                let linear = v3(5.0, 0.0, 0.0);
                set(
                    &mut dom,
                    p,
                    "AssemblyAngularVelocity",
                    v3(initial.x, initial.y, initial.z),
                );
                set(&mut dom, p, "AssemblyLinearVelocity", linear);
                let mut physics = Physics::new();
                run(&mut physics, &mut dom, 0.5);
                let w = spin(&dom, p);
                let expected = speed * 0.95_f32.powf(0.5);
                let tolerance = speed * 2e-4 + 1e-5;
                assert!(
                    (w.length() - expected).abs() < tolerance,
                    "axis {axis:?} size {size} speed {speed}: {w}"
                );
                assert!(
                    w.normalize().dot(axis) > 0.999999,
                    "axis {axis:?} size {size} speed {speed}: {w}"
                );
                let v = velocity(&dom, p);
                assert!(
                    (v - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-5,
                    "axis {axis:?} size {size} speed {speed}: {v}"
                );
            }
        }
    }
}

#[test]
fn angular_impulse_and_direct_assignment_decay_alike() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let kicked = boxed(&mut dom, Vec3::new(0.0, 1000.0, 0.0));
    let assigned = boxed(&mut dom, Vec3::new(20.0, 1000.0, 0.0));
    set(
        &mut dom,
        assigned,
        "AssemblyAngularVelocity",
        v3(0.0, 1.5, 0.0),
    );
    let mut physics = Physics::new();
    physics.apply_impulse(&mut dom, kicked, Impulse::Angular(Vec3::Y * 283.5));
    assert_eq!(spin(&dom, kicked), Vec3::ZERO);
    run(&mut physics, &mut dom, 0.4);
    let expected = 1.5 * 0.95_f32.powf(0.4);
    let wk = spin(&dom, kicked);
    let wa = spin(&dom, assigned);
    assert!((wk.y - expected).abs() < 2e-4, "{wk}");
    assert!((wa.y - expected).abs() < 2e-4, "{wa}");
    assert!((wk - wa).length() < 2e-4, "{wk} {wa}");
    assert_eq!(velocity(&dom, kicked), Vec3::ZERO);
}

#[test]
fn angular_damping_applies_to_a_welded_assembly() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let root = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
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
        set(&mut dom, p, "AssemblyAngularVelocity", v3(0.0, 1.5, 0.0));
    }
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let expected = 1.5 * 0.95_f32.powf(0.5);
    let w = spin(&dom, root);
    assert!((w.y - expected).abs() < 1e-3, "{w}");
    assert!((spin(&dom, arm) - w).length() < 1e-5);
    assert!(((position(&dom, arm) - position(&dom, root)).length() - 4.0).abs() < 1e-3);
}

#[test]
fn angular_damping_works_with_a_hinge_constraint() {
    let mut dom = Dom::new();
    let (_, wheel, _) = hinge(&mut dom);
    set(
        &mut dom,
        wheel,
        "AssemblyAngularVelocity",
        v3(0.0, 1.5, 0.0),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let expected = 1.5 * 0.95_f32.powf(0.5);
    assert!((position(&dom, wheel) - Vec3::new(0.0, 1003.0, 0.0)).length() < 0.02);
    let w = spin(&dom, wheel);
    assert!((w.y - expected).abs() < 2e-3, "{w}");
}

#[test]
fn angular_damping_keeps_a_driven_hinge_turning() {
    let mut dom = Dom::new();
    let (_, wheel, h) = hinge(&mut dom);
    set(&mut dom, h, "ActuatorType", Value::Enum(1));
    set(&mut dom, h, "AngularVelocity", Value::Float32(2.0));
    set(&mut dom, h, "MotorMaxTorque", Value::Float32(1e6));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    assert!((position(&dom, wheel) - Vec3::new(0.0, 1003.0, 0.0)).length() < 0.02);
    let w = spin(&dom, wheel);
    assert!((w.y - 2.0).abs() < 0.05, "{w}");
}

#[test]
fn angular_damping_leaves_linear_anchored_and_remote_bodies_alone() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let free = boxed(&mut dom, Vec3::new(0.0, 1000.0, 0.0));
    set(&mut dom, free, "AssemblyLinearVelocity", v3(5.0, 0.0, 0.0));
    set(&mut dom, free, "AssemblyAngularVelocity", v3(0.0, 1.5, 0.0));

    let anchored = boxed(&mut dom, Vec3::new(20.0, 1000.0, 0.0));
    set(&mut dom, anchored, "Anchored", Value::Bool(true));
    set(
        &mut dom,
        anchored,
        "AssemblyAngularVelocity",
        v3(0.0, 1.5, 0.0),
    );
    let anchored_start = dom.cframe_property(anchored, "CFrame").unwrap();

    let impulse_anchor = boxed(&mut dom, Vec3::new(40.0, 1000.0, 0.0));
    set(&mut dom, impulse_anchor, "Anchored", Value::Bool(true));
    let impulse_start = dom.cframe_property(impulse_anchor, "CFrame").unwrap();

    let ws = dom.get_service("Workspace").unwrap();
    let model = child(&mut dom, "Model", ws, &[]);
    let remote = boxed(&mut dom, Vec3::new(60.0, 1000.0, 0.0));
    dom.set_parent(remote, Some(model)).unwrap();
    set(
        &mut dom,
        remote,
        "AssemblyAngularVelocity",
        v3(0.0, 1.5, 0.0),
    );
    let remote_start = dom.cframe_property(remote, "CFrame").unwrap();

    let mut physics = Physics::with_authority(Authority::Except(vec![model]));
    physics.apply_impulse(&mut dom, impulse_anchor, Impulse::Angular(Vec3::Y * 283.5));
    run(&mut physics, &mut dom, 0.5);

    assert!((velocity(&dom, free) - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-5);
    let expected = 1.5 * 0.95_f32.powf(0.5);
    assert!((spin(&dom, free).y - expected).abs() < 2e-4);

    assert_eq!(
        dom.cframe_property(anchored, "CFrame").unwrap(),
        anchored_start
    );
    assert_eq!(spin(&dom, anchored), Vec3::new(0.0, 1.5, 0.0));
    assert_eq!(
        dom.cframe_property(impulse_anchor, "CFrame").unwrap(),
        impulse_start
    );
    assert_eq!(spin(&dom, impulse_anchor), Vec3::ZERO);
    assert_eq!(dom.cframe_property(remote, "CFrame").unwrap(), remote_start);
    assert_eq!(spin(&dom, remote), Vec3::new(0.0, 1.5, 0.0));
}

#[test]
fn a_hinge_resists_spin_in_proportion_to_the_bending_moment() {
    use super::aligners::{attachment, constrain};
    for (arm, expected) in [(0.0, 38.0), (0.5, 37.04), (1.0, 36.09)] {
        let mut dom = Dom::new();
        let hub = block(&mut dom, Vec3::NEG_X * 3.0, true);
        let wheel = part(&mut dom, Vec3::ZERO, Vec3::new(1.0, 4.0, 4.0), false);
        set(&mut dom, wheel, "Shape", Value::Enum(2));
        let along = |x| CFrame::from_position(Vec3::X * x);
        let a = attachment(&mut dom, hub, along(3.0 - arm));
        let b = attachment(&mut dom, wheel, along(-arm));
        constrain(&mut dom, "HingeConstraint", a, Some(b), &[]);
        set(
            &mut dom,
            wheel,
            "AssemblyAngularVelocity",
            v3(40.0, 0.0, 0.0),
        );
        run(&mut Physics::new(), &mut dom, 1.0);
        let speed = spin(&dom, wheel).x;
        assert!((speed - expected).abs() < 0.03, "{arm}: {speed}");
    }
}
