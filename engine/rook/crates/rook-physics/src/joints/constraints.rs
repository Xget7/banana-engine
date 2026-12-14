//! Observed in Studio 0.742 unless marked otherwise. Constrained parts keep
//! colliding with each other (Inference: that's what
//! NoCollisionConstraint exists for).
//!
//! The joints are stiff but not rigid, as Roblox's are: a part saved
//! overlapping an anchored one gets pushed out a little and the
//! constraint gives, instead of the two fighting (see [`JOINT_SOFTNESS`]).

use rapier3d::prelude::*;
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use crate::convert::pose_of;
use crate::shape::is_part;

/// Classes this module turns into joints.
pub(crate) fn is_constraint(class: &str) -> bool {
    matches!(
        class,
        "HingeConstraint"
            | "BallSocketConstraint"
            | "RopeConstraint"
            | "RodConstraint"
            | "PrismaticConstraint"
            | "CylindricalConstraint"
    )
}

pub(crate) fn attachment(dom: &Dom, att: InstanceId) -> Option<(InstanceId, CFrame)> {
    if dom.class_name(att) != "Attachment" {
        return None;
    }
    let part = dom.parent(att).filter(|p| is_part(dom, *p))?;
    Some((
        part,
        dom.cframe_property(att, "CFrame")
            .unwrap_or(CFrame::IDENTITY),
    ))
}

/// A constraint's two attachments, if it's enabled and has both.
pub(crate) fn attachments(dom: &Dom, id: InstanceId) -> Option<[InstanceId; 2]> {
    if dom.is_destroyed(id) || !dom.bool_property(id, "Enabled").unwrap_or(true) {
        return None;
    }
    Some([
        dom.ref_property(id, "Attachment0")?,
        dom.ref_property(id, "Attachment1")?,
    ])
}

/// The parts that constraints between attachments tie `part` to: the other
/// end of every enabled Constraint that has both attachments and one of
/// them on `part`, whether or not Rook simulates its class. A
/// NoCollisionConstraint ties nothing (measured on Roblox's servers:
/// docs/behavior/physics/ownership.md).
pub(crate) fn tied(dom: &Dom, part: InstanceId) -> Vec<InstanceId> {
    let mut out = Vec::new();
    for &att in dom.children(part) {
        if dom.class_name(att) != "Attachment" {
            continue;
        }
        for &(holder, _) in dom.referrers(att) {
            if !dom.is_a(holder, "Constraint") || dom.class_name(holder) == "NoCollisionConstraint"
            {
                continue;
            }
            let Some(ends) = attachments(dom, holder) else {
                continue;
            };
            for end in ends {
                match attachment(dom, end) {
                    Some((other, _)) if other != part && !out.contains(&other) => out.push(other),
                    _ => {}
                }
            }
        }
    }
    out
}

/// The joint a constraint makes, with its frames in each attachment's part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spec {
    pub parts: [InstanceId; 2],
    pub frames: [CFrame; 2],
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    /// Turns about the attachments' X axes; limits in radians.
    Hinge {
        limits: Option<[f32; 2]>,
    },
    BallSocket,
    /// The attachments stay between these distances (a rope 0 to Length,
    /// a rod exactly Length).
    Distance {
        min: f32,
        max: f32,
    },
    /// Slides along Attachment0's X axis, between limits in studs. A
    /// PrismaticConstraint does nothing else; a CylindricalConstraint
    /// turns as well.
    Slide {
        limits: Option<[f32; 2]>,
        turn: Option<Turn>,
    },
}

/// How a CylindricalConstraint turns: about Attachment0's X axis turned
/// `quarters` quarter turns about its Z (InclinationAngle, to the nearest
/// quarter turn: one joint frees only axes of its frame), which is
/// Attachment1's X axis; limits in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turn {
    quarters: u8,
    limits: Option<[f32; 2]>,
}

impl Turn {
    fn of(inclination: f32, limits: Option<[f32; 2]>) -> Self {
        Self {
            quarters: (inclination / 90.0).round().rem_euclid(4.0) as u8,
            limits,
        }
    }

