use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::aligners::{apart, attachment, constrain, rotation, weightless};
use super::movers::{cube, spin, velocity};
use super::{block, child, floor, position, run, set, v3};
use crate::Physics;

pub(super) const AT: Vec3 = Vec3::new(0.0, 1000.0, 0.0);

pub(super) fn post(dom: &mut Dom, at: Vec3) -> InstanceId {
    let post = block(dom, at, true);
    set(dom, post, "CanCollide", Value::Bool(false));
    post
}

fn quarter_about_x() -> CFrame {
    CFrame::angles(FRAC_PI_2, 0.0, 0.0)
}

fn upright() -> CFrame {
    CFrame::angles(0.0, 0.0, FRAC_PI_2)
}

pub(super) fn shove(dom: &mut Dom, part: InstanceId, linear: Vec3, angular: Vec3) {
    set(
        dom,
        part,
        "AssemblyLinearVelocity",
        v3(linear.x, linear.y, linear.z),
    );
    set(
        dom,
        part,
        "AssemblyAngularVelocity",
        v3(angular.x, angular.y, angular.z),
    );
}

fn cross(dom: &mut Dom, props: &[(&str, Value)]) -> (InstanceId, InstanceId) {
    let post = post(dom, AT);
    let c = cube(dom, 0.0);
    let a0 = attachment(dom, post, CFrame::IDENTITY);
    let a1 = attachment(dom, c, quarter_about_x());
    let held = constrain(dom, "UniversalConstraint", a0, Some(a1), props);
    (c, held)
}

#[test]
fn a_universal_joint_bends_both_ways_and_does_not_twist() {
    for (turning, bends) in [(Vec3::X, false), (Vec3::Y, true), (Vec3::Z, true)] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let (c, _) = cross(&mut dom, &[]);
        let before = rotation(&dom, c);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        shove(&mut dom, c, Vec3::ZERO, turning);
        run(&mut physics, &mut dom, 0.5);
        let turned = apart(before, rotation(&dom, c));
        assert_eq!(turned > 0.4, bends, "{turning}: {turned}");
        assert!(bends || turned < 0.01, "{turning}: {turned}");
        assert!((position(&dom, c) - AT).length() < 0.02, "{turning}");
    }
}

#[test]
fn a_bent_universal_joint_keeps_its_secondary_axes_square() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (c, _) = cross(&mut dom, &[]);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    shove(&mut dom, c, Vec3::ZERO, Vec3::new(2.0, 1.5, 1.0));
    for _ in 0..60 {
        run(&mut physics, &mut dom, 1.0 / 60.0);
        let y1 = (rotation(&dom, c) * quarter_about_x().rotation).y_axis;
        assert!(y1.dot(Vec3::Y).abs() < 0.02, "{y1}");
    }
    assert!(apart(glam::Mat3::IDENTITY, rotation(&dom, c)) > 0.5);
}

#[test]
fn a_universal_joint_turns_what_it_joins_together() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let one = cube(&mut dom, 0.0);
    let two = cube(&mut dom, 3.0);
    let a0 = attachment(&mut dom, one, CFrame::from_position(Vec3::X * 1.5));
    let a1 = attachment(
        &mut dom,
        two,
        CFrame::from_position(Vec3::X * -1.5) * quarter_about_x(),
    );
    constrain(&mut dom, "UniversalConstraint", a0, Some(a1), &[]);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    shove(&mut dom, one, Vec3::ZERO, Vec3::X * 2.0);
    run(&mut physics, &mut dom, 0.5);
    let (w1, w2) = (spin(&dom, one).x, spin(&dom, two).x);
    assert!((w1 - w2).abs() < 0.05 && w1 > 0.8, "{w1} {w2}");
}

#[test]
fn a_universal_joint_bends_no_further_than_its_max_angle() {
    for (enabled, turning) in [(true, Vec3::Z), (true, Vec3::Y), (false, Vec3::Z)] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let (c, _) = cross(
            &mut dom,
            &[
                ("LimitsEnabled", Value::Bool(enabled)),
                ("MaxAngle", Value::Float32(20.0)),
            ],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        shove(&mut dom, c, Vec3::ZERO, turning * 1.5);
        run(&mut physics, &mut dom, 1.0);
        let bent = apart(glam::Mat3::IDENTITY, rotation(&dom, c)).to_degrees();
        if enabled {
            assert!((bent - 20.0).abs() < 0.5, "{turning}: {bent}");
        } else {
            assert!(bent > 60.0, "{bent}");
        }
    }
}

