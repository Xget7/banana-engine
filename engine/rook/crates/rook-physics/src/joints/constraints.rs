//! Observed in Studio 0.742 unless marked otherwise. Parts a
//! HingeConstraint, a BallSocketConstraint or a NoCollisionConstraint
//! connects don't collide with each other (release note 392); the other
//! constraints leave them colliding.
//!
//! The joints are stiff but not rigid, as Roblox's are: a part saved
//! overlapping an anchored one gets pushed out a little and the
//! constraint gives, instead of the two fighting (see [`JOINT_SOFTNESS`]).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::Vec3;
use rapier3d::prelude::*;
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use crate::STEP_HZ;
use crate::convert::pose_of;
use crate::joints::aims;
use crate::joints::endpoints;
use crate::joints::power::Range;
use crate::joints::readings::Reads;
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
            | "UniversalConstraint"
            | "PlaneConstraint"
            | "RigidConstraint"
            | "NoCollisionConstraint"
            | "SpringConstraint"
            | "TorsionSpringConstraint"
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

fn constraint_end(
    dom: &Dom,
    constraint: InstanceId,
    att: InstanceId,
) -> Option<(InstanceId, CFrame)> {
    if let Some(end) = attachment(dom, att) {
        return Some(end);
    }
    if dom.class_name(constraint) != "BallSocketConstraint" || dom.class_name(att) != "Attachment" {
        return None;
    }
    let (part, outer) = attachment(dom, dom.parent(att)?)?;
    let inner = dom
        .cframe_property(att, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    Some((part, outer * inner))
}

fn child_attachments(dom: &Dom, id: InstanceId) -> impl Iterator<Item = InstanceId> {
    (dom.children(id).iter().copied()).filter(|&at| dom.class_name(at) == "Attachment")
}

fn part_attachments(dom: &Dom, part: InstanceId) -> impl Iterator<Item = InstanceId> {
    child_attachments(dom, part)
        .flat_map(|at| std::iter::once(at).chain(child_attachments(dom, at)))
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

pub(crate) fn rigid_pair(dom: &Dom, id: InstanceId) -> Option<[InstanceId; 2]> {
    if dom.class_name(id) != "RigidConstraint" {
        return None;
    }
    attachments(dom, id)?;
    let [p0, p1] = endpoints(dom, id);
    Some([p0?, p1?])
}

pub(crate) fn passing_pair(dom: &Dom, id: InstanceId) -> Option<[InstanceId; 2]> {
    match dom.class_name(id) {
        "NoCollisionConstraint" if dom.bool_property(id, "Enabled") == Some(true) => {
            let pair = [
                dom.ref_property(id, "Part0")?,
                dom.ref_property(id, "Part1")?,
            ];
            pair.iter().all(|p| is_part(dom, *p)).then_some(pair)
        }
        "HingeConstraint" | "BallSocketConstraint" | "UniversalConstraint" => {
            let [a0, a1] = attachments(dom, id)?;
            Some([
                constraint_end(dom, id, a0)?.0,
                constraint_end(dom, id, a1)?.0,
            ])
        }
        _ => None,
    }
}

pub fn joined_without_collision(
    dom: &Dom,
    world: InstanceId,
    a: InstanceId,
    b: InstanceId,
) -> bool {
    if a != b
        && crate::assembly::Assembly::of(dom, a).is_some_and(|whole| whole.offset_of(b).is_some())
    {
        return true;
    }
    std::iter::once(a)
        .chain(part_attachments(dom, a))
        .flat_map(|at| dom.referrers(at))
        .any(|&(holder, _)| {
            passing_pair(dom, holder).is_some_and(|pair| pair == [a, b] || pair == [b, a])
                && dom.is_ancestor_of(world, holder)
        })
}

pub(crate) fn ties(dom: &Dom, id: InstanceId) -> bool {
    dom.is_a(id, "Constraint") && dom.class_name(id) != "NoCollisionConstraint"
}

pub(crate) fn joins_automatically(dom: &Dom, id: InstanceId) -> bool {
    let soft_align = dom.class_name(id) == "AlignPosition"
        && dom.enum_item_property(id, "Mode") != Some("OneAttachment")
        && dom.enum_item_property(id, "ForceLimitMode") != Some("PerAxis")
        && dom.bool_property(id, "RigidityEnabled") != Some(true);
    ties(dom, id) && !soft_align
}

pub(crate) fn passes_settings(dom: &Dom, id: InstanceId) -> bool {
    ties(dom, id) && dom.class_name(id) != "AlignPosition"
}

/// The parts that constraints between attachments tie `part` to: the other
/// end of every enabled Constraint that has both attachments and one of
/// them on `part`, whether or not Rook simulates its class. A
/// NoCollisionConstraint ties nothing (measured on Roblox's servers:
/// docs/behavior/physics/ownership.md).
pub(crate) fn tied(
    dom: &Dom,
    part: InstanceId,
    through: fn(&Dom, InstanceId) -> bool,
) -> Vec<InstanceId> {
    let mut out = Vec::new();
    for att in part_attachments(dom, part) {
        for &(holder, _) in dom.referrers(att) {
            if !through(dom, holder) {
                continue;
            }
            if constraint_end(dom, holder, att).is_none() {
                continue;
            }
            let Some(ends) = attachments(dom, holder) else {
                continue;
            };
            for end in ends {
                match constraint_end(dom, holder, end) {
                    Some((other, _)) if other != part && !out.contains(&other) => out.push(other),
                    _ => {}
                }
            }
        }
    }
    out
}

/// The joints a constraint makes, with its frames in each attachment's part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spec {
    pub parts: [InstanceId; 2],
    pub frames: [CFrame; 2],
    pub pieces: Vec<Piece>,
    pub reads: Option<Reads>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Piece {
    /// Turns about the attachments' X axes; limits in radians.
    Hinge {
        limits: Option<Range>,
    },
    BallSocket {
        twist: Option<Range>,
        friction: f32,
    },
    Distance(Range),
    Apart(f32),
    Within {
        end: usize,
        angle: f32,
    },
    /// Slides along Attachment0's X axis, between limits in studs. A
    /// PrismaticConstraint does nothing else; a CylindricalConstraint
    /// turns as well.
    Slide {
        limits: Option<Range>,
        turn: Option<Turn>,
    },
    Plane,
    Universal,
    Bend {
        axis: Vec3,
        range: Range,
    },
}

/// How a CylindricalConstraint turns: about Attachment0's X axis turned
/// `quarters` quarter turns about its Z (InclinationAngle, to the nearest
/// quarter turn: one joint frees only axes of its frame), which is
/// Attachment1's X axis; limits in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Turn {
    quarters: u8,
    limits: Option<Range>,
}

impl Turn {
    fn of(inclination: f32, limits: Option<Range>) -> Self {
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
        frame * CFrame::angles(0.0, 0.0, -f32::from(self.quarters) * FRAC_PI_2)
    }
}

/// `LowerX` and `UpperX` of `id` when `enabled` is set, in order.
fn limits(
    dom: &Dom,
    id: InstanceId,
    [enabled, lower, upper, bounce]: [&str; 4],
    read: impl Fn(f32) -> f32,
) -> Option<Range> {
    dom.bool_property(id, enabled).unwrap_or(false).then(|| {
        let number = |name| dom.float_property(id, name).unwrap_or(0.0);
        let (lower, upper) = (number(lower), number(upper));
        Range::new(
            [lower.min(upper), upper.max(lower)].map(read),
            number(bounce),
        )
    })
}

const TURNS: [&str; 4] = ["LimitsEnabled", "LowerAngle", "UpperAngle", "Restitution"];
const SLIDES: [&str; 4] = ["LimitsEnabled", "LowerLimit", "UpperLimit", "Restitution"];
const CYLINDER_TURNS: [&str; 4] = [
    "AngularLimitsEnabled",
    "LowerAngle",
    "UpperAngle",
    "AngularRestitution",
];
const TWISTS: [&str; 4] = [
    "TwistLimitsEnabled",
    "TwistLowerAngle",
    "TwistUpperAngle",
    "Restitution",
];

impl Spec {
    pub(crate) fn read(dom: &Dom, id: InstanceId) -> Option<Self> {
        let [a0, a1] = attachments(dom, id)?;
        let (p0, f0) = constraint_end(dom, id, a0)?;
        let (p1, f1) = constraint_end(dom, id, a1)?;
        let number = |name| dom.float_property(id, name).unwrap_or(0.0);
        let flag = |name| dom.bool_property(id, name).unwrap_or(false);
        let mut f1 = f1;
        let mut pieces = Vec::new();
        match dom.class_name(id) {
            "HingeConstraint" => pieces.push(Piece::Hinge {
                limits: limits(dom, id, TURNS, f32::to_radians),
            }),
            "PrismaticConstraint" => pieces.push(Piece::Slide {
                limits: limits(dom, id, SLIDES, |x| x),
                turn: None,
            }),
            "CylindricalConstraint" => {
                let turn = Turn::of(
                    number("InclinationAngle"),
                    limits(dom, id, CYLINDER_TURNS, f32::to_radians),
                );
                f1 = turn.untilted(f1);
                pieces.push(Piece::Slide {
                    limits: limits(dom, id, SLIDES, |x| x),
                    turn: Some(turn),
                });
            }
            "BallSocketConstraint" => {
                let limited = flag("LimitsEnabled");
                pieces.push(Piece::BallSocket {
                    twist: limits(dom, id, TWISTS, f32::to_radians).filter(|_| limited),
                    friction: number("MaxFrictionTorqueXml").max(0.0),
                });
                if limited {
                    pieces.extend(cone(Vec3::X, number("UpperAngle"), number("Restitution")));
                }
            }
            "RopeConstraint" => {
                let length = number("Length").max(0.0);
                let reach = if flag("WinchEnabled") {
                    f32::MAX.sqrt()
                } else {
                    length
                };
                pieces.push(Piece::Distance(Range::up_to(reach, number("Restitution"))));
            }
            "RodConstraint" => {
                let length = number("Length").max(0.0);
                pieces.push(Piece::Distance(Range::up_to(length, 0.0)));
                pieces.extend((length > 0.0).then_some(Piece::Apart(length)));
                if flag("LimitsEnabled") {
                    let ends = [(0, number("LimitAngle0")), (1, number("LimitAngle1"))];
                    pieces.extend(
                        ends.map(|(end, angle)| (end, angle.max(0.0).to_radians()))
                            .into_iter()
                            .filter(|(_, angle)| *angle < PI)
                            .map(|(end, angle)| Piece::Within { end, angle }),
                    );
                }
            }
            "SpringConstraint" => {
                if flag("LimitsEnabled") {
                    let least = number("MinLength").max(0.0);
                    let most = number("MaxLength").max(least);
                    pieces.push(Piece::Distance(Range::up_to(most, 0.0)));
                    pieces.extend((least > 0.0).then_some(Piece::Apart(least)));
                }
            }
            "TorsionSpringConstraint" => {
                if flag("LimitsEnabled") {
                    pieces.extend(cone(Vec3::Y, number("MaxAngle"), number("Restitution")));
                }
            }
            "PlaneConstraint" => pieces.push(Piece::Plane),
            "UniversalConstraint" => {
                pieces.push(Piece::Universal);
                if flag("LimitsEnabled") {
                    pieces.extend(cone(Vec3::X, number("MaxAngle"), number("Restitution")));
                }
            }
            _ => return None,
        }
        let reads = match dom.class_name(id) {
            "HingeConstraint" => Some(Reads::Hinge),
            "PrismaticConstraint" => Some(Reads::Slider),
            "CylindricalConstraint" => Some(Reads::Cylinder {
                inclination: number("InclinationAngle"),
            }),
            "RopeConstraint" => Some(Reads::Rope),
            "RodConstraint" => Some(Reads::Rod),
            "SpringConstraint" => Some(Reads::Spring),
            "TorsionSpringConstraint" => Some(Reads::Torsion),
            _ => None,
        };
        Some(Self {
            parts: [p0, p1],
            frames: [f0, f1],
            pieces,
            reads,
        })
    }

    /// The axis of its joint the constraint turns about, when it has an
    /// angle to read and to drive, and whether that angle counts the
    /// other way about it.
    pub(crate) fn turns(&self) -> Option<(JointAxis, f32)> {
        match self.pieces.first()? {
            Piece::Hinge { .. } => Some((JointAxis::AngX, 1.0)),
            Piece::Slide { turn, .. } => turn.map(Turn::axis),
            _ => None,
        }
    }

    pub(crate) fn slides(&self) -> bool {
        matches!(self.pieces.first(), Some(Piece::Slide { .. }))
    }

    /// The constraint's actuators as `id` has them set: about its axis
    /// and along it.
    pub(crate) fn drives(&self, dom: &Dom, id: InstanceId) -> [Option<(JointAxis, Drive)>; 2] {
        let turn = self.turns().map(|(axis, sign)| {
            let drive = if self.slides() {
                cylinder_drive(dom, id, sign)
            } else {
                hinge_constraint_drive(dom, id)
            };
            (axis, drive)
        });
        let slide = if self.slides() {
            Some(slide_drive(dom, id))
        } else {
            winch_drive(dom, id)
        };
        [turn, slide.map(|drive| (JointAxis::LinX, drive))]
    }

    pub(crate) fn ends(&self, offsets: [CFrame; 2]) -> [Pose; 2] {
        [0, 1].map(|i| pose_of(&(offsets[i] * self.frames[i])))
    }

    pub(crate) fn is_stepped(&self) -> bool {
        self.pieces.iter().any(|piece| {
            piece.is_aimed() || (piece.stops().iter().flatten()).any(|(_, r)| r.bounce > 0.0)
        })
    }
}

fn cone(axis: Vec3, degrees: f32, bounce: f32) -> Option<Piece> {
    let max = degrees.to_radians().max(0.0);
    let range = Range::new([-FRAC_PI_2, max], bounce);
    (max < PI).then_some(Piece::Bend { axis, range })
}

impl Piece {
    fn is_aimed(&self) -> bool {
        matches!(
            self,
            Self::Universal | Self::Bend { .. } | Self::Apart(_) | Self::Within { .. }
        )
    }

    pub(crate) fn rubs(&self) -> Option<(JointAxis, Drive)> {
        match *self {
            Self::BallSocket { friction, .. } if friction > 0.0 => Some((
                JointAxis::AngX,
                Drive::Speed {
                    speed: 0.0,
                    max_torque: friction,
                    acceleration: f32::INFINITY,
                },
            )),
            _ => None,
        }
    }

    pub(crate) fn sides(&self) -> [usize; 2] {
        match self {
            Self::Within { end: 1, .. } => [1, 0],
            _ => [0, 1],
        }
    }

    pub(crate) fn stops(&self) -> [Option<(JointAxis, Range)>; 2] {
        let beyond = |least| Range::new([least, Real::MAX], 0.0);
        match *self {
            Self::Hinge { limits } | Self::BallSocket { twist: limits, .. } => {
                [limits.map(|r| (JointAxis::AngX, r)), None]
            }
            Self::Distance(range) => [Some((JointAxis::LinX, range)), None],
            Self::Apart(least) => [Some((JointAxis::LinX, beyond(least))), None],
            Self::Within { .. } => [Some((JointAxis::LinX, beyond(0.0))), None],
            Self::Slide { limits, turn } => [
                limits.map(|r| (JointAxis::LinX, r)),
                turn.and_then(|t| {
                    let (axis, sign) = t.axis();
                    Some((axis, t.limits?.turned(sign)))
                }),
            ],
            Self::Bend { range, .. } => [Some((JointAxis::AngX, range)), None],
            Self::Plane | Self::Universal => [None, None],
        }
    }

    pub(crate) fn joint(&self, ends: [Pose; 2], bodies: [&Pose; 2]) -> GenericJoint {
        let mut b = match *self {
            Self::Hinge { .. } => GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES),
            Self::BallSocket { .. } => {
                GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
            }
            Self::Distance(_) => GenericJointBuilder::new(JointAxesMask::empty())
                .coupled_axes(JointAxesMask::LIN_AXES),
            Self::Slide { turn, .. } => {
                let mut locked = JointAxesMask::LOCKED_PRISMATIC_AXES;
                if let Some(t) = turn {
                    locked.remove(t.axis().0.into());
                }
                GenericJointBuilder::new(locked)
            }
            Self::Plane => GenericJointBuilder::new(JointAxesMask::LIN_X),
            Self::Universal => GenericJointBuilder::new(
                JointAxesMask::LOCKED_SPHERICAL_AXES | JointAxesMask::ANG_X,
            ),
            Self::Bend { .. } | Self::Apart(_) | Self::Within { .. } => {
                GenericJointBuilder::new(JointAxesMask::empty())
            }
        };
        for (axis, range) in self.stops().into_iter().flatten() {
            b = b.limits(axis, range.span);
        }
        if let Self::BallSocket { friction, .. } = *self
            && friction > 0.0
        {
            for axis in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] {
                b = b
                    .motor_velocity(axis, 0.0, MOTOR_DAMPING)
                    .motor_max_force(axis, friction);
            }
        }
        if matches!(self, Self::Hinge { .. }) {
            b.0.bearing_friction = BEARING_FRICTION;
        }
        let [f1, f2] = self.aimed(ends, bodies).unwrap_or(ends);
        b.local_frame1(f1)
            .local_frame2(f2)
            .softness(JOINT_SOFTNESS)
            .build()
    }

    pub(crate) fn aimed(&self, ends: [Pose; 2], bodies: [&Pose; 2]) -> Option<[Pose; 2]> {
        let world = [*bodies[0] * ends[0], *bodies[1] * ends[1]];
        let turned = match *self {
            Self::Universal => aims::square(world),
            Self::Bend { axis, .. } => aims::bend(world, axis),
            Self::Apart(_) => aims::line(world),
            Self::Within { angle, .. } => aims::rim(world, angle),
            _ => return None,
        };
        Some([0, 1].map(|i| {
            Pose::from_parts(
                ends[i].translation,
                (bodies[i].rotation.inverse() * turned[i]).normalize(),
            )
        }))
    }
}

