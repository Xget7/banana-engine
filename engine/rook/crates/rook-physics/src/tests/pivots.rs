use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use rook_dom::Dom;
use rook_types::{CFrame, Value};

use super::aligners::{attachment, constrain};
use super::holding::{AT, post};
use super::{part, position, run, set};
use crate::Physics;

const G: f32 = 196.2;
const MASS: f32 = 0.7;

fn swing(class: &str, length: f32, friction: f32, seconds: f64) -> Vec<f32> {
    let mut dom = Dom::new();
    let base = post(&mut dom, AT);
    let out = Vec3::X * length;
    let load = part(&mut dom, AT + out, Vec3::ONE, false);
    set(&mut dom, load, "CanCollide", Value::Bool(false));
    let across = CFrame::angles(0.0, FRAC_PI_2, 0.0);
    let a0 = attachment(&mut dom, base, across);
    let line = matches!(class, "RodConstraint" | "RopeConstraint");
    let held = if line { Vec3::ZERO } else { -out };
    let a1 = attachment(&mut dom, load, CFrame::from_position(held) * across);
    let joint = constrain(&mut dom, class, a0, Some(a1), &[]);
    if line {
        set(&mut dom, joint, "Length", Value::Float32(length));
    }
    if friction > 0.0 {
        let torque = Value::Float32(friction * MASS * G);
        set(&mut dom, joint, "MaxFrictionTorqueXml", torque);
    }
    let mut physics = Physics::new();
    (0..(seconds * 60.0) as u32)
        .map(|_| {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let along = position(&dom, load) - AT;
            (-along.y).atan2(along.x).to_degrees()
        })
        .collect()
}

#[test]
fn a_part_swinging_on_a_joint_loses_the_speed_it_loses_in_studio() {
    for (class, length, studio) in [
        ("BallSocketConstraint", 1.0, &[161.7, 28.6, 144.5][..]),
        ("HingeConstraint", 1.0, &[161.7, 28.6, 144.5][..]),
        ("HingeConstraint", 1.8, &[170.5]),
        ("HingeConstraint", 4.0, &[176.1, 7.2, 169.9]),
        ("RodConstraint", 3.0, &[165.7, 23.4, 150.3]),
        ("RopeConstraint", 3.0, &[165.7, 23.4, 150.3]),
    ] {
        let angles = swing(class, length, 0.0, 2.0);
        let turns: Vec<f32> = (angles.windows(3))
            .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
            .map(|w| w[1])
            .collect();
        assert!(turns.len() >= 3, "{class} {length}: {turns:?}");
        for (turn, studio) in turns.iter().zip(studio) {
            assert!((turn - studio).abs() < 1.5, "{class} {length}: {turns:?}");
        }
    }
}

#[test]
fn a_ball_socket_with_friction_rests_at_the_angle_studio_gives() {
    for (friction, studio) in [(0.3, 87.8), (0.4, 110.2), (0.6, 93.2), (0.8, 64.4)] {
        let rest = *swing("BallSocketConstraint", 1.0, friction, 2.0)
            .last()
            .unwrap();
        assert!((rest - studio).abs() < 0.6, "{friction}: {rest}");
    }
}