fn plane(dom: &mut Dom, normal: CFrame) -> (InstanceId, InstanceId) {
    let post = post(dom, AT);
    let c = cube(dom, 4.0);
    let a0 = attachment(dom, post, normal);
    let a1 = attachment(dom, c, CFrame::IDENTITY);
    (c, constrain(dom, "PlaneConstraint", a0, Some(a1), &[]))
}

#[test]
fn a_plane_constraint_keeps_its_attachment_in_the_plane_and_lets_it_turn() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (c, _) = plane(&mut dom, upright());
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    shove(&mut dom, c, Vec3::new(3.0, 2.0, 1.0), Vec3::ONE);
    run(&mut physics, &mut dom, 1.0);
    let moved = position(&dom, c) - (AT + Vec3::X * 4.0);
    assert!((moved.x - 3.0).abs() < 0.1, "{moved}");
    assert!((moved.z - 1.0).abs() < 0.1, "{moved}");
    assert!(moved.y.abs() < 0.02, "{moved}");
    assert!((spin(&dom, c) - Vec3::ONE).length() < 0.15);
}

#[test]
fn a_plane_constraint_carries_weight_across_its_plane_only() {
    for (normal, falls) in [(upright(), false), (CFrame::IDENTITY, true)] {
        let mut dom = Dom::new();
        let (c, _) = plane(&mut dom, normal);
        let off = position(&dom, c);
        run(&mut Physics::new(), &mut dom, 0.5);
        let at = position(&dom, c);
        assert_eq!(at.y < off.y - 10.0, falls, "{at}");
        if !falls {
            assert!((at.y - 1000.0).abs() < 0.05, "{at}");
        }
    }
}

#[test]
fn a_plane_constraint_brings_its_attachment_to_the_plane() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let post = post(&mut dom, AT);
    let c = block(&mut dom, AT + Vec3::new(4.0, 2.0, 0.0), false);
    let a0 = attachment(&mut dom, post, upright());
    let a1 = attachment(&mut dom, c, CFrame::IDENTITY);
    let held = constrain(&mut dom, "PlaneConstraint", a0, Some(a1), &[]);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 2.0);
    let at = position(&dom, c);
    assert!((at.y - 1000.0).abs() < 0.05, "{at}");

    set(&mut dom, held, "Enabled", Value::Bool(false));
    shove(&mut dom, c, Vec3::Y * 2.0, Vec3::ZERO);
    run(&mut physics, &mut dom, 0.5);
    let at = position(&dom, c);
    assert!((at.y - 1001.0).abs() < 0.1, "{at}");
}

fn rigid(dom: &mut Dom, anchored: bool) -> [InstanceId; 5] {
    let one = block(dom, AT, anchored);
    let two = cube(dom, 7.0);
    let a0 = attachment(dom, one, CFrame::from_position(Vec3::X * 1.5));
    let a1 = attachment(
        dom,
        two,
        CFrame::from_position(Vec3::X * -1.5) * CFrame::angles(0.0, 0.0, FRAC_PI_2),
    );
    let held = constrain(dom, "RigidConstraint", a0, Some(a1), &[]);
    [one, two, a0, a1, held]
}

fn attachments_meet(dom: &Dom, [one, two, a0, a1, _]: [InstanceId; 5]) -> bool {
    let world = |part, att| {
        dom.cframe_property(part, "CFrame").unwrap() * dom.cframe_property(att, "CFrame").unwrap()
    };
    let (f0, f1) = (world(one, a0), world(two, a1));
    (f0.position - f1.position).length() < 0.001 && apart(f0.rotation, f1.rotation) < 0.002
}

#[test]
fn a_rigid_constraint_brings_its_attachments_together_and_holds_them() {
    for anchored in [true, false] {
        let mut dom = Dom::new();
        let ids = rigid(&mut dom, anchored);
        let [one, two, ..] = ids;
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.25);
        assert!(attachments_meet(&dom, ids), "anchored {anchored}");
        shove(&mut dom, one, Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0));
        run(&mut physics, &mut dom, 0.25);
        assert!(attachments_meet(&dom, ids), "anchored {anchored}");
        assert_eq!(position(&dom, one).y == 1000.0, anchored);
        assert_eq!(velocity(&dom, two) == Vec3::ZERO, anchored);
    }
}

