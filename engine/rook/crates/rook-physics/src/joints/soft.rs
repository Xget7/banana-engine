use rapier3d::prelude::*;
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

use crate::convert::pose_of;
use crate::joints::{held_by, posed_frame};

const CLOSES_PER_SIXTIETH: f32 = 0.75;
const DAMPING: f32 = 1.0e6;

pub(crate) fn joint(dom: &Dom, id: InstanceId, offsets: [CFrame; 2], h: f32) -> GenericJoint {
    let [f0, f1] = held_by(dom, id).map(|held| held.map_or(CFrame::IDENTITY, |(_, f)| f));
    let gain = (1.0 - (1.0 - CLOSES_PER_SIXTIETH).powf(h * 60.0)) / h;
    let stiffness = gain * DAMPING / (1.0 - gain * h);
    let limit = |name| dom.float_property(id, name).unwrap_or(10000.0).max(0.0);
    let (force, torque) = (limit("MaxForce"), limit("MaxTorque"));
    let mut joint = GenericJointBuilder::new(JointAxesMask::empty())
        .local_frame1(pose_of(&(offsets[0] * f0 * posed_frame(dom, id))))
        .local_frame2(pose_of(&(offsets[1] * f1)));
    for (axis, most) in [
        (JointAxis::LinX, force),
        (JointAxis::LinY, force),
        (JointAxis::LinZ, force),
        (JointAxis::AngX, torque),
        (JointAxis::AngY, torque),
        (JointAxis::AngZ, torque),
    ] {
        joint = joint
            .motor_position(axis, 0.0, stiffness, DAMPING)
            .motor_max_force(axis, most);
    }
    joint.build()
}