    /// The axis of the joint's frame it turns about, and whether the
    /// turn counts the other way about it.
    fn axis(self) -> (JointAxis, f32) {
        let axis = if self.quarters.is_multiple_of(2) {
            JointAxis::AngX
        } else {
            JointAxis::AngY
        };
        (axis, if self.quarters < 2 { 1.0 } else { -1.0 })
    }

    /// Attachment1's frame turned back, so that its X axis lies along the
    /// axis of Attachment0's frame the joint frees.
    fn untilted(self, frame: CFrame) -> CFrame {
        frame
            * CFrame::angles(
                0.0,
                0.0,
                -f32::from(self.quarters) * std::f32::consts::FRAC_PI_2,
            )
    }
}

/// `LowerX` and `UpperX` of `id` when `enabled` is set, in order.
fn limits(dom: &Dom, id: InstanceId, enabled: &str, lower: &str, upper: &str) -> Option<[f32; 2]> {
    dom.bool_property(id, enabled).unwrap_or(false).then(|| {
        let lower = dom.float_property(id, lower).unwrap_or(0.0);
        let upper = dom.float_property(id, upper).unwrap_or(0.0);
        [lower.min(upper), upper.max(lower)]
    })
}

impl Spec {
    pub(crate) fn read(dom: &Dom, id: InstanceId) -> Option<Self> {
        let [a0, a1] = attachments(dom, id)?;
        let (p0, f0) = attachment(dom, a0)?;
        let (p1, f1) = attachment(dom, a1)?;
        let kind = match dom.class_name(id) {
            "HingeConstraint" => Kind::Hinge {
                limits: limits(dom, id, "LimitsEnabled", "LowerAngle", "UpperAngle")
                    .map(|l| l.map(f32::to_radians)),
            },
            "PrismaticConstraint" => Kind::Slide {
                limits: limits(dom, id, "LimitsEnabled", "LowerLimit", "UpperLimit"),
                turn: None,
            },
            "CylindricalConstraint" => Kind::Slide {
                limits: limits(dom, id, "LimitsEnabled", "LowerLimit", "UpperLimit"),
                turn: Some(Turn::of(
                    dom.float_property(id, "InclinationAngle").unwrap_or(0.0),
                    limits(dom, id, "AngularLimitsEnabled", "LowerAngle", "UpperAngle")
                        .map(|l| l.map(f32::to_radians)),
                )),
            },
            "BallSocketConstraint" => Kind::BallSocket,
            "RopeConstraint" => Kind::Distance {
                min: 0.0,
                max: dom.float_property(id, "Length").unwrap_or(0.0).max(0.0),
            },
            "RodConstraint" => {
                let length = dom.float_property(id, "Length").unwrap_or(0.0).max(0.0);
                Kind::Distance {
                    min: length,
                    max: length,
                }
            }
            _ => return None,
        };
        let f1 = match kind {
            Kind::Slide { turn: Some(t), .. } => t.untilted(f1),
            _ => f1,
        };
        Some(Self {
            parts: [p0, p1],
            frames: [f0, f1],
            kind,
        })
    }

    /// The axis of its joint the constraint turns about, when it has an
    /// angle to read and to drive, and whether that angle counts the
    /// other way about it.
    pub(crate) fn turns(&self) -> Option<(JointAxis, f32)> {
        match self.kind {
            Kind::Hinge { .. } => Some((JointAxis::AngX, 1.0)),
            Kind::Slide { turn, .. } => turn.map(Turn::axis),
            _ => None,
        }
    }

    pub(crate) fn slides(&self) -> bool {
        matches!(self.kind, Kind::Slide { .. })
    }

    /// The constraint's actuators as `id` has them set: about its axis
    /// and along it.
    pub(crate) fn drives(&self, dom: &Dom, id: InstanceId) -> [Option<(JointAxis, Drive)>; 2] {
        let turn = self.turns().map(|(axis, sign)| {
            let drive = match self.kind {
                Kind::Hinge { .. } => hinge_constraint_drive(dom, id),
                _ => cylinder_drive(dom, id, sign),
            };
            (axis, drive)
        });
        let slide = self
            .slides()
            .then(|| (JointAxis::LinX, slide_drive(dom, id)));
        [turn, slide]
    }