#[test]
fn a_rigid_constraint_makes_one_assembly() {
    let mut dom = Dom::new();
    let [one, two, _, _, held] = rigid(&mut dom, false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    assert_eq!(physics.body_of(one), physics.body_of(two));
    assert_eq!(
        crate::assembly::connected_parts(&dom, one, true),
        [one, two]
    );
    let joints = crate::joints::part_joints(&dom, one);
    assert_eq!(joints.iter().map(|j| j.id).collect::<Vec<_>>(), [held]);
    set(&mut dom, held, "Enabled", Value::Bool(false));
    run(&mut physics, &mut dom, 0.1);
    assert_ne!(physics.body_of(one), physics.body_of(two));
}

#[test]
fn a_rigid_constraint_follows_its_attachments() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let mut ids = rigid(&mut dom, true);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    set(
        &mut dom,
        ids[2],
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::Y * 4.0)),
    );
    run(&mut physics, &mut dom, 0.1);
    assert!(attachments_meet(&dom, ids));
    assert!(position(&dom, ids[1]).y > 1002.0);

    let elsewhere = post(&mut dom, AT + Vec3::Z * 20.0);
    let a0 = attachment(&mut dom, elsewhere, CFrame::IDENTITY);
    set(
        &mut dom,
        ids[4],
        "Attachment0",
        Value::Ref(Some(a0.to_ref())),
    );
    run(&mut physics, &mut dom, 0.1);
    (ids[0], ids[2]) = (elsewhere, a0);
    assert!(attachments_meet(&dom, ids));

    dom.set_parent(a0, Some(ids[1])).unwrap();
    shove(&mut dom, ids[1], Vec3::Y, Vec3::ZERO);
    run(&mut physics, &mut dom, 0.5);
    let v = velocity(&dom, ids[1]);
    assert!((v.y - 1.0).abs() < 0.05, "{v}");

    dom.set_parent(a0, Some(elsewhere)).unwrap();
    run(&mut physics, &mut dom, 0.1);
    assert!(attachments_meet(&dom, ids));
    dom.destroy(ids[3]).unwrap();
    shove(&mut dom, ids[1], Vec3::Y, Vec3::ZERO);
    run(&mut physics, &mut dom, 0.5);
    let v = velocity(&dom, ids[1]);
    assert!((v.y - 1.0).abs() < 0.05, "{v}");
}

#[test]
fn a_rigid_constraint_moves_its_part_when_a_script_reads_it() {
    let mut dom = Dom::new();
    let one = block(&mut dom, AT, true);
    let two = cube(&mut dom, 7.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0 / 60.0);
    let a0 = attachment(&mut dom, one, CFrame::from_position(Vec3::X * 3.0));
    let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
    constrain(&mut dom, "RigidConstraint", a0, Some(a1), &[]);
    physics.settle_joints(&mut dom, two);
    assert_eq!(position(&dom, two), AT + Vec3::X * 3.0);
}

#[test]
fn an_animation_constraint_holds_its_part_at_its_transform() {
    let cases = [
        (CFrame::IDENTITY, Vec3::new(3.0, 0.0, 0.0)),
        (
            CFrame::from_position(Vec3::Y * 2.0),
            Vec3::new(3.0, 2.0, 0.0),
        ),
    ];
    for (transform, offset) in cases {
        let mut dom = Dom::new();
        let one = block(&mut dom, AT, true);
        let two = cube(&mut dom, 7.0);
        let a0 = attachment(&mut dom, one, CFrame::from_position(Vec3::X * 3.0));
        let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
        let held = constrain(&mut dom, "AnimationConstraint", a0, Some(a1), &[]);
        set(&mut dom, held, "Transform", Value::CFrame(transform));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.5);
        let here = position(&dom, two);
        assert!((here - (AT + offset)).length() < 0.001, "{here}");
    }
}

#[test]
fn an_animation_constraint_without_strength_lets_go_unless_kinematic() {
    let cases = [
        (false, 0.0, 10000.0, false),
        (false, 10000.0, 0.0, true),
        (false, 0.0, 0.0, false),
        (true, 0.0, 0.0, true),
    ];
    for (kinematic, force, torque, holds) in cases {
        let mut dom = Dom::new();
        let one = block(&mut dom, AT, true);
        let two = cube(&mut dom, 3.0);
        let a0 = attachment(&mut dom, one, CFrame::from_position(Vec3::X * 3.0));
        let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
        let held = constrain(&mut dom, "AnimationConstraint", a0, Some(a1), &[]);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        set(&mut dom, held, "IsKinematic", Value::Bool(kinematic));
        set(&mut dom, held, "MaxForce", Value::Float32(force));
        set(&mut dom, held, "MaxTorque", Value::Float32(torque));
        run(&mut physics, &mut dom, 0.25);
        let fell = position(&dom, two).y < AT.y - 1.0;
        assert_eq!(!fell, holds, "{kinematic} {force} {torque}");
        set(&mut dom, held, "MaxForce", Value::Float32(10000.0));
        run(&mut physics, &mut dom, 0.5);
        let here = position(&dom, two);
        assert!((here - (AT + Vec3::X * 3.0)).length() < 0.001, "{here}");
    }
}

