//! AlignPosition, AlignOrientation and LinearVelocity, on 2×2×2 plastic
//! parts (mass 5.6). What Roblox documents of each, and what is Rook's
//! reading of it, is in `docs/behavior/physics/movers.md`.

use glam::{Mat3, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value, Vector2};

use super::movers::{cube, spin, velocity};
use super::{block, child, position, run, set, v3};
use crate::Physics;

const FRAME: f64 = 1.0 / 60.0;

pub(super) fn weightless(dom: &mut Dom) {
    let ws = dom.get_service("Workspace").unwrap();
    set(dom, ws, "Gravity", Value::Float32(0.0));
}

pub(super) fn attachment(dom: &mut Dom, part: InstanceId, at: CFrame) -> InstanceId {
    child(dom, "Attachment", part, &[("CFrame", Value::CFrame(at))])
}

/// A constraint of `class` on `a0` (and `a1`), kept under `a0`'s part.
pub(super) fn constrain(
    dom: &mut Dom,
    class: &str,
    a0: InstanceId,
    a1: Option<InstanceId>,
    props: &[(&str, Value)],
) -> InstanceId {
    let mut all = vec![("Attachment0", Value::Ref(Some(a0.to_ref())))];
    if let Some(a1) = a1 {
        all.push(("Attachment1", Value::Ref(Some(a1.to_ref()))));
    }
    all.extend(props.iter().cloned());
    let part = dom.parent(a0).unwrap();
    child(dom, class, part, &all)
}

pub(super) fn rotation(dom: &Dom, id: InstanceId) -> Mat3 {
    dom.cframe_property(id, "CFrame").unwrap().rotation
}

/// A free cube with an attachment at its center, and an anchored one 10
/// studs along X with another, which nothing collides with: the free cube
/// can be brought into it.
pub(super) fn pair(dom: &mut Dom) -> (InstanceId, InstanceId, InstanceId, InstanceId) {
    let free = cube(dom, 0.0);
    let post = block(dom, Vec3::new(10.0, 1000.0, 0.0), true);
    set(dom, post, "CanCollide", Value::Bool(false));
    let a0 = attachment(dom, free, CFrame::IDENTITY);
    let a1 = attachment(dom, post, CFrame::IDENTITY);
    (free, post, a0, a1)
}

#[test]
fn the_enums_these_tests_set_mean_what_they_say() {
    let mut dom = Dom::new();
    let (_, _, a0, a1) = pair(&mut dom);
    let align = constrain(
        &mut dom,
        "AlignPosition",
        a0,
        Some(a1),
        &[("Mode", Value::Enum(0))],
    );
    assert_eq!(dom.enum_item_property(align, "Mode"), Some("OneAttachment"));
    let turn = constrain(
        &mut dom,
        "AlignOrientation",
        a0,
        Some(a1),
        &[("Mode", Value::Enum(0))],
    );
    assert_eq!(dom.enum_item_property(turn, "Mode"), Some("OneAttachment"));
    let drive = constrain(
        &mut dom,
        "LinearVelocity",
        a0,
        None,
        &[
            ("VelocityConstraintMode", Value::Enum(0)),
            ("RelativeTo", Value::Enum(0)),
        ],
    );
    assert_eq!(
        dom.enum_item_property(drive, "VelocityConstraintMode"),
        Some("Line")
    );
    assert_eq!(
        dom.enum_item_property(drive, "RelativeTo"),
        Some("Attachment0")
    );
    set(&mut dom, drive, "VelocityConstraintMode", Value::Enum(1));
    assert_eq!(
        dom.enum_item_property(drive, "VelocityConstraintMode"),
        Some("Plane")
    );
}

