use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::aligners::{attachment, constrain, weightless};
use super::holding::{AT, post, shove};
use super::{block, part, position, run, set};
use crate::{Authority, Physics};

fn joined(
    dom: &mut Dom,
    class: &str,
    away: Vec3,
    turned: CFrame,
    props: &[(&str, Value)],
) -> [InstanceId; 3] {
    weightless(dom);
    let base = post(dom, AT);
    let load = block(dom, AT + away, false);
    set(
        dom,
        load,
        "CFrame",
        Value::CFrame(CFrame::from_position(AT + away) * turned),
    );
    let a0 = attachment(dom, base, CFrame::IDENTITY);
    let a1 = attachment(dom, load, CFrame::IDENTITY);
    [base, load, constrain(dom, class, a0, Some(a1), props)]
}

fn number(dom: &Dom, id: InstanceId, name: &str) -> f32 {
    dom.float_property(id, name).unwrap()
}

fn active(dom: &Dom, id: InstanceId) -> bool {
    dom.bool_property(id, "Active").unwrap()
}

const DISTANCES: [(&str, &str); 3] = [
    ("RopeConstraint", "CurrentDistance"),
    ("RodConstraint", "CurrentDistance"),
    ("SpringConstraint", "CurrentLength"),
];

#[test]
fn ropes_rods_and_springs_read_how_far_apart_their_attachments_are() {
    for (class, name) in DISTANCES {
        let mut dom = Dom::new();
        let slack = [("Length", 9.0), ("Stiffness", 0.0), ("Damping", 0.0)];
        let props: Vec<_> = slack
            .iter()
            .filter(|(n, _)| (class == "SpringConstraint") != (*n == "Length"))
            .map(|(n, v)| (*n, Value::Float32(*v)))
            .collect();
        let [base, load, held] = joined(
            &mut dom,
            class,
            Vec3::new(3.0, 4.0, 0.0),
            CFrame::IDENTITY,
            &props,
        );
        let mut physics = Physics::new();
        let apart = |dom: &Dom| position(dom, load).distance(position(dom, base));
        for _ in 0..3 {
            run(&mut physics, &mut dom, 0.1);
            let read = number(&dom, held, name);
            assert!(
                (read - apart(&dom)).abs() < 1e-3 && read > 1.0,
                "{class}: {read}"
            );
            shove(&mut dom, load, Vec3::X * -4.0, Vec3::ZERO);
        }
    }
}

#[test]
fn a_reading_follows_an_anchored_part_a_script_moves() {
    for (class, name) in DISTANCES {
        let mut dom = Dom::new();
        let [_, load, held] = joined(&mut dom, class, Vec3::X * 3.0, CFrame::IDENTITY, &[]);
        set(&mut dom, load, "Anchored", Value::Bool(true));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        assert!((number(&dom, held, name) - 3.0).abs() < 1e-3, "{class}");
        let moved = CFrame::from_position(AT + Vec3::Y * 7.0);
        set(&mut dom, load, "CFrame", Value::CFrame(moved));
        run(&mut physics, &mut dom, 0.1);
        assert!((number(&dom, held, name) - 7.0).abs() < 1e-3, "{class}");
    }
}

#[test]
fn a_distance_reads_zero_once_an_end_is_destroyed() {
    for (class, name) in DISTANCES {
        let mut dom = Dom::new();
        let [_, load, held] = joined(&mut dom, class, Vec3::X * 3.0, CFrame::IDENTITY, &[]);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        assert!(number(&dom, held, name) > 1.0, "{class}");
        dom.destroy(load).unwrap();
        run(&mut physics, &mut dom, 0.1);
        assert_eq!(number(&dom, held, name), 0.0, "{class}");
    }
}

#[test]
fn a_torsion_spring_reads_its_tilt() {
    let mut dom = Dom::new();
    let limp = [
        ("Stiffness", Value::Float32(0.0)),
        ("Damping", Value::Float32(0.0)),
    ];
    let turned = CFrame::angles(0.0, 0.7, 0.0) * CFrame::angles(0.0, 0.0, FRAC_PI_4);
    let [_, _, held] = joined(
        &mut dom,
        "TorsionSpringConstraint",
        Vec3::X * 4.0,
        turned,
        &limp,
    );
    run(&mut Physics::new(), &mut dom, 0.1);
    let read = number(&dom, held, "CurrentAngle");
    assert!((read - 45.0).abs() < 0.01, "{read}");
}

