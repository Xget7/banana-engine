use rapier3d::prelude::{Collider, RigidBody, RigidBodyHandle, SolverFlags, Vector};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::Physics;

const SUNK: f32 = 0.05;

fn weight_on_contact(body: Option<&RigidBody>) -> f32 {
    body.filter(|b| b.is_dynamic() && b.mass() > 0.0)
        .map_or(0.0, |b| b.mass().recip())
}

fn velocity(body: Option<&RigidBody>) -> Vector {
    body.map_or(Vector::ZERO, RigidBody::linvel)
}

impl Physics {
    pub(crate) fn take_placed(&mut self) -> FxHashMap<RigidBodyHandle, Vector> {
        let bodies = &self.world.bodies;
        self.placed
            .drain()
            .filter_map(|h| Some((h, bodies.get(h)?.linvel())))
            .collect()
    }

    pub(crate) fn part_sunk_bodies(&mut self, placed: &FxHashMap<RigidBodyHandle, Vector>) {
        if placed.is_empty() {
            return;
        }
        let mut walkers: Option<FxHashSet<RigidBodyHandle>> = None;
        let mut moves: Vec<(RigidBodyHandle, Vector, Vector)> = Vec::new();
        let fastest = self.world.integration_parameters.max_corrective_velocity();
        for pair in self.world.narrow_phase.contact_pairs() {
            let sunk = pair.solver_manifolds().iter().any(|m| {
                m.data
                    .solver_flags
                    .contains(SolverFlags::COMPUTE_RIGID_IMPULSES)
                    && m.points.iter().any(|p| p.dist < -SUNK)
            });
            if !sunk {
                continue;
            }
            let (c1, c2) = (pair.collider1, pair.collider2);
            let (Some(co1), Some(co2)) =
                (self.world.colliders.get(c1), self.world.colliders.get(c2))
            else {
                continue;
            };
            let plain = |c: &Collider| !c.is_sensor() && c.shape().as_composite_shape().is_none();
            let terrain =
                self.terrain.material(c1).is_some() || self.terrain.material(c2).is_some();
            if terrain || !plain(co1) || !plain(co2) {
                continue;
            }
            let handles = [co1.parent(), co2.parent()];
            if !handles.iter().flatten().any(|h| placed.contains_key(h)) {
                continue;
            }
            let [r1, r2] = handles.map(|h| h.map(|h| &self.world.bodies[h]));
            let (w1, w2) = (weight_on_contact(r1), weight_on_contact(r2));
            let awake =
                |b: Option<&RigidBody>| b.is_some_and(|b| b.is_dynamic() && !b.is_sleeping());
            if handles[0] == handles[1] || w1 + w2 == 0.0 || !(awake(r1) || awake(r2)) {
                continue;
            }
            let walkers = walkers.get_or_insert_with(|| self.humanoid_bodies().collect());
            let joints = &self.world.impulse_joints;
            if handles
                .iter()
                .flatten()
                .any(|&b| walkers.contains(&b) || joints.attached_joints(b).next().is_some())
            {
                continue;
            }
            let at =
                |body: Option<&RigidBody>, co: &Collider| match (body, co.position_wrt_parent()) {
                    (Some(body), Some(local)) => *body.position() * *local,
                    _ => *co.position(),
                };
            let (first, second) = (at(r1, co1), at(r2, co2));
            let deepest = pair
                .solver_manifolds()
                .iter()
                .flat_map(|m| {
                    let normal = m.data.normal;
                    m.points.iter().map(move |p| {
                        let dist = (second * p.local_p2 - first * p.local_p1).dot(normal);
                        (dist, normal)
                    })
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let outward = second.translation - first.translation;
            let Some((dist, normal)) = deepest.filter(|(_, normal)| normal.dot(outward) >= 0.0)
            else {
                continue;
            };
            let part = normal * (-dist - SUNK).max(0.0) / (w1 + w2);
            let velocity_before = |h: Option<RigidBodyHandle>, now: Option<&RigidBody>| {
                h.and_then(|h| placed.get(&h).copied())
                    .unwrap_or_else(|| velocity(now))
            };
            let parting = (velocity(r2) - velocity(r1)).dot(normal);
            let had =
                (velocity_before(handles[1], r2) - velocity_before(handles[0], r1)).dot(normal);
            let slow = normal * (parting - had.max(0.0)).clamp(0.0, fastest) / (w1 + w2);
            moves.extend(handles[0].map(|b| (b, -part * w1, slow * w1)));
            moves.extend(handles[1].map(|b| (b, part * w2, -slow * w2)));
        }
        for (body, by, slowed) in moves {
            let rb = &mut self.world.bodies[body];
            if rb.is_dynamic() {
                rb.set_translation(rb.translation() + by, false);
                rb.set_linvel(rb.linvel() + slowed, false);
            }
        }
    }
}