    /// The Rapier joint, given each part's pose in its body.
    pub(crate) fn joint(&self, offsets: [CFrame; 2]) -> GenericJoint {
        let frame = |i: usize| pose_of(&(offsets[i] * self.frames[i]));
        let mut b = match self.kind {
            Kind::Hinge { limits } => {
                let b = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES);
                match limits {
                    Some(l) => b.limits(JointAxis::AngX, l),
                    None => b,
                }
            }
            Kind::BallSocket => GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES),
            Kind::Distance { min, max } => GenericJointBuilder::new(JointAxesMask::empty())
                .coupled_axes(JointAxesMask::LIN_AXES)
                .limits(JointAxis::LinX, [min, max]),
            Kind::Slide { limits, turn } => {
                let mut locked = JointAxesMask::LOCKED_PRISMATIC_AXES;
                if let Some(t) = turn {
                    locked.remove(t.axis().0.into());
                }
                let mut b = GenericJointBuilder::new(locked);
                if let Some(l) = limits {
                    b = b.limits(JointAxis::LinX, l);
                }
                if let Some((t, l)) = turn.and_then(|t| Some((t, t.limits?))) {
                    let (axis, sign) = t.axis();
                    b = b.limits(axis, if sign < 0.0 { [-l[1], -l[0]] } else { l });
                }
                b
            }
        };
        b = b.local_frame1(frame(0)).local_frame2(frame(1));
        b.softness(JOINT_SOFTNESS).build()
    }
}