/// How firmly attachment constraints hold. Observed: a block hung by a
/// HingeConstraint from an anchored part, saved overlapping an anchored
/// floor by 1 stud, rests still with the hinge stretched 0.05 studs; a
/// laser's spinner whose union rests on its anchored beam, 1.72 studs.
/// Rapier's rigid default (1 MHz) instead fights the contacts every step
/// until the solver diverges and throws the assembly about. This gives
/// 0.05 studs in the first case (Approximation: Rapier pushes out at a
/// capped speed, so the give doesn't grow with the overlap as Studio's
/// does).
pub(super) const JOINT_SOFTNESS: SpringCoefficients<Real> = SpringCoefficients {
    natural_frequency: 250.0,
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
        acceleration: f32,
    },
    /// Turns toward `target` at up to `speed` rad/s, slowing near it (a
    /// constraint's Servo), or slides toward it the same way.
    Servo {
        target: f32,
        speed: f32,
        max_torque: f32,
        gain: f32,
    },
    Winch {
        length: f32,
        target: f32,
        speed: f32,
        max_force: f32,
        gain: f32,
    },
    /// Holds `angle` (RotateP, which moves its angle in steps).
    Angle {
        angle: f32,
    },
}

/// A servo slows down this close to its target: speed = gain × error
/// (Approximation of the ease-in observed in Studio, which took about
/// 0.1 s to close the last 9 degrees).
pub(crate) const SERVO_GAIN: f32 = 20.0;

