use rapier3d::prelude::{Collider, ContactPair, RigidBody, RigidBodyHandle, SolverFlags, Vector};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::Physics;

const SUNK: f32 = 0.05;
const SWEEPS: usize = 512;
const SETTLED: f32 = 1e-5;
const ALONG: f32 = 0.1;
const BY_MASS: f32 = -0.3;

struct Overlap {
    handles: [Option<RigidBodyHandle>; 2],
    weights: [f32; 2],
    normal: Vector,
    dist: f32,
}

struct Sunk {
    sides: [Option<usize>; 2],
    weights: [f32; 2],
    normal: Vector,
    dist: f32,
}

impl Sunk {
    fn directions(&self) -> impl Iterator<Item = (usize, Vector, f32)> {
        let total = self.weights[0] + self.weights[1];
        [-self.normal, self.normal]
            .into_iter()
            .zip(self.sides)
            .zip(self.weights)
            .filter_map(move |((out, side), weight)| Some((side?, out, weight / total)))
    }

    fn excess(&self, moved: &[Vector]) -> f32 {
        let [a, b] = self.sides.map(|s| s.map_or(Vector::ZERO, |s| moved[s]));
        -(self.dist + (b - a).dot(self.normal)) - SUNK
    }
}

fn settle(contacts: &[Sunk], bodies: usize) -> Vec<Vector> {
    let mut moved = vec![Vector::ZERO; bodies];
    let mut least = vec![Vector::ZERO; bodies];
    let mut most = vec![Vector::ZERO; bodies];
    for _ in 0..SWEEPS {
        least.fill(Vector::splat(f32::NEG_INFINITY));
        most.fill(Vector::splat(f32::INFINITY));
        for contact in contacts {
            let excess = contact.excess(&moved);
            for (body, out, share) in contact.directions() {
                let need = out * excess * share;
                for k in 0..3 {
                    if out[k] > ALONG {
                        least[body][k] = least[body][k].max(need[k]);
                    } else if out[k] < -ALONG {
                        most[body][k] = most[body][k].min(need[k]);
                    }
                }
            }
        }
        let mut largest: f32 = 0.0;
        for ((at, low), high) in moved.iter_mut().zip(&least).zip(&most) {
            for k in 0..3 {
                let step = if low[k] <= high[k] {
                    0.0f32.clamp(low[k], high[k])
                } else {
                    (low[k] + high[k]) * 0.5
                };
                at[k] += step;
                largest = largest.max(step.abs());
            }
        }
        if largest < SETTLED {
            break;
        }
    }
    moved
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
        let walkers: FxHashSet<RigidBodyHandle> = self.humanoid_bodies().collect();
        let mut bodies = Vec::new();
        let mut index = FxHashMap::default();
        let mut contacts = Vec::new();
        for pair in self.pairs_of(placed) {
            let Some(overlap) = self.overlap(pair, placed, &walkers) else {
                continue;
            };
            let Overlap {
                handles,
                weights,
                normal,
                dist,
            } = overlap;
            let sides = [0, 1].map(|side| {
                let handle = handles[side].filter(|_| weights[side] > 0.0)?;
                Some(*index.entry(handle).or_insert_with(|| {
                    bodies.push(handle);
                    bodies.len() - 1
                }))
            });
            contacts.push(Sunk {
                sides,
                weights,
                normal,
                dist,
            });
        }
        if !contacts.iter().any(|c| c.dist < -SUNK) {
            return;
        }
        let mut before: FxHashMap<RigidBodyHandle, Vector> = self
            .before_step
            .iter()
            .map(|&(body, linear, _)| (body, linear))
            .collect();
        before.extend(placed);
        for contact in &mut contacts {
            let slept =
                (contact.sides).map(|s| s.is_some_and(|s| !before.contains_key(&bodies[s])));
            if slept[0] != slept[1] {
                let still = usize::from(slept[1]);
                if contact.weights[1 - still] > 0.0 {
                    contact.weights[still] = 0.0;
                }
            }
        }
        let moved = settle(&contacts, bodies.len());
        let fastest = self.world.integration_parameters.max_corrective_velocity();
        let mut up = vec![Vector::ZERO; bodies.len()];
        let mut down = vec![Vector::ZERO; bodies.len()];
        for contact in contacts.iter().filter(|c| c.dist < -SUNK) {
            for (body, out, _) in contact.directions() {
                let handle = bodies[body];
                let was = before.get(&handle).copied().unwrap_or(Vector::ZERO);
                let gained = (self.world.bodies[handle].linvel() - was).dot(out);
                let added = out * gained.clamp(0.0, fastest);
                up[body] = up[body].max(added);
                down[body] = down[body].min(added);
            }
        }
        for (i, handle) in bodies.into_iter().enumerate() {
            let rb = &mut self.world.bodies[handle];
            rb.set_translation(rb.translation() + moved[i], false);
            rb.set_linvel(rb.linvel() - up[i] - down[i], false);
        }
    }

    fn pairs_of<'a>(
        &'a self,
        placed: &'a FxHashMap<RigidBodyHandle, Vector>,
    ) -> impl Iterator<Item = &'a ContactPair> {
        let colliders = placed
            .keys()
            .filter_map(|&body| self.world.bodies.get(body))
            .flat_map(RigidBody::colliders);
        colliders.flat_map(move |&own| {
            let pairs = self.world.narrow_phase.contact_pairs_with(own);
            pairs.filter(move |pair| {
                let first = self.world.colliders.get(pair.collider1);
                let parent = first.and_then(Collider::parent);
                pair.collider1 == own || !parent.is_some_and(|p| placed.contains_key(&p))
            })
        })
    }

    fn overlap(
        &self,
        pair: &ContactPair,
        placed: &FxHashMap<RigidBodyHandle, Vector>,
        walkers: &FxHashSet<RigidBodyHandle>,
    ) -> Option<Overlap> {
        let co1 = self.world.colliders.get(pair.collider1)?;
        let co2 = self.world.colliders.get(pair.collider2)?;
        let handles = [co1.parent(), co2.parent()];
        if handles[0] == handles[1] || !handles.iter().flatten().any(|h| placed.contains_key(h)) {
            return None;
        }
        let plain = |c: &Collider| !c.is_sensor() && c.shape().as_composite_shape().is_none();
        let terrain = [pair.collider1, pair.collider2]
            .iter()
            .any(|&c| self.terrain.material(c).is_some());
        let joints = &self.world.impulse_joints;
        let held = handles
            .iter()
            .flatten()
            .any(|&b| walkers.contains(&b) || joints.attached_joints(b).next().is_some());
        if terrain || held || !plain(co1) || !plain(co2) {
            return None;
        }
        let [r1, r2] = handles.map(|h| h.map(|h| &self.world.bodies[h]));
        let weight = |b: Option<&RigidBody>| {
            b.filter(|b| b.is_dynamic() && b.mass() > 0.0)
                .map_or(0.0, |b| b.mass().powf(BY_MASS))
        };
        let weights = [weight(r1), weight(r2)];
        let awake = |b: Option<&RigidBody>| b.is_some_and(|b| b.is_dynamic() && !b.is_sleeping());
        if weights == [0.0, 0.0] || !(awake(r1) || awake(r2)) {
            return None;
        }
        let at = |body: Option<&RigidBody>, co: &Collider| match (body, co.position_wrt_parent()) {
            (Some(body), Some(local)) => *body.position() * *local,
            _ => *co.position(),
        };
        let (first, second) = (at(r1, co1), at(r2, co2));
        let outward = second.translation - first.translation;
        let (dist, normal) = pair
            .solver_manifolds()
            .iter()
            .filter(|m| {
                m.data
                    .solver_flags
                    .contains(SolverFlags::COMPUTE_RIGID_IMPULSES)
            })
            .flat_map(|m| {
                let normal = m.data.normal;
                m.points.iter().map(move |p| {
                    let dist = (second * p.local_p2 - first * p.local_p1).dot(normal);
                    (dist, normal)
                })
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(_, normal)| normal.dot(outward) >= 0.0)?;
        Some(Overlap {
            handles,
            weights,
            normal,
            dist,
        })
    }
}