#[test]
fn align_position_brings_its_attachment_to_the_other() {
    let mut dom = Dom::new();
    let (free, _, a0, a1) = pair(&mut dom);
    let align = constrain(
        &mut dom,
        "AlignPosition",
        a0,
        Some(a1),
        &[("MaxForce", Value::Float32(1e6))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    let gap = 10.0 - position(&dom, free).x;
    assert!((gap - 20.0 * (-1.0f32).exp()).abs() < 0.4, "{gap}");
    // Held there against gravity, by a force that carries the cube (its
    // weight is 1099) and no more than that.
    set(&mut dom, align, "MaxForce", Value::Float32(2000.0));
    run(&mut physics, &mut dom, 2.0);
    let at = position(&dom, free);
    assert!(at.distance(Vec3::new(10.0, 1000.0, 0.0)) < 0.02, "{at}");
}

#[test]
fn an_aligner_closes_as_a_critically_damped_spring_at_half_its_responsiveness() {
    for responsiveness in [5.0_f32, 10.0, 20.0, 40.0] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let (free, _, a0, a1) = pair(&mut dom);
        let shared = [
            ("Mode", Value::Enum(0)),
            ("Responsiveness", Value::Float32(responsiveness)),
        ];
        let mut push = shared.to_vec();
        push.extend([
            ("Position", v3(20.0, 1000.0, 0.0)),
            ("MaxForce", Value::Float32(1e7)),
        ]);
        constrain(&mut dom, "AlignPosition", a0, Some(a1), &push);
        let mut twist = shared.to_vec();
        twist.extend([
            (
                "CFrame",
                Value::CFrame(CFrame {
                    position: Vec3::ZERO,
                    rotation: Mat3::from_rotation_y(1.0),
                }),
            ),
            ("MaxTorque", Value::Float32(1e7)),
        ]);
        constrain(&mut dom, "AlignOrientation", a0, Some(a1), &twist);
        let mut physics = Physics::new();
        let rate = responsiveness * 0.5;
        let mut time = 0.0;
        for until in [0.2_f32, 0.4] {
            run(&mut physics, &mut dom, f64::from(until - time));
            time = until;
            let closing = rate * rate * time * (-rate * time).exp();
            let (speed, turn) = (velocity(&dom, free).x, spin(&dom, free).y);
            assert!(
                (speed / 20.0 - closing).abs() < 0.04 * closing + 0.01,
                "{responsiveness} at {until}: {speed}"
            );
            assert!(
                (turn - closing).abs() < 0.04 * closing + 0.01,
                "{responsiveness} at {until}: {turn}"
            );
        }
    }
}

#[test]
fn align_position_counts_the_forces_already_on_its_part() {
    let mut dom = Dom::new();
    let (free, _, a0, a1) = pair(&mut dom);
    let weight = 5.6 * 196.2;
    constrain(
        &mut dom,
        "VectorForce",
        a0,
        None,
        &[
            ("Force", v3(0.0, weight, 0.0)),
            ("RelativeTo", Value::Enum(2)),
            ("ApplyAtCenterOfMass", Value::Bool(true)),
        ],
    );
    constrain(
        &mut dom,
        "AlignPosition",
        a0,
        Some(a1),
        &[
            ("Mode", Value::Enum(0)),
            ("Responsiveness", Value::Float32(5.0)),
            ("Position", v3(20.0, 1000.0, 0.0)),
            ("MaxForce", Value::Float32(1e7)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let at = position(&dom, free);
    assert!((at.y - 1000.0).abs() < 0.2, "{at}");
}

#[test]
fn align_position_with_one_attachment_goes_to_its_position() {
    let mut dom = Dom::new();
    let (free, _, a0, a1) = pair(&mut dom);
    constrain(
        &mut dom,
        "AlignPosition",
        a0,
        Some(a1),
        &[("Mode", Value::Enum(0)), ("Position", v3(0.0, 1004.0, 0.0))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 2.0);
    let at = position(&dom, free);
    assert!(at.distance(Vec3::new(0.0, 1004.0, 0.0)) < 0.02, "{at}");
}

#[test]
fn align_position_keeps_to_its_speed_and_force() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (slow, _, a0, a1) = pair(&mut dom);
    constrain(
        &mut dom,
        "AlignPosition",
        a0,
        Some(a1),
        &[("MaxVelocity", Value::Float32(2.0))],
    );
    let weak = block(&mut dom, Vec3::new(0.0, 1000.0, 20.0), false);
    let w0 = attachment(&mut dom, weak, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "AlignPosition",
        w0,
        None,
        &[
            ("Mode", Value::Enum(0)),
            ("Position", v3(1000.0, 1000.0, 20.0)),
            ("MaxForce", Value::Float32(56.0)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    // Two studs a second, whatever the gap.
    let x = position(&dom, slow).x;
    assert!((x - 2.0).abs() < 0.1, "{x}");
    // 56 on 5.6: 10 studs/s², so 10 studs/s after a second.
    let v = velocity(&dom, weak).x;
    assert!((v - 10.0).abs() < 0.1, "{v}");
}

#[test]
fn align_position_pushes_the_other_part_only_when_asked() {
    for reaction in [false, true] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let a = cube(&mut dom, 0.0);
        let b = cube(&mut dom, 10.0);
        let a0 = attachment(&mut dom, a, CFrame::IDENTITY);
        let a1 = attachment(&mut dom, b, CFrame::IDENTITY);
        constrain(
            &mut dom,
            "AlignPosition",
            a0,
            Some(a1),
            &[("ReactionForceEnabled", Value::Bool(reaction))],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        let (va, vb) = (velocity(&dom, a).x, velocity(&dom, b).x);
        assert!(va > 1.0, "{va}");
        if reaction {
            // Equal and opposite on equal masses.
            assert!((va + vb).abs() < 1e-3, "{va} {vb}");
        } else {
            assert_eq!(vb, 0.0);
        }
    }
}

#[test]
fn align_position_pulls_at_its_attachment_unless_told_the_center() {
    for center in [false, true] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let free = cube(&mut dom, 0.0);
        let post = block(&mut dom, Vec3::new(10.0, 1000.0, 0.0), true);
        set(&mut dom, post, "CanCollide", Value::Bool(false));
        let a0 = attachment(
            &mut dom,
            free,
            CFrame::from_position(Vec3::new(0.0, 0.0, 1.0)),
        );
        let a1 = attachment(
            &mut dom,
            post,
            CFrame::from_position(Vec3::new(0.0, 0.0, 1.0)),
        );
        constrain(
            &mut dom,
            "AlignPosition",
            a0,
            Some(a1),
            &[("ApplyAtCenterOfMass", Value::Bool(center))],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        let turning = spin(&dom, free).length();
        if center {
            assert!(turning < 1e-4, "{turning}");
        } else {
            assert!(turning > 0.5, "{turning}");
        }
    }
}

#[test]
fn a_rigid_align_position_arrives_at_once() {
    // Pulled at its center the cube goes as fast as anything does here,
    // 400 studs a second (Approximation: a rigid pull gives no more), so its 10 studs
    // take six steps, and it stops there dead, whatever MaxForce says.
    // Pulled off center the pull turns it as well, and its attachment
    // stays at the goal while it swings.
    for (off, seconds) in [(0.0, 2.0 * FRAME), (1.0, 0.5)] {
        let mut dom = Dom::new();
        let (free, _, a0, a1) = pair(&mut dom);
        let at = CFrame::from_position(Vec3::new(0.0, 0.0, off));
        set(&mut dom, a0, "CFrame", Value::CFrame(at));
        constrain(
            &mut dom,
            "AlignPosition",
            a0,
            Some(a1),
            &[
                ("RigidityEnabled", Value::Bool(true)),
                ("MaxForce", Value::Float32(1.0)),
            ],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, seconds);
        let cf = dom.cframe_property(free, "CFrame").unwrap();
        let at = cf.position + cf.rotation * Vec3::new(0.0, 0.0, off);
        assert!(
            at.distance(Vec3::new(10.0, 1000.0, 0.0)) < 0.05,
            "{off} {at}"
        );
        if off == 0.0 {
            assert_eq!(velocity(&dom, free), Vec3::ZERO);
        }
    }
}

#[test]
fn a_rigid_pull_off_center_gives_no_spin_of_its_own() {
    for distance in [10.0, 3000.0] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let (free, _, a0, _) = pair(&mut dom);
        let off = CFrame::from_position(Vec3::new(0.0, 0.0, 1.0));
        set(&mut dom, a0, "CFrame", Value::CFrame(off));
        constrain(
            &mut dom,
            "AlignPosition",
            a0,
            None,
            &[
                ("Mode", Value::Enum(0)),
                ("Position", v3(distance, 1000.0, 1.0)),
                ("RigidityEnabled", Value::Bool(true)),
            ],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, FRAME);
        let turning = spin(&dom, free).length();
        assert!(turning < 0.01, "{distance}: {turning}");
    }
}

fn quarter_turn() -> CFrame {
    CFrame {
        position: Vec3::ZERO,
        rotation: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2),
    }
}

/// The angle between two rotations.
pub(super) fn apart(a: Mat3, b: Mat3) -> f32 {
    let between = a.transpose() * b;
    let trace = between.x_axis.x + between.y_axis.y + between.z_axis.z;
    ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos()
}

#[test]
fn align_orientation_turns_its_attachment_as_the_other() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (free, _, a0, a1) = pair(&mut dom);
    set(&mut dom, a1, "CFrame", Value::CFrame(quarter_turn()));
    constrain(&mut dom, "AlignOrientation", a0, Some(a1), &[]);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    let left = apart(rotation(&dom, free), quarter_turn().rotation);
    let expected = std::f32::consts::PI * (-1.0f32).exp();
    assert!((left - expected).abs() < 0.06, "{left}");
    run(&mut physics, &mut dom, 2.0);
    let left = apart(rotation(&dom, free), quarter_turn().rotation);
    assert!(left < 0.01, "{left}");
    // It turns in place.
    assert!(position(&dom, free).distance(Vec3::new(0.0, 1000.0, 0.0)) < 1e-3);
}

#[test]
fn align_orientation_with_one_attachment_turns_to_its_cframe() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (free, _, a0, _) = pair(&mut dom);
    constrain(
        &mut dom,
        "AlignOrientation",
        a0,
        None,
        &[
            ("Mode", Value::Enum(0)),
            ("CFrame", Value::CFrame(quarter_turn())),
            ("MaxAngularVelocity", Value::Float32(0.5)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    // Half a radian a second on the way.
    let turned = apart(rotation(&dom, free), Mat3::IDENTITY);
    assert!((turned - 0.5).abs() < 0.03, "{turned}");
    run(&mut physics, &mut dom, 6.0);
    let left = apart(rotation(&dom, free), quarter_turn().rotation);
    assert!(left < 0.01, "{left}");
}

#[test]
fn align_orientation_turns_the_other_part_only_when_asked() {
    for reaction in [false, true] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let a = cube(&mut dom, 0.0);
        let b = cube(&mut dom, 10.0);
        let a0 = attachment(&mut dom, a, CFrame::IDENTITY);
        let a1 = attachment(&mut dom, b, quarter_turn());
        constrain(
            &mut dom,
            "AlignOrientation",
            a0,
            Some(a1),
            &[("ReactionTorqueEnabled", Value::Bool(reaction))],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.05);
        let (wa, wb) = (spin(&dom, a).y, spin(&dom, b).y);
        assert!(wa > 0.5, "{wa}");
        if reaction {
            assert!((wa + wb).abs() < 1e-3, "{wa} {wb}");
        } else {
            assert_eq!(wb, 0.0);
        }
    }
}

#[test]
fn a_rigid_align_orientation_arrives_at_once() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let (free, _, a0, a1) = pair(&mut dom);
    set(&mut dom, a1, "CFrame", Value::CFrame(quarter_turn()));
    constrain(
        &mut dom,
        "AlignOrientation",
        a0,
        Some(a1),
        &[
            ("RigidityEnabled", Value::Bool(true)),
            ("MaxTorque", Value::Float32(1.0)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, FRAME);
    let left = apart(rotation(&dom, free), quarter_turn().rotation);
    assert!(left < 0.02, "{left}");
}

#[test]
fn linear_velocity_holds_a_velocity() {
    let mut dom = Dom::new();
    let free = cube(&mut dom, 0.0);
    let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "LinearVelocity",
        a0,
        None,
        &[
            ("VectorVelocity", v3(3.0, 0.0, 0.0)),
            ("MaxForce", Value::Float32(1e6)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, FRAME);
    assert!((velocity(&dom, free) - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-3);
    run(&mut physics, &mut dom, 1.0);
    // Along its vector, and not falling.
    let at = position(&dom, free);
    assert!(
        (at - Vec3::new(3.0 + 3.0 / 60.0, 1000.0, 0.0)).length() < 0.02,
        "{at}"
    );
}

#[test]
fn linear_velocity_keeps_to_its_force_unless_limits_are_off() {
    for limited in [true, false] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let free = cube(&mut dom, 0.0);
        let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
        constrain(
            &mut dom,
            "LinearVelocity",
            a0,
            None,
            &[
                ("VectorVelocity", v3(100.0, 0.0, 0.0)),
                ("MaxForce", Value::Float32(56.0)),
                ("ForceLimitsEnabled", Value::Bool(limited)),
            ],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 1.0);
        let v = velocity(&dom, free).x;
        // 56 on 5.6: 10 studs/s² while limited.
        let expected = if limited { 10.0 } else { 100.0 };
        assert!((v - expected).abs() < 0.1, "{limited} {v}");
    }
}

#[test]
fn linear_velocity_along_a_line_leaves_the_rest_alone() {
    let mut dom = Dom::new();
    let free = cube(&mut dom, 0.0);
    let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "LinearVelocity",
        a0,
        None,
        &[
            ("VelocityConstraintMode", Value::Enum(0)),
            ("LineDirection", v3(1.0, 0.0, 0.0)),
            ("LineVelocity", Value::Float32(4.0)),
            ("MaxForce", Value::Float32(1e6)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let v = velocity(&dom, free);
    assert!((v.x - 4.0).abs() < 1e-3, "{v}");
    // It falls as if nothing held it.
    assert!((v.y + 196.2 * 0.5).abs() < 2.0, "{v}");
}

#[test]
fn linear_velocity_in_a_plane_drives_both_tangents() {
    let mut dom = Dom::new();
    let free = cube(&mut dom, 0.0);
    let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "LinearVelocity",
        a0,
        None,
        &[
            ("VelocityConstraintMode", Value::Enum(1)),
            ("PrimaryTangentAxis", v3(1.0, 0.0, 0.0)),
            ("SecondaryTangentAxis", v3(0.0, 0.0, 1.0)),
            (
                "PlaneVelocity",
                Value::Vector2(Vector2(glam::Vec2::new(2.0, -3.0))),
            ),
            ("MaxForce", Value::Float32(1e6)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    let v = velocity(&dom, free);
    assert!((v.x - 2.0).abs() < 1e-3 && (v.z + 3.0).abs() < 1e-3, "{v}");
    assert!(v.y < -90.0, "{v}");
}

#[test]
fn a_line_or_plane_relative_to_an_attachment_takes_the_attachments_own_axes() {
    let modes = [
        (1, Vec3::new(0.0, 20.0, -5.0), Vec3::new(5.0, 20.0, 0.0)),
        (0, Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 0.0, 0.0)),
    ];
    for (mode, own, base) in modes {
        for (relative, wanted) in [(0, own), (1, base)] {
            let mut dom = Dom::new();
            weightless(&mut dom);
            let free = cube(&mut dom, 0.0);
            let a0 = attachment(&mut dom, free, quarter_turn());
            let still = block(&mut dom, Vec3::new(0.0, 50.0, 0.0), true);
            let a1 = attachment(&mut dom, still, CFrame::IDENTITY);
            constrain(
                &mut dom,
                "LinearVelocity",
                a0,
                Some(a1),
                &[
                    ("VelocityConstraintMode", Value::Enum(mode)),
                    ("RelativeTo", Value::Enum(relative)),
                    ("LineDirection", v3(0.0, 0.0, 1.0)),
                    ("LineVelocity", Value::Float32(10.0)),
                    ("PrimaryTangentAxis", v3(0.0, 1.0, 0.0)),
                    ("SecondaryTangentAxis", v3(0.0, 0.0, 1.0)),
                    (
                        "PlaneVelocity",
                        Value::Vector2(Vector2(glam::Vec2::new(5.0, 20.0))),
                    ),
                    ("MaxForce", Value::Float32(1e6)),
                ],
            );
            let mut physics = Physics::new();
            run(&mut physics, &mut dom, FRAME);
            let v = velocity(&dom, free);
            assert!((v - wanted).length() < 1e-3, "{mode} {relative}: {v}");
        }
    }
}

#[test]
fn linear_velocity_relative_to_its_attachment_turns_with_it() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let free = cube(&mut dom, 0.0);
    // The attachment's X is the part's -Z.
    let a0 = attachment(&mut dom, free, quarter_turn());
    constrain(
        &mut dom,
        "LinearVelocity",
        a0,
        None,
        &[
            ("VectorVelocity", v3(5.0, 0.0, 0.0)),
            ("RelativeTo", Value::Enum(0)),
            ("MaxForce", Value::Float32(1e6)),
        ],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, FRAME);
    let v = velocity(&dom, free);
    assert!((v - Vec3::new(0.0, 0.0, -5.0)).length() < 1e-3, "{v}");
}

#[test]
fn an_aligner_at_its_goal_lets_its_body_sleep() {
    let mut dom = Dom::new();
    // The floor's top is at 0.5: the cube rests where its aligner wants it.
    super::floor(&mut dom);
    let free = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
    constrain(
        &mut dom,
        "AlignPosition",
        a0,
        None,
        &[("Mode", Value::Enum(0)), ("Position", v3(0.0, 1.5, 0.0))],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 3.0);
    let body = physics.body_of(free).unwrap();
    assert!(physics.world.bodies[body].is_sleeping());
}

fn first_within(steps: usize, mut near: impl FnMut() -> bool) -> Option<usize> {
    let mut first = None;
    for i in 0..steps {
        match (near(), first) {
            (true, None) => first = Some(i),
            (false, Some(_)) => return None,
            _ => {}
        }
    }
    first
}

#[test]
fn align_position_arrives_sooner_the_more_responsive_and_stays() {
    for limit in [
        vec![("MaxForce", Value::Float32(7000.0))],
        vec![
            ("ForceLimitMode", Value::Enum(1)),
            ("MaxAxesForce", v3(7000.0, 5000.0, 5000.0)),
        ],
    ] {
        let arrives = |responsiveness: f32| {
            let mut dom = Dom::new();
            let cube = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
            let a0 = attachment(&mut dom, cube, CFrame::IDENTITY);
            let mut props = vec![
                ("Mode", Value::Enum(0)),
                ("Position", v3(20.0, 1000.0, 0.0)),
                ("Responsiveness", Value::Float32(responsiveness)),
            ];
            props.extend(limit.iter().cloned());
            constrain(&mut dom, "AlignPosition", a0, None, &props);
            let mut physics = Physics::new();
            first_within(180, || {
                run(&mut physics, &mut dom, 1.0 / 60.0);
                position(&dom, cube).distance(Vec3::new(20.0, 1000.0, 0.0)) < 0.5
            })
        };
        let [slow, usual, fast] = [5.0, 10.0, 200.0].map(arrives);
        assert!(
            slow.is_some() && usual < slow && fast < usual,
            "{slow:?} {usual:?} {fast:?}"
        );
        assert!(fast.is_some(), "{limit:?} overshoots");
    }
}

#[test]
fn align_position_does_not_overshoot_with_a_weak_force() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let cube = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
    let a0 = attachment(&mut dom, cube, CFrame::IDENTITY);
    let props = [
        ("Mode", Value::Enum(0)),
        ("Position", v3(10.0, 1000.0, 0.0)),
        ("MaxForce", Value::Float32(56.0)),
    ];
    constrain(&mut dom, "AlignPosition", a0, None, &props);
    let mut physics = Physics::new();
    let mut most = 0.0f32;
    for _ in 0..240 {
        run(&mut physics, &mut dom, 1.0 / 60.0);
        most = most.max(position(&dom, cube).x);
    }
    assert!((9.98..10.05).contains(&most), "{most}");
}

#[test]
fn align_orientation_arrives_sooner_the_more_responsive_and_stays() {
    let arrives = |responsiveness: f32| {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let cube = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
        let a0 = attachment(&mut dom, cube, CFrame::IDENTITY);
        let goal = CFrame::angles(0.0, 2.0, 0.0);
        let props = [
            ("Mode", Value::Enum(0)),
            ("CFrame", Value::CFrame(goal)),
            ("Responsiveness", Value::Float32(responsiveness)),
            ("MaxTorque", Value::Float32(1500.0)),
        ];
        constrain(&mut dom, "AlignOrientation", a0, None, &props);
        let mut physics = Physics::new();
        first_within(180, || {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            apart(rotation(&dom, cube), goal.rotation) < 0.05
        })
    };
    let [slow, usual, fast] = [5.0, 10.0, 200.0].map(arrives);
    assert!(
        slow.is_some() && usual < slow && fast < usual,
        "{slow:?} {usual:?} {fast:?}"
    );
    assert!(fast.is_some());
}

#[test]
fn primary_axis_only_leaves_the_roll_about_the_primary_axis() {
    let goal = CFrame::angles(0.7, 0.9, 0.0);
    for (only, rolls) in [(false, true), (true, false)] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let free = cube(&mut dom, 0.0);
        let a0 = attachment(&mut dom, free, CFrame::IDENTITY);
        let props = [
            ("Mode", Value::Enum(0)),
            ("CFrame", Value::CFrame(goal)),
            ("RigidityEnabled", Value::Bool(true)),
            ("PrimaryAxisOnly", Value::Bool(only)),
        ];
        constrain(&mut dom, "AlignOrientation", a0, None, &props);
        run(&mut Physics::new(), &mut dom, 0.5);
        let at = rotation(&dom, free);
        assert!((at.x_axis - goal.rotation.x_axis).length() < 0.02, "{at}");
        let up = (at.y_axis - goal.rotation.y_axis).length();
        assert_eq!(up < 0.02, rolls, "{only}: {up}");
    }
}