#[test]
fn a_non_kinematic_animation_constraint_drives_its_part_within_its_limits() {
    let along = |studs| CFrame::from_position(Vec3::X * studs);
    let turned = CFrame::angles(0.0, 0.0, 10_f32.to_radians());
    let cases = [
        (along(1.0), 1.0e6, false, 1, 0.75, 0.0),
        (along(10.0), 100.0, false, 30, 2.27, 0.0),
        (along(1.5), 1000.0, true, 90, 2.0, 0.0),
        (turned, 10000.0, false, 1, 0.0, 7.5),
    ];
    for (row, (transform, force, solid, frames, x, degrees)) in cases.into_iter().enumerate() {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let one = block(&mut dom, AT, true);
        set(&mut dom, one, "CanCollide", Value::Bool(solid));
        let two = cube(&mut dom, 0.0);
        let a0 = attachment(&mut dom, one, CFrame::IDENTITY);
        let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
        let props = [("MaxForce", Value::Float32(force))];
        let held = constrain(&mut dom, "AnimationConstraint", a0, Some(a1), &props);
        let mut physics = Physics::new();
        if !solid {
            run(&mut physics, &mut dom, 0.1);
        }
        set(&mut dom, held, "Transform", Value::CFrame(transform));
        run(&mut physics, &mut dom, f64::from(frames) / 60.0);
        let moved = (position(&dom, two) - AT).x;
        assert!((moved - x).abs() < 0.06, "{row}: {moved}");
        let angle = rotation(&dom, two).x_axis.y.asin().to_degrees();
        assert!((angle - degrees).abs() < 0.3, "{row}: {angle}");
        let joined = crate::assembly::connected_parts(&dom, one, true);
        assert_eq!(joined, [one], "{row}");
    }
}

#[test]
fn a_part_that_joins_an_anchored_assembly_stops_and_falls_from_rest_when_freed() {
    let mut dom = Dom::new();
    let one = block(&mut dom, AT, true);
    let two = cube(&mut dom, 3.0);
    let ends = [
        ("Part0", Value::Ref(Some(one.to_ref()))),
        ("Part1", Value::Ref(Some(two.to_ref()))),
    ];
    let weld = child(&mut dom, "WeldConstraint", one, &ends);
    set(&mut dom, weld, "Enabled", Value::Bool(false));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    assert!(velocity(&dom, two).y < -30.0);
    set(&mut dom, weld, "Enabled", Value::Bool(true));
    run(&mut physics, &mut dom, 0.1);
    assert_eq!(velocity(&dom, two), Vec3::ZERO);
    set(&mut dom, weld, "Enabled", Value::Bool(false));
    run(&mut physics, &mut dom, 1.0 / 60.0);
    let fall = velocity(&dom, two).y;
    assert!((-5.0..0.0).contains(&fall), "{fall}");
}

#[test]
fn a_rigid_constraint_holds_a_part_to_a_bone() {
    let mut dom = Dom::new();
    let one = block(&mut dom, AT, true);
    let two = cube(&mut dom, 7.0);
    let at = |v| [("CFrame", Value::CFrame(CFrame::from_position(v)))];
    let upper = child(&mut dom, "Bone", one, &at(Vec3::Y * 2.0));
    let lower = child(&mut dom, "Bone", upper, &at(Vec3::X * 3.0));
    let a1 = attachment(&mut dom, two, CFrame::IDENTITY);
    constrain(&mut dom, "RigidConstraint", lower, Some(a1), &[]);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.25);
    let here = position(&dom, two);
    assert!(
        (here - (AT + Vec3::new(3.0, 2.0, 0.0))).length() < 0.001,
        "{here}"
    );
    set(
        &mut dom,
        upper,
        "CFrame",
        Value::CFrame(CFrame::angles(0.0, 0.0, PI)),
    );
    run(&mut physics, &mut dom, 0.25);
    let here = position(&dom, two);
    assert!((here - (AT + Vec3::X * -3.0)).length() < 0.001, "{here}");
}

fn no_collision(dom: &mut Dom, a: InstanceId, b: InstanceId) -> InstanceId {
    let parts = [
        ("Part0", Value::Ref(Some(a.to_ref()))),
        ("Part1", Value::Ref(Some(b.to_ref()))),
    ];
    child(dom, "NoCollisionConstraint", a, &parts)
}

