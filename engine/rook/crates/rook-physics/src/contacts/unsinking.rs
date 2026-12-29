use rapier3d::prelude::{
    Collider, ColliderHandle, ContactPair, JointAxesMask, Pose, RigidBody, RigidBodyHandle,
    Rotation, SolverFlags, Vector,
};
use rustc_hash::FxHashMap;

use crate::Physics;

const SUNK: f32 = 0.05;
const SWEEPS: usize = 512;
const SETTLED: f32 = 1e-5;
const ALONG: f32 = 0.1;
const BY_MASS: f32 = -0.3;
const KEPT: f32 = 0.01;
const GIVE: f32 = 0.002;
const SWING_STEP: f32 = 1.0 / 64.0;
const SWING_HALVINGS: usize = 16;
const LINEAR: JointAxesMask = JointAxesMask::LIN_X
    .union(JointAxesMask::LIN_Y)
    .union(JointAxesMask::LIN_Z);

pub(crate) type Speeds = FxHashMap<RigidBodyHandle, (Vector, Vector)>;
pub(crate) type Eased = FxHashMap<ColliderHandle, Vec<(ColliderHandle, f32)>>;

struct Overlap {
    colliders: [ColliderHandle; 2],
    handles: [Option<RigidBodyHandle>; 2],
    weights: [f32; 2],
    normal: Vector,
    dist: f32,
}

struct Swing {
    body: RigidBodyHandle,
    colliders: [ColliderHandle; 2],
    out: Vector,
    angle: f32,
    pose: Pose,
}