pub(super) const BEARING_FRICTION: [f32; 2] = [0.02, 0.03];
const USUAL_RESPONSIVENESS: f32 = 45.0;

fn gain(responsiveness: f32) -> f32 {
    (SERVO_GAIN * responsiveness / USUAL_RESPONSIVENESS).clamp(0.0, STEP_HZ as f32)
}

fn winch_drive(dom: &Dom, id: InstanceId) -> Option<Drive> {
    if dom.class_name(id) != "RopeConstraint" || dom.bool_property(id, "WinchEnabled") != Some(true)
    {
        return None;
    }
    let number = |name| dom.float_property(id, name).unwrap_or(0.0);
    let (speed, max_force) = (number("WinchSpeed"), number("WinchForce"));
    (max_force > 0.0).then(|| Drive::Winch {
        length: number("Length").max(0.0),
        target: number("WinchTarget").max(0.0),
        speed: speed.max(0.0),
        max_force,
        gain: gain(number("WinchResponsiveness")),
    })
}

/// How stiff motor constraints are: Rapier's acceleration-based motor
/// gains, high enough that motors reach their speed or angle within a step
/// or two, as Roblox's do (Approximation).
const MOTOR_DAMPING: f32 = 1.0e4;
const HINGE_MOTOR_DAMPING: f32 = 1.0e5;
const ANGLE_STIFFNESS: f32 = 1.0e6;
const ANGLE_DAMPING: f32 = 1.0e3;