#[test]
fn a_no_collision_constraint_lets_its_two_parts_through_each_other() {
    for swapped in [false, true] {
        let mut dom = Dom::new();
        let ground = floor(&mut dom);
        let through = block(&mut dom, Vec3::new(-4.0, 3.0, 0.0), false);
        let lands = block(&mut dom, Vec3::new(4.0, 3.0, 0.0), false);
        if swapped {
            no_collision(&mut dom, through, ground);
        } else {
            no_collision(&mut dom, ground, through);
        }
        run(&mut Physics::new(), &mut dom, 1.0);
        assert!(position(&dom, through).y < -10.0);
        assert!((position(&dom, lands).y - 1.5).abs() < 0.05);
    }
}

#[test]
fn a_no_collision_constraint_acts_as_soon_as_it_changes() {
    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let b = block(&mut dom, Vec3::Y * 1.5, false);
    let mut physics = Physics::new();
    let rests = |dom: &Dom| (position(dom, b).y - 1.5).abs() < 0.05;
    let nc = no_collision(&mut dom, ground, b);
    set(&mut dom, nc, "Enabled", Value::Bool(false));
    run(&mut physics, &mut dom, 2.0);
    assert!(rests(&dom), "disabled");
    set(&mut dom, nc, "Enabled", Value::Bool(true));
    run(&mut physics, &mut dom, 0.5);
    assert!(position(&dom, b).y < -5.0, "enabled over a resting part");

    let again = |dom: &mut Dom, physics: &mut Physics| {
        let up = CFrame::from_position(Vec3::Y * 1.5);
        set(dom, b, "CFrame", Value::CFrame(up));
        shove(dom, b, Vec3::ZERO, Vec3::ZERO);
        run(physics, dom, 1.0);
    };
    set(&mut dom, nc, "Part0", Value::Ref(None));
    again(&mut dom, &mut physics);
    assert!(rests(&dom), "half set");
    set(&mut dom, nc, "Part0", Value::Ref(Some(ground.to_ref())));
    set(&mut dom, b, "Size", v3(2.0, 2.0, 2.0));
    again(&mut dom, &mut physics);
    assert!(position(&dom, b).y < -5.0, "set again");
    dom.destroy(nc).unwrap();
    again(&mut dom, &mut physics);
    assert!(rests(&dom), "destroyed");
}

#[test]
fn a_no_collision_constraint_still_touches() {
    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let b = block(&mut dom, Vec3::Y * 3.0, false);
    no_collision(&mut dom, ground, b);
    let mut physics = Physics::new();
    let mut began = false;
    for _ in 0..30 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        let touches = physics.take_touches(&dom);
        began |= touches.iter().any(|t| t.began);
    }
    assert!(began);
    assert!(position(&dom, b).y < -5.0);
}

#[test]
fn two_no_collision_constraints_on_a_pair_act_until_both_are_gone() {
    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let b = block(&mut dom, Vec3::Y * 1.5, false);
    let one = no_collision(&mut dom, ground, b);
    let two = no_collision(&mut dom, b, ground);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    dom.destroy(one).unwrap();
    run(&mut physics, &mut dom, 0.4);
    assert!(position(&dom, b).y < -5.0);
    dom.destroy(two).unwrap();
    set(
        &mut dom,
        b,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::Y * 1.5)),
    );
    shove(&mut dom, b, Vec3::ZERO, Vec3::ZERO);
    run(&mut physics, &mut dom, 1.0);
    assert!((position(&dom, b).y - 1.5).abs() < 0.05);
}

#[test]
fn a_new_attachment_frame_moves_an_animation_constraint_at_the_next_step() {
    let mut dom = Dom::new();
    let root = block(&mut dom, AT, true);
    let limb = cube(&mut dom, 0.0);
    let near = attachment(&mut dom, root, CFrame::from_position(Vec3::Y));
    let far = attachment(&mut dom, limb, CFrame::from_position(-Vec3::Y));
    let held = constrain(&mut dom, "AnimationConstraint", near, Some(far), &[]);
    set(&mut dom, held, "IsKinematic", Value::Bool(true));
    let mut physics = Physics::new();
    let mut step = |dom: &mut Dom| {
        run(&mut physics, dom, 0.1);
        (position(dom, limb) - position(dom, root)).y
    };
    assert!((step(&mut dom) - 2.0).abs() < 1e-3);
    for (end, to, apart) in [(near, Vec3::Y * 2.0, 3.0), (far, Vec3::Y * -2.0, 4.0)] {
        set(
            &mut dom,
            end,
            "CFrame",
            Value::CFrame(CFrame::from_position(to)),
        );
        assert!((step(&mut dom) - apart).abs() < 1e-3);
    }
}