#[test]
fn a_cylinder_reads_its_rotation_axis_in_the_world() {
    for (inclination, axis) in [
        (0.0, Vec3::X),
        (90.0, Vec3::Y),
        (-90.0, -Vec3::Y),
        (45.0, Vec3::new(1.0, 1.0, 0.0).normalize()),
    ] {
        let mut dom = Dom::new();
        let [base, _, held] = joined(
            &mut dom,
            "CylindricalConstraint",
            Vec3::ZERO,
            CFrame::IDENTITY,
            &[("InclinationAngle", Value::Float32(inclination))],
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.1);
        let read = |dom: &Dom| dom.vector3_property(held, "WorldRotationAxis").unwrap();
        assert!(
            (read(&dom) - axis).length() < 1e-4,
            "{inclination}: {}",
            read(&dom)
        );
        let turned = CFrame::angles(0.0, FRAC_PI_2, 0.0);
        let at = CFrame::from_position(AT) * turned;
        set(&mut dom, base, "CFrame", Value::CFrame(at));
        run(&mut physics, &mut dom, 0.1);
        let axis = turned.rotation * axis;
        assert!(
            (read(&dom) - axis).length() < 1e-4,
            "{inclination}: {}",
            read(&dom)
        );
    }
}

#[test]
fn a_world_that_simulates_neither_part_still_reads() {
    for (class, name) in DISTANCES {
        let mut dom = Dom::new();
        let [_, load, held] = joined(&mut dom, class, Vec3::X * 3.0, CFrame::IDENTITY, &[]);
        let mut physics = Physics::with_authority(Authority::Except(vec![load]));
        run(&mut physics, &mut dom, 0.1);
        assert!((number(&dom, held, name) - 3.0).abs() < 1e-3, "{class}");
    }
}

const ACTS: [&str; 12] = [
    "HingeConstraint",
    "BallSocketConstraint",
    "RopeConstraint",
    "RodConstraint",
    "SpringConstraint",
    "TorsionSpringConstraint",
    "PrismaticConstraint",
    "CylindricalConstraint",
    "UniversalConstraint",
    "PlaneConstraint",
    "RigidConstraint",
    "AlignPosition",
];

#[test]
fn a_constraint_is_active_while_it_is_enabled_and_its_parts_are_in_the_workspace() {
    for class in ACTS {
        let mut dom = Dom::new();
        let [_, load, held] = joined(&mut dom, class, Vec3::X * 3.0, CFrame::IDENTITY, &[]);
        let mut physics = Physics::new();
        let mut now = |dom: &mut Dom| {
            run(&mut physics, dom, 0.05);
            active(dom, held)
        };
        assert!(now(&mut dom), "{class}");
        set(&mut dom, held, "Enabled", Value::Bool(false));
        assert!(!now(&mut dom), "{class} disabled");
        set(&mut dom, held, "Enabled", Value::Bool(true));
        assert!(now(&mut dom), "{class} enabled again");
        let ws = dom.parent(load);
        let away = dom.find_service("ReplicatedStorage");
        dom.set_parent(load, away).unwrap();
        assert!(!now(&mut dom), "{class} without its part");
        dom.set_parent(load, ws).unwrap();
        assert!(now(&mut dom), "{class} with its part again");
        let a1 = dom.ref_property(held, "Attachment1").unwrap();
        dom.destroy(a1).unwrap();
        assert!(!now(&mut dom), "{class} without its attachment");
    }
}

#[test]
fn a_force_through_one_attachment_is_active() {
    for class in ["VectorForce", "Torque", "LinearVelocity", "AngularVelocity"] {
        let mut dom = Dom::new();
        weightless(&mut dom);
        let load = part(&mut dom, AT, Vec3::splat(2.0), false);
        let a0 = attachment(&mut dom, load, CFrame::IDENTITY);
        let held = constrain(&mut dom, class, a0, None, &[("RelativeTo", Value::Enum(2))]);
        run(&mut Physics::new(), &mut dom, 0.05);
        assert!(active(&dom, held), "{class}");
    }
}
