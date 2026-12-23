use glam::Vec3;
use rapier3d::prelude::*;

use crate::joints::constraints::{Drive, apply_drive, slide_position};

const BOUNCES_OVER: f32 = 1.0;

const INSTANT: f32 = 1000.0;
const SLACK: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Range {
    pub span: [f32; 2],
    pub bounce: f32,
}

impl Range {
    pub(crate) fn new(span: [f32; 2], bounce: f32) -> Self {
        Self {
            span,
            bounce: bounce.clamp(0.0, 1.0),
        }
    }

    pub(crate) fn up_to(most: f32, bounce: f32) -> Self {
        Self::new([-Real::MAX, most], bounce)
    }

    pub(crate) fn turned(self, sign: f32) -> Self {
        let [low, high] = self.span;
        let span = if sign < 0.0 {
            [-high, -low]
        } else {
            [low, high]
        };
        Self { span, ..self }
    }

    fn rebound(&self, m: &Motion, h: f32) -> Option<f32> {
        if self.bounce == 0.0 || m.rate.abs() <= BOUNCES_OVER {
            return None;
        }
        let [low, high] = self.span;
        let next = m.at + (m.rate + m.pull * h + BOUNCES_OVER.copysign(m.rate)) * h;
        let reaches = if m.rate > 0.0 {
            next >= high
        } else {
            next <= low
        };
        reaches.then_some(-self.bounce * m.rate)
    }
}

#[derive(Debug, Clone, Copy)]
struct Motion {
    at: f32,
    rate: f32,
    pull: f32,
}

fn accelerates(body: &RigidBody, gravity: Vec3) -> Vec3 {
    if !body.is_dynamic() {
        return Vec3::ZERO;
    }
    gravity * body.gravity_scale() + body.user_force() / body.mass()
}

impl Motion {
    fn of(joint: &GenericJoint, axis: JointAxis, bodies: [&RigidBody; 2], gravity: Vec3) -> Self {
        let [b0, b1] = bodies;
        let f0 = *b0.position() * joint.local_frame1;
        let f1 = *b1.position() * joint.local_frame2;
        if let Some(about) = match axis {
            JointAxis::AngX => Some(Vec3::X),
            JointAxis::AngY => Some(Vec3::Y),
            JointAxis::AngZ => Some(Vec3::Z),
            _ => None,
        } {
            let turn = f0.rotation.inverse() * f1.rotation;
            let half = Vec3::new(turn.x, turn.y, turn.z).dot(about) * turn.w.signum();
            return Self {
                at: 2.0 * half.atan2(turn.w.abs()),
                rate: (b1.angvel() - b0.angvel()).dot(f0.rotation * about),
                pull: 0.0,
            };
        }
        let apart = f1.translation - f0.translation;
        let coupled = joint.coupled_axes.contains(axis.into());
        let (at, along, held) = if coupled {
            let at = apart.length();
            (at, apart / at.max(f32::MIN_POSITIVE), f0.translation)
        } else {
            let ends = [joint.local_frame1, joint.local_frame2];
            let at = slide_position(ends, [*b0.position(), *b1.position()]);
            (at, f0.rotation * Vec3::X, f1.translation)
        };
        let v = b1.velocity_at_point(f1.translation) - b0.velocity_at_point(held);
        Self {
            at,
            rate: v.dot(along),
            pull: (accelerates(b1, gravity) - accelerates(b0, gravity)).dot(along),
        }
    }
}

impl Drive {
    pub(crate) fn is_stepped(&self, h: f32, usual_gain: f32) -> bool {
        match *self {
            Self::Speed {
                speed,
                acceleration,
                ..
            } => acceleration * h < INSTANT.max(2.0 * speed.abs()),
            Self::Servo { gain, .. } => gain != usual_gain,
            Self::Winch { .. } => true,
            Self::Free | Self::Angle { .. } => false,
        }
    }

    fn for_step(self, m: &Motion, h: f32) -> Self {
        match self {
            Self::Speed {
                speed,
                max_torque,
                acceleration,
            } => {
                let gains = acceleration.max(0.0) * h;
                Self::Speed {
                    speed: m.rate + (speed - m.rate).clamp(-gains, gains),
                    max_torque,
                    acceleration,
                }
            }
            Self::Winch {
                length,
                target,
                speed,
                max_force,
                gain,
            } => {
                let room = length - m.at;
                let speed = if room > SLACK {
                    room / h
                } else {
                    (gain * (target - m.at)).clamp(-speed, speed)
                };
                if m.rate + m.pull * h > speed {
                    Self::Speed {
                        speed,
                        max_torque: max_force,
                        acceleration: f32::INFINITY,
                    }
                } else {
                    Self::Free
                }
            }
            other => other,
        }
    }

    fn is_getting_there(&self, m: &Motion) -> bool {
        match *self {
            Self::Speed {
                speed, max_torque, ..
            } => max_torque > 0.0 && (speed - m.rate).abs() > 0.01 * speed.abs().max(0.01),
            _ => false,
        }
    }
}

pub(crate) fn power(
    joint: &mut GenericJoint,
    stops: [Option<(JointAxis, Range)>; 2],
    drives: [Option<(JointAxis, Drive)>; 2],
    bodies: [&RigidBody; 2],
    gravity: Vec3,
    h: f32,
) -> bool {
    let mut wake = false;
    for axis in [JointAxis::LinX, JointAxis::AngX, JointAxis::AngY] {
        let range = stops.iter().flatten().find(|(a, _)| *a == axis);
        let drive = drives.iter().flatten().find(|(a, _)| *a == axis);
        let bounces = range.is_some_and(|(_, r)| r.bounce > 0.0);
        if !bounces && drive.is_none() {
            continue;
        }
        let m = Motion::of(joint, axis, bodies, gravity);
        let drive = drive.map_or(Drive::Free, |(_, d)| *d);
        wake |= drive.is_getting_there(&m);
        let now = match range.and_then(|(_, r)| r.rebound(&m, h)) {
            Some(speed) => Drive::Speed {
                speed,
                max_torque: Real::MAX,
                acceleration: f32::INFINITY,
            },
            None => drive.for_step(&m, h),
        };
        if now == Drive::Free && !joint.motor_axes.contains(axis.into()) {
            continue;
        }
        if let Some(set) = apply_drive(joint, axis, now, m.at) {
            *joint = set;
        }
    }
    wake
}
