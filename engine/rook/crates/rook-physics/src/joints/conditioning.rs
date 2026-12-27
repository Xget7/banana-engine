use crate::*;

const MAX_EXTRA_PASSES: usize = 7;
const RESIDUAL: f32 = 0.1;

fn locks_rotation(joint: &ImpulseJoint) -> bool {
    joint.data.contacts_enabled()
        && (joint.data.locked_axes & JointAxesMask::ANG_AXES)
            .bits()
            .count_ones()
            >= 2
}

fn extra_passes(world: &PhysicsWorld, body: RigidBodyHandle) -> usize {
    let center = world.bodies[body]
        .mass_properties()
        .local_mprops
        .inv_principal_inertia
        .max_element();
    if center <= 0.0 {
        return 0;
    }
    let mut largest = 0.0_f32;
    let mut second = 0.0_f32;
    for (a, b, _, joint) in world.impulse_joints.attached_joints(body) {
        if !locks_rotation(joint) {
            continue;
        }
        let other = &world.bodies[if a == body { b } else { a }];
        let end = if other.is_dynamic() {
            other
                .mass_properties()
                .local_mprops
                .inv_principal_inertia
                .min_element()
        } else {
            0.0
        };
        let share = center / (center + end);
        second = second.max(largest.min(share));
        largest = largest.max(share);
    }
    let contraction = largest * second;
    let mut residual = contraction;
    for extra in 0..MAX_EXTRA_PASSES {
        if residual <= RESIDUAL {
            return extra;
        }
        residual *= contraction;
    }
    MAX_EXTRA_PASSES
}

impl Physics {
    pub(crate) fn condition_joint_chains(&mut self) {
        for body in self.changed_links.drain() {
            let Some(rb) = self.world.bodies.get(body).filter(|b| b.is_dynamic()) else {
                continue;
            };
            let extra = extra_passes(&self.world, body);
            if extra == 0 && rb.additional_pgs_iterations() == 0 {
                continue;
            }
            self.world.bodies[body].set_additional_pgs_iterations(extra);
            self.world
                .impulse_joints
                .map_attached_joints_mut(body, |a, b, _, joint| {
                    if !locks_rotation(joint) {
                        return;
                    }
                    let other = if a == body { b } else { a };
                    let coupled =
                        extra > 0 || self.world.bodies[other].additional_pgs_iterations() > 0;
                    joint.data.softness = if coupled {
                        SpringCoefficients::new(5_000.0, 1.0)
                    } else {
                        constraints::JOINT_SOFTNESS
                    };
                });
        }
    }
}