/// HingeConstraint's actuator (`ActuatorType`). Angles are in degrees on
/// the instance.
fn hinge_constraint_drive(dom: &Dom, id: InstanceId) -> Drive {
    let number = |name| dom.float_property(id, name).unwrap_or(0.0);
    match dom.enum_item_property(id, "ActuatorType") {
        Some("Motor") => Drive::Speed {
            speed: dom.float_property(id, "AngularVelocity").unwrap_or(0.0),
            max_torque: dom.float_property(id, "MotorMaxTorque").unwrap_or(0.0),
            acceleration: number("MotorMaxAcceleration"),
        },
        Some("Servo") => Drive::Servo {
            target: dom
                .float_property(id, "TargetAngle")
                .unwrap_or(0.0)
                .to_radians(),
            speed: dom.float_property(id, "AngularSpeed").unwrap_or(0.0).abs(),
            max_torque: dom.float_property(id, "ServoMaxTorque").unwrap_or(0.0),
            gain: gain(number("AngularResponsiveness")),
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
            acceleration: number("MotorMaxAcceleration"),
        },
        Some("Servo") => Drive::Servo {
            target: number("TargetPosition"),
            speed: number("Speed").abs(),
            max_torque: number("ServoMaxForce"),
            gain: gain(number("LinearResponsiveness")),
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
            acceleration: number("MotorMaxAngularAcceleration"),
        },
        Some("Servo") => Drive::Servo {
            target: sign * number("TargetAngle").to_radians(),
            speed: number("AngularSpeed").abs(),
            max_torque: number("ServoMaxTorque"),
            gain: gain(number("AngularResponsiveness")),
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
        Drive::Free | Drive::Winch { .. } => {
            j.set_motor(axis, 0.0, 0.0, 0.0, 0.0);
            j.set_motor_max_force(axis, 0.0);
        }
        Drive::Speed {
            speed, max_torque, ..
        } => {
            let damping = if j.bearing_friction != [0.0; 2] {
                HINGE_MOTOR_DAMPING
            } else {
                MOTOR_DAMPING
            };
            j.set_motor(axis, 0.0, speed, 0.0, damping);
            j.set_motor_max_force(axis, max_torque.max(0.0));
        }
        Drive::Servo {
            target,
            speed,
            max_torque,
            gain,
        } => {
            let apart = target - at;
            let turns = JointAxesMask::ANG_AXES.contains(axis.into());
            let apart = match j.limits(axis) {
                None if turns => nearest_turn(apart),
                Some(_) if turns => nearest_turn(target) - at,
                _ => apart,
            };
            let v = (gain * apart).clamp(-speed, speed);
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
pub(crate) fn revolute_angle(ends: [Pose; 2], axis: JointAxis, at: [Pose; 2]) -> f32 {
    let r1 = at[0].rotation * ends[0].rotation;
    let r2 = at[1].rotation * ends[1].rotation;
    let rel = r1.inverse() * r2;
    let about = if axis == JointAxis::AngY {
        rel.y
    } else {
        rel.x
    };
    let angle = about.clamp(-1.0, 1.0).asin() * 2.0;
    if rel.w < 0.0 { -angle } else { angle }
}

fn nearest_turn(angle: f32) -> f32 {
    if angle.abs() <= PI {
        return angle;
    }
    let turned = (angle + PI).rem_euclid(TAU) - PI;
    if turned.is_finite() { turned } else { 0.0 }
}

/// How far a sliding joint's second frame is along the X axis of its
/// first, in studs.
pub(crate) fn slide_position(ends: [Pose; 2], at: [Pose; 2]) -> f32 {
    let f1 = at[0] * ends[0];
    let f2 = at[1] * ends[1];
    (f1.rotation.inverse() * (f2.translation - f1.translation)).x
}
