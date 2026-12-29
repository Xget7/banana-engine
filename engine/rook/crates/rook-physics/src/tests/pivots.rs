use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use rook_dom::Dom;
use rook_types::{CFrame, Value};

use super::aligners::{attachment, constrain, rotation};
use super::holding::{AT, post};
use super::{part, run, set};
use crate::Physics;

const G: f32 = 196.2;
const MASS: f32 = 0.7;

fn swing(class: &str, friction: f32, seconds: f64) -> Vec<f32> {
    let mut dom = Dom::new();
    let base = post(&mut dom, AT);
    let load = part(&mut dom, AT + Vec3::X, Vec3::ONE, false);
    set(&mut dom, load, "CanCollide", Value::Bool(false));
    let across = CFrame::angles(0.0, FRAC_PI_2, 0.0);
    let a0 = attachment(&mut dom, base, across);
    let a1 = attachment(&mut dom, load, CFrame::from_position(-Vec3::X) * across);
    let joint = constrain(&mut dom, class, a0, Some(a1), &[]);
    if friction > 0.0 {
        let torque = Value::Float32(friction * MASS * G);
        set(&mut dom, joint, "MaxFrictionTorqueXml", torque);
    }
    let mut physics = Physics::new();
    (0..(seconds * 60.0) as u32)
        .map(|_| {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let along = rotation(&dom, load) * Vec3::X;
            (-along.y).atan2(along.x).to_degrees()
        })
        .collect()
}

#[test]
fn a_part_swinging_on_a_pivot_loses_the_speed_it_loses_in_studio() {
    for class in ["BallSocketConstraint", "HingeConstraint"] {
        let angles = swing(class, 0.0, 1.2);
        let turns: Vec<f32> = (angles.windows(3))
            .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
            .map(|w| w[1])
            .collect();
        for (turn, studio) in turns.iter().zip([161.7, 28.6, 144.5, 40.4]) {
            assert!((turn - studio).abs() < 1.5, "{class}: {turns:?}");
        }
        assert!(turns.len() >= 4, "{class}: {turns:?}");
    }
}

#[test]
fn a_ball_socket_with_friction_rests_at_the_angle_studio_gives() {
    for (friction, studio) in [(0.3, 87.8), (0.4, 110.2), (0.6, 93.2), (0.8, 64.4)] {
        let rest = *swing("BallSocketConstraint", friction, 2.0).last().unwrap();
        assert!((rest - studio).abs() < 0.6, "{friction}: {rest}");
    }
}
