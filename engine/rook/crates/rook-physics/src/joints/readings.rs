use glam::Vec3;
use rapier3d::prelude::*;
use rook_dom::{Dom, InstanceId};
use rook_reflection::PropertyId;
use rook_types::{CFrame, Value, Vector3};

use crate::convert::pose_of;
use crate::joints::constraints::{Spec, revolute_angle, slide_position};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reads {
    Hinge,
    Slider,
    Cylinder { inclination: f32 },
    Rope,
    Rod,
    Spring,
    Torsion,
}

#[derive(Debug)]
pub(crate) struct Reading {
    pub(crate) parts: [InstanceId; 2],
    reads: Reads,
    turns: Option<(JointAxis, f32)>,
    frames: [CFrame; 2],
    bodies: [RigidBodyHandle; 2],
    ends: [Pose; 2],
    read_at: Option<[Pose; 2]>,
}

impl Reading {
    pub(crate) fn of(spec: &Spec, held: [(RigidBodyHandle, CFrame); 2]) -> Option<Self> {
        let mut reading = Self {
            parts: spec.parts,
            reads: spec.reads?,
            turns: spec.turns(),
            frames: spec.frames,
            bodies: held.map(|(body, _)| body),
            ends: [Pose::IDENTITY; 2],
            read_at: None,
        };
        reading.place(held);
        Some(reading)
    }

    pub(crate) fn place(&mut self, held: [(RigidBodyHandle, CFrame); 2]) {
        self.bodies = held.map(|(body, _)| body);
        self.ends = [0, 1].map(|i| pose_of(&(held[i].1 * self.frames[i])));
        self.read_at = None;
    }

    pub(crate) fn clear(&self, dom: &mut Dom, props: &Readable, id: InstanceId) {
        let property = match self.reads {
            Reads::Rope => props.rope_distance,
            Reads::Rod => props.rod_distance,
            Reads::Spring => props.spring_length,
            _ => return,
        };
        rook_dom::ignore_stale(dom.set_property(id, property, Value::Float32(0.0)));
    }

    pub(crate) fn write(
        &mut self,
        dom: &mut Dom,
        props: &Readable,
        id: InstanceId,
        bodies: &RigidBodySet,
    ) {
        let [Some(b0), Some(b1)] = self.bodies.map(|b| bodies.get(b)) else {
            return;
        };
        let at = [*b0.position(), *b1.position()];
        if self.read_at == Some(at) {
            return;
        }
        self.read_at = Some(at);
        let mut set = |property, value| {
            rook_dom::ignore_stale(dom.set_property(id, property, value));
        };
        if let Some((axis, sign)) = self.turns {
            let property = if self.reads == Reads::Hinge {
                props.hinge_angle
            } else {
                props.cylinder_angle
            };
            let angle = sign * revolute_angle(self.ends, axis, at);
            set(property, Value::Float32(angle.to_degrees()));
        }
        let [f0, f1] = [at[0] * self.ends[0], at[1] * self.ends[1]];
        let apart = || Value::Float32((f1.translation - f0.translation).length());
        match self.reads {
            Reads::Hinge => {}
            Reads::Slider => set(
                props.slide_position,
                Value::Float32(slide_position(self.ends, at)),
            ),
            Reads::Cylinder { inclination } => {
                set(
                    props.slide_position,
                    Value::Float32(slide_position(self.ends, at)),
                );
                let (sin, cos) = inclination.to_radians().sin_cos();
                let axis = f0.rotation * Vec3::new(cos, sin, 0.0);
                set(props.cylinder_axis, Value::Vector3(Vector3(axis)));
            }
            Reads::Rope => set(props.rope_distance, apart()),
            Reads::Rod => set(props.rod_distance, apart()),
            Reads::Spring => set(props.spring_length, apart()),
            Reads::Torsion => {
                let tilt = (f0.rotation * Vec3::Y).angle_between(f1.rotation * Vec3::Y);
                set(props.torsion_angle, Value::Float32(tilt.to_degrees()));
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Readable {
    hinge_angle: PropertyId,
    cylinder_angle: PropertyId,
    slide_position: PropertyId,
    cylinder_axis: PropertyId,
    rope_distance: PropertyId,
    rod_distance: PropertyId,
    spring_length: PropertyId,
    torsion_angle: PropertyId,
    pub(crate) active: PropertyId,
}

impl Readable {
    pub(crate) fn resolve(dom: &Dom) -> Option<Self> {
        let db = dom.database();
        let p = |class, name: &str| {
            let class = db.class_by_name(class)?.id;
            db.find_canonical_property(class, name).map(|p| p.id)
        };
        Some(Self {
            hinge_angle: p("HingeConstraint", "CurrentAngle")?,
            cylinder_angle: p("CylindricalConstraint", "CurrentAngle")?,
            slide_position: p("SlidingBallConstraint", "CurrentPosition")?,
            cylinder_axis: p("CylindricalConstraint", "WorldRotationAxis")?,
            rope_distance: p("RopeConstraint", "CurrentDistance")?,
            rod_distance: p("RodConstraint", "CurrentDistance")?,
            spring_length: p("SpringConstraint", "CurrentLength")?,
            torsion_angle: p("TorsionSpringConstraint", "CurrentAngle")?,
            active: p("Constraint", "Active")?,
        })
    }
}