/// How firmly attachment constraints hold. Observed: a block hung by a
/// HingeConstraint from an anchored part, saved overlapping an anchored
/// floor by 1 stud, rests still with the hinge stretched 0.05 studs; a
/// laser's spinner whose union rests on its anchored beam, 1.72 studs.
/// Rapier's rigid default (1 MHz) instead fights the contacts every step
/// until the solver diverges and throws the assembly about. This gives
/// 0.07 studs in the first case (Approximation: Rapier pushes out at a
/// capped speed, so the give doesn't grow with the overlap as Studio's
/// does).
const JOINT_SOFTNESS: SpringCoefficients<Real> = SpringCoefficients {
    natural_frequency: 100.0,
    damping_ratio: 10.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drive {
    Free,
    /// Turns at `speed` rad/s (RotateV; a constraint's Motor), or slides
    /// at `speed` studs a second with at most `max_torque` of force.
    Speed {
        speed: f32,
        max_torque: f32,
    },
    /// Turns toward `target` at up to `speed` rad/s, slowing near it (a
    /// constraint's Servo), or slides toward it the same way.
    Servo {
        target: f32,
        speed: f32,
        max_torque: f32,
    },
    /// Holds `angle` (RotateP, which moves its angle in steps).
    Angle {
        angle: f32,
    },
}

/// A servo slows down this close to its target: speed = gain × error
/// (Approximation of the ease-in observed in Studio, which took about
/// 0.1 s to close the last 9 degrees).
const SERVO_GAIN: f32 = 20.0;

/// How stiff motor constraints are: Rapier's acceleration-based motor
/// gains, high enough that motors reach their speed or angle within a step
/// or two, as Roblox's do (Approximation).
const MOTOR_DAMPING: f32 = 1.0e4;
const ANGLE_STIFFNESS: f32 = 1.0e6;
const ANGLE_DAMPING: f32 = 1.0e3;

/// HingeConstraint's actuator (`ActuatorType`). Angles are in degrees on
/// the instance.
fn hinge_constraint_drive(dom: &Dom, id: InstanceId) -> Drive {
    match dom.enum_item_property(id, "ActuatorType") {
        Some("Motor") => Drive::Speed {
            speed: dom.float_property(id, "AngularVelocity").unwrap_or(0.0),
            max_torque: dom.float_property(id, "MotorMaxTorque").unwrap_or(0.0),
        },
        Some("Servo") => Drive::Servo {
            target: dom
                .float_property(id, "TargetAngle")
                .unwrap_or(0.0)
                .to_radians(),
            speed: dom.float_property(id, "AngularSpeed").unwrap_or(0.0).abs(),
            max_torque: dom.float_property(id, "ServoMaxTorque").unwrap_or(0.0),
        },
        _ => Drive::Free,
    }
}

/// A sliding constraint's actuator along its axis (`ActuatorType`), in
/// studs.
fn slide_drive(dom: &Dom, id: InstanceId) -> Drive {
    let number = |name| dom.float_property(id, name).unwrap_or(0.0);
    match dom.enum_item_property(id, "ActuatorType") {
        Some("Motor") => Drive::Speed {
            speed: number("Velocity"),
            max_torque: number("MotorMaxForce"),
        },
        Some("Servo") => Drive::Servo {
            target: number("TargetPosition"),
            speed: number("Speed").abs(),
            max_torque: number("ServoMaxForce"),
        },
        _ => Drive::Free,
    }
}

/// CylindricalConstraint's actuator about its rotation axis
/// (`AngularActuatorType`), which counts the way `sign` says about the
/// joint's. Angles are in degrees on the instance.
fn cylinder_drive(dom: &Dom, id: InstanceId, sign: f32) -> Drive {
    let number = |name| dom.float_property(id, name).unwrap_or(0.0);
    match dom.enum_item_property(id, "AngularActuatorType") {
        Some("Motor") => Drive::Speed {
            speed: sign * number("AngularVelocity"),
            max_torque: number("MotorMaxTorque"),
        },
        Some("Servo") => Drive::Servo {
            target: sign * number("TargetAngle").to_radians(),
            speed: number("AngularSpeed").abs(),
            max_torque: number("ServoMaxTorque"),
        },
        _ => Drive::Free,
    }
}

/// `joint` with its motor on `axis` set for `drive`, given where it is
/// on that axis now (an angle, or studs along it), or `None` when the
/// motor is already set that way.
pub(crate) fn apply_drive(
    joint: &GenericJoint,
    axis: JointAxis,
    drive: Drive,
    at: f32,
) -> Option<GenericJoint> {
    let mut j = *joint;
    match drive {
        Drive::Free => {
            j.set_motor(axis, 0.0, 0.0, 0.0, 0.0);
            j.set_motor_max_force(axis, 0.0);
        }
        Drive::Speed { speed, max_torque } => {
            j.set_motor(axis, 0.0, speed, 0.0, MOTOR_DAMPING);
            j.set_motor_max_force(axis, max_torque.max(0.0));
        }
        Drive::Servo {
            target,
            speed,
            max_torque,
        } => {
            let v = (SERVO_GAIN * (target - at)).clamp(-speed, speed);
            j.set_motor(axis, 0.0, v, 0.0, MOTOR_DAMPING);
            j.set_motor_max_force(axis, max_torque.max(0.0));
        }
        Drive::Angle { angle } => {
            j.set_motor(axis, angle, 0.0, ANGLE_STIFFNESS, ANGLE_DAMPING);
            j.set_motor_max_force(axis, Real::MAX);
        }
    }
    (j.motors != joint.motors || j.motor_axes != joint.motor_axes).then_some(j)
}

/// A joint's angle about the one axis of its frames it turns about
/// (X for a hinge): Part1's turn relative to Part0, positive by the
/// right-hand rule.
pub(crate) fn revolute_angle(
    joint: &GenericJoint,
    axis: JointAxis,
    pose1: &Pose,
    pose2: &Pose,
) -> f32 {
    let r1 = pose1.rotation * joint.local_frame1.rotation;
    let r2 = pose2.rotation * joint.local_frame2.rotation;
    let rel = r1.inverse() * r2;
    let about = if axis == JointAxis::AngY {
        rel.y
    } else {
        rel.x
    };
    let angle = about.clamp(-1.0, 1.0).asin() * 2.0;
    if rel.w < 0.0 { -angle } else { angle }
}

/// How far a sliding joint's second frame is along the X axis of its
/// first, in studs.
pub(crate) fn slide_position(joint: &GenericJoint, pose1: &Pose, pose2: &Pose) -> f32 {
    let f1 = *pose1 * joint.local_frame1;
    let f2 = *pose2 * joint.local_frame2;
    (f1.rotation.inverse() * (f2.translation - f1.translation)).x
}