struct Sunk {
    colliders: [ColliderHandle; 2],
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

fn deepest(pair: &ContactPair, [first, second]: [Pose; 2]) -> Option<(f32, Vector)> {
    pair.solver_manifolds()
        .iter()
        .filter(|m| {
            m.data
                .solver_flags
                .contains(SolverFlags::COMPUTE_RIGID_IMPULSES)
        })
        .flat_map(|m| {
            let normal = m.data.normal;
            let first = first * m.subshape_pos1().copied().unwrap_or_default();
            let second = second * m.subshape_pos2().copied().unwrap_or_default();
            m.points.iter().map(move |p| {
                let dist = (second * p.local_p2 - first * p.local_p1).dot(normal);
                (dist, normal)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

impl Physics {
    pub(crate) fn take_placed(&mut self) -> Speeds {
        let bodies = &self.world.bodies;
        let placed_at = &mut self.placed_at;
        placed_at.clear();
        self.placed
            .drain()
            .filter_map(|h| {
                let body = bodies.get(h)?;
                placed_at.insert(h, *body.position());
                Some((h, (body.linvel(), body.angvel())))
            })
            .collect()
    }

    pub(crate) fn part_sunk_bodies(&mut self, placed: &Speeds) {
        let kicked = std::mem::take(&mut self.kicked);
        if !kicked.is_empty() {
            self.take_back(&kicked, &self.speeds_before());
        }
        if placed.is_empty() {
            return;
        }
        for &body in placed.keys() {
            for collider in self
                .world
                .bodies
                .get(body)
                .into_iter()
                .flat_map(RigidBody::colliders)
            {
                let others = self.eased.get_mut(collider).map(std::mem::take);
                for (other, _) in others.unwrap_or_default() {
                    if let Some(theirs) = self.eased.get_mut(&other) {
                        theirs.retain(|(c, _)| c != collider);
                    }
                }
            }
        }
        self.undo_push(placed);
        self.swing_out(placed);
        let mut bodies = Vec::new();
        let mut index = FxHashMap::default();
        let mut contacts = Vec::new();
        for pair in self.pairs_of(placed) {
            let Some(overlap) = self.overlap(pair, placed) else {
                continue;
            };
            let Overlap {
                colliders,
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
                colliders,
                sides,
                weights,
                normal,
                dist,
            });
        }
        if !contacts.iter().any(|c| c.dist < -KEPT) {
            return;
        }
        let mut before = self.speeds_before();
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
        let mut moved = if contacts.iter().any(|c| c.dist < -SUNK) {
            settle(&contacts, bodies.len())
        } else {
            vec![Vector::ZERO; bodies.len()]
        };
        let eased = self.ease(&contacts, &mut moved);
        let pushed: Vec<(RigidBodyHandle, Vector)> = contacts
            .iter()
            .zip(eased)
            .filter(|(c, eased)| *eased || c.dist < -SUNK)
            .flat_map(|(c, _)| c.directions())
            .map(|(body, out, _)| (bodies[body], out))
            .collect();
        if pushed.is_empty() {
            return;
        }
        for (handle, moved) in bodies.into_iter().zip(moved) {
            let rb = &mut self.world.bodies[handle];
            rb.set_translation(rb.translation() + moved, false);
        }
        self.take_back(&pushed, &before);
        self.kicked.extend(pushed);
    }

    fn swing_out(&mut self, placed: &Speeds) {
        let mut swings: FxHashMap<RigidBodyHandle, Swing> = FxHashMap::default();
        for pair in self.pairs_of(placed) {
            let Some(swing) = self.swing(pair, placed) else {
                continue;
            };
            let furthest = swings.get(&swing.body).map_or(0.0, |known| known.angle);
            if swing.angle > furthest {
                swings.insert(swing.body, swing);
            }
        }
        for (handle, swing) in swings {
            let (linear, angular) = placed[&handle];
            let body = &mut self.world.bodies[handle];
            body.set_position(swing.pose, false);
            body.set_linvel(linear, false);
            body.set_angvel(angular, false);
            self.keep_deep(swing.colliders, SUNK);
            self.kicked.push((handle, swing.out));
        }
    }

    fn swing(&self, pair: &ContactPair, placed: &Speeds) -> Option<Swing> {
        let handles = [pair.collider1, pair.collider2];
        let colliders = [
            self.world.colliders.get(handles[0])?,
            self.world.colliders.get(handles[1])?,
        ];
        if !self.may_part(handles, colliders) {
            return None;
        }
        let dynamic = |c: &Collider| {
            c.parent()
                .filter(|&b| self.world.bodies[b].is_dynamic() && self.world.bodies[b].mass() > 0.0)
        };
        let (own, body) = match colliders.map(dynamic) {
            [Some(body), None] => (0, body),
            [None, Some(body)] => (1, body),
            _ => return None,
        };
        placed.get(&body)?;
        let was = *self.placed_at.get(&body)?;
        let pivot = self.pivot_of(body, was)?;
        let poses = colliders.map(|c| match c.position_wrt_parent() {
            Some(local) if c.parent() == Some(body) => was * *local,
            _ => *c.position(),
        });
        let (_, normal) = deepest(pair, poses)?;
        let out = if own == 0 { -normal } else { normal };
        let [mine, wall] = [own, 1 - own].map(|i| colliders[i].shape().as_support_map());
        let (mine, wall) = (mine?, wall?);
        let face = wall.support_point(&poses[1 - own], out).dot(out);
        let local = colliders[own].position_wrt_parent().copied()?;
        let rb = &self.world.bodies[body];
        let arm = was * rb.mass_properties().local_mprops.local_com - pivot;
        let axis = arm.cross(out).try_normalize()?;
        let turned = |angle: f32| {
            let turn = Rotation::from_axis_angle(axis, angle);
            Pose::from_parts(
                pivot + turn * (was.translation - pivot),
                turn * was.rotation,
            )
        };
        let too_deep = |angle: f32| {
            let corner = mine.support_point(&(turned(angle) * local), -out);
            corner.dot(out) - face < -SUNK
        };
        if !too_deep(0.0) {
            return None;
        }
        let most = (std::f32::consts::FRAC_PI_2 / SWING_STEP) as usize;
        let clear = (1..=most)
            .map(|step| step as f32 * SWING_STEP)
            .find(|&angle| !too_deep(angle))?;
        let (mut low, mut angle) = (clear - SWING_STEP, clear);
        for _ in 0..SWING_HALVINGS {
            let middle = (low + angle) * 0.5;
            if too_deep(middle) {
                low = middle;
            } else {
                angle = middle;
            }
        }
        Some(Swing {
            body,
            colliders: handles,
            out,
            angle,
            pose: turned(angle),
        })
    }

    fn pivot_of(&self, body: RigidBodyHandle, at: Pose) -> Option<Vector> {
        let mut joints = self.world.impulse_joints.attached_joints(body);
        let (first, second, _, joint) = joints.next()?;
        if joints.next().is_some()
            || joint.data.locked_axes != LINEAR
            || !joint.data.limit_axes.is_empty()
        {
            return None;
        }
        let (other, own, theirs) = if first == body {
            (second, joint.data.local_frame1, joint.data.local_frame2)
        } else {
            (first, joint.data.local_frame2, joint.data.local_frame1)
        };
        let holder = &self.world.bodies[other];
        let pivot = (*holder.position() * theirs).translation;
        let met = (at * own).translation;
        (!holder.is_dynamic() && met.distance(pivot) < KEPT).then_some(pivot)
    }

    fn may_part(&self, handles: [ColliderHandle; 2], colliders: [&Collider; 2]) -> bool {
        (handles.iter()).all(|&c| self.terrain.material(c).is_none())
            && colliders.iter().all(|c| !c.is_sensor())
    }

    fn undo_push(&mut self, placed: &Speeds) {
        let mut pushed: FxHashMap<RigidBodyHandle, Vector> = FxHashMap::default();
        for pair in self.pairs_of(placed) {
            let Some(overlap) = self.overlap(pair, placed) else {
                continue;
            };
            if overlap.dist >= -SUNK - KEPT {
                continue;
            }
            let outs = [-overlap.normal, overlap.normal];
            for (handle, out) in overlap.handles.into_iter().zip(outs) {
                let Some((handle, was)) = handle.and_then(|h| Some((h, self.placed_at.get(&h)?)))
                else {
                    continue;
                };
                let moved = self.world.bodies[handle].translation() - was.translation;
                let by = out * moved.dot(out).max(0.0);
                let largest = pushed.entry(handle).or_default();
                if by.length_squared() > largest.length_squared() {
                    *largest = by;
                }
            }
        }
        for (handle, by) in pushed {
            let turned = self.placed_at[&handle].rotation;
            let body = &mut self.world.bodies[handle];
            body.set_translation(body.translation() - by, false);
            body.set_rotation(turned, false);
        }
    }

    fn speeds_before(&self) -> Speeds {
        self.before_step
            .iter()
            .map(|&(body, linear, angular)| (body, (linear, angular)))
            .collect()
    }

    fn take_back(&mut self, pushed: &[(RigidBodyHandle, Vector)], before: &Speeds) {
        let fastest = self.world.integration_parameters.max_corrective_velocity();
        let mut added: FxHashMap<RigidBodyHandle, [Vector; 2]> = FxHashMap::default();
        for &(handle, out) in pushed {
            let Some(rb) = self.world.bodies.get(handle) else {
                continue;
            };
            let (was, _) = before.get(&handle).copied().unwrap_or_default();
            let along = out * (rb.linvel() - was).dot(out).clamp(0.0, fastest);
            let [up, down] = added.entry(handle).or_default();
            *up = up.max(along);
            *down = down.min(along);
        }
        for (handle, [up, down]) in added {
            let rb = &mut self.world.bodies[handle];
            rb.set_linvel(rb.linvel() - up - down, false);
            rb.set_angvel(before.get(&handle).map_or(Vector::ZERO, |b| b.1), false);
        }
    }

    fn ease(&mut self, contacts: &[Sunk], moved: &mut [Vector]) -> Vec<bool> {
        let mut eased = vec![false; contacts.len()];
        let mut given = vec![Vector::ZERO; moved.len()];
        for (i, contact) in contacts.iter().enumerate() {
            let left = (contact.excess(moved) + SUNK).min(SUNK);
            if left <= KEPT {
                continue;
            }
            eased[i] = true;
            let deeper = (left + GIVE).min(SUNK);
            let sink = (deeper - left) * contact.normal.y.abs();
            for (body, out, share) in contact.directions() {
                let by = -out * sink * share;
                if by.length_squared() > given[body].length_squared() {
                    given[body] = by;
                }
            }
            self.keep_deep(contact.colliders, deeper);
        }
        for (at, by) in moved.iter_mut().zip(given) {
            *at += by;
        }
        eased
    }

    pub(crate) fn keep_deep(&mut self, [a, b]: [ColliderHandle; 2], depth: f32) {
        for (own, other) in [(a, b), (b, a)] {
            let pairs = self.eased.entry(own).or_default();
            match pairs.iter_mut().find(|(c, _)| *c == other) {
                Some((_, known)) => *known = known.max(depth),
                None => pairs.push((other, depth)),
            }
            self.set_hooks(own);
        }
    }

    pub(crate) fn release_parted(&mut self) {
        if self.eased.is_empty() {
            return;
        }
        let narrow = &self.world.narrow_phase;
        let mut freed = Vec::new();
        self.eased.retain(|&own, pairs| {
            pairs.retain(|&(other, _)| {
                narrow.contact_pair(own, other).is_some_and(|pair| {
                    let mut points = pair.manifolds().iter().flat_map(|m| &m.points);
                    points.any(|p| p.dist < 0.0)
                })
            });
            if pairs.is_empty() {
                freed.push(own);
            }
            !pairs.is_empty()
        });
        for collider in freed {
            let parent = self
                .world
                .colliders
                .get(collider)
                .and_then(Collider::parent);
            if let Some(body) = parent.filter(|&b| self.world.bodies[b].is_dynamic()) {
                self.landed.push(body);
                self.set_hooks(collider);
            }
        }
    }

    fn pairs_of<'a>(&'a self, placed: &'a Speeds) -> impl Iterator<Item = &'a ContactPair> {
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

    fn held_along(&self, body: RigidBodyHandle, way: Vector) -> bool {
        let linear = [
            (JointAxesMask::LIN_X, Vector::X),
            (JointAxesMask::LIN_Y, Vector::Y),
            (JointAxesMask::LIN_Z, Vector::Z),
        ];
        let joints = &self.world.impulse_joints;
        joints.attached_joints(body).any(|(first, _, _, joint)| {
            let turned =
                self.world.bodies[first].position().rotation * joint.data.local_frame1.rotation;
            linear.iter().any(|&(axis, along)| {
                joint.data.locked_axes.contains(axis) && (turned * along).dot(way).abs() > ALONG
            })
        })
    }

    fn across_the_plane(
        &self,
        (a, b): (RigidBodyHandle, RigidBodyHandle),
        [(co1, first), (co2, second)]: [(&Collider, Pose); 2],
        outward: Vector,
    ) -> Option<(f32, Vector)> {
        let (_, joint) = self
            .world
            .impulse_joints
            .joints_between(a, b)
            .find(|(_, joint)| joint.data.locked_axes & LINEAR == JointAxesMask::LIN_X)?;
        let turned =
            self.world.bodies[joint.body1()].position().rotation * joint.data.local_frame1.rotation;
        let [one, two] = [co1, co2].map(|c| c.shape().as_support_map());
        let (one, two) = (one?, two?);
        [Vector::Y, Vector::Z]
            .into_iter()
            .map(|axis| {
                let way = turned * axis * if joint.body1() == a { 1.0 } else { -1.0 };
                let way = if way.dot(outward) < -SETTLED {
                    -way
                } else {
                    way
                };
                let reach = one.support_point(&first, way).dot(way);
                let start = two.support_point(&second, -way).dot(way);
                (start - reach, way)
            })
            .min_by(|a, b| b.0.total_cmp(&a.0))
    }

    fn overlap(&self, pair: &ContactPair, placed: &Speeds) -> Option<Overlap> {
        let co1 = self.world.colliders.get(pair.collider1)?;
        let co2 = self.world.colliders.get(pair.collider2)?;
        let handles = [co1.parent(), co2.parent()];
        if handles[0] == handles[1] || !handles.iter().flatten().any(|h| placed.contains_key(h)) {
            return None;
        }
        if !self.may_part([pair.collider1, pair.collider2], [co1, co2]) {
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
        let (dist, normal) =
            deepest(pair, [first, second]).filter(|(_, normal)| normal.dot(outward) >= 0.0)?;
        let (dist, normal) = if handles
            .iter()
            .flatten()
            .any(|&b| self.held_along(b, normal))
        {
            let free = weights.iter().all(|&w| w > 0.0);
            let shapes = [(co1, first), (co2, second)];
            handles[0]
                .zip(handles[1])
                .filter(|_| free)
                .and_then(|ends| self.across_the_plane(ends, shapes, outward))?
        } else {
            (dist, normal)
        };
        Some(Overlap {
            colliders: [pair.collider1, pair.collider2],
            handles,
            weights,
            normal,
            dist,
        })
    }
}
