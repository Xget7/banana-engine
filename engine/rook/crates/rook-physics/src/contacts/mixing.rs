use super::*;
use rapier3d::geometry::NEW_CONTACT_BIT;

/// A collider's friction, elasticity and their weights, packed into its
/// `user_data` for [`Mixer`].
pub(crate) fn pack(p: &Properties) -> u128 {
    let bits = [
        p.friction,
        p.friction_weight,
        p.elasticity,
        p.elasticity_weight,
    ];
    bits.iter()
        .enumerate()
        .fold(0, |acc, (i, f)| acc | (u128::from(f.to_bits()) << (32 * i)))
}

fn unpack(data: u128) -> [f32; 4] {
    std::array::from_fn(|i| f32::from_bits((data >> (32 * i)) as u32))
}

pub(crate) fn friction(collider_data: u128) -> [f32; 2] {
    let [friction, weight, ..] = unpack(collider_data);
    [friction, weight]
}

/// An anchored body's `user_data`: its surface velocity, for conveyors.
pub(crate) fn pack_velocity(v: Vector) -> u128 {
    [v.x, v.y, v.z]
        .iter()
        .enumerate()
        .fold(0, |acc, (i, f)| acc | (u128::from(f.to_bits()) << (32 * i)))
}

/// Whether a collider needs [`Mixer`]: its weights aren't Rapier's plain
/// average (both 1), or its anchored body carries what touches it. Pairs
/// without it get the same friction and elasticity from Rapier's Average
/// rule, and Rapier can reuse their contacts while they barely move, which
/// it never does for a pair with a hook (half the narrow phase on 60k-part
/// places).
pub(crate) fn hooks_for(collider_data: u128, body_data: u128) -> ActiveHooks {
    let [_, fw, _, ew] = unpack(collider_data);
    if fw != 1.0 || ew != 1.0 || body_data != 0 {
        ActiveHooks::MODIFY_SOLVER_CONTACTS
    } else {
        ActiveHooks::empty()
    }
}

/// The surface velocity [`pack_velocity`] stored.
pub(crate) fn unpack_velocity(data: u128) -> Vector {
    let [x, y, z, _] = unpack(data);
    Vector::new(x, y, z)
}

fn surface_velocity(context: &ContactModificationContext, body: Option<RigidBodyHandle>) -> Vector {
    body.and_then(|b| context.bodies.get(b))
        .map_or(Vector::ZERO, |rb| unpack_velocity(rb.user_data))
}

/// Merge the points of a contact that has only just begun into one at their
/// middle, for its first step. Rapier bounces each point in turn, once, so
/// the first ones turn the body and the last ones can't undo it: a box
/// landing flat from 2 studs ended on its side, where Studio's stays within
/// 2 degrees (docs/behavior/physics/landing.md).
fn land_as_one(contacts: &mut Vec<SolverContact>) {
    if contacts
        .iter()
        .all(|c| c.contact_id[0] & NEW_CONTACT_BIT != 0)
    {
        as_one(contacts);
    }
}

fn centered_load(context: &ContactModificationContext) -> bool {
    let Some(m) = context.rigid() else {
        return false;
    };
    let contacts = &m.solver_contacts;
    if m.normal.abs() != Vector::Y || contacts.len() < 2 {
        return false;
    }
    let center = contacts.iter().map(|c| c.anchor1).sum::<Vector>() / contacts.len() as f32;
    [context.rigid_body1, context.rigid_body2]
        .into_iter()
        .all(|body| {
            body.is_some_and(|b| {
                let rb = &context.bodies[b];
                rb.is_dynamic()
                    && rb.angvel() == Vector::ZERO
                    && (center - rb.center_of_mass()).cross(Vector::Y) == Vector::ZERO
            })
        })
}

fn as_one(contacts: &mut Vec<SolverContact>) {
    let count = contacts.len();
    if count < 2 {
        return;
    }
    let mut one = contacts[0];
    let share = 1.0 / count as f32;
    one.anchor1 = contacts.iter().map(|c| c.anchor1).sum::<Vector>() * share;
    one.anchor2 = contacts.iter().map(|c| c.anchor2).sum::<Vector>() * share;
    one.dist = contacts.iter().map(|c| c.dist).fold(f32::MAX, f32::min);
    contacts.clear();
    contacts.push(one);
}

/// How deep a falling body's grazing or settling contact may sink before it pushes back, in
/// studs (docs/behavior/physics/landing.md#grazing-an-edge). In Studio a
/// ball falling past a brick that overlaps its edge by a few thousandths
/// drops straight past it, and by 0.06 or more catches it and spins away.
/// Rapier stops any overlap, and within a step it extends a contact along
/// a straight line, so a ball passing an edge looks deeper in than it ever
/// gets: 0.05 lets every graze Studio ignores through.
pub(crate) const SKIN: f32 = 0.05;
const ROLLING_SINK: f32 = 0.0505;
const SINK_LOST_TO_SLIP: f32 = 0.00267;
const SETTLED_SINK: f32 = 0.0465;
const SINKING: f32 = 0.011 / crate::STEP_HZ as f32;
const SPINNING_SINK: f32 = 0.017;
const TRAVELLING: f32 = 2.0;
pub(super) const TURNING: f32 = 0.3;
const SLIPPING: f32 = 0.75;

pub(super) fn rolling_sink(slip: f32) -> f32 {
    (ROLLING_SINK - SINK_LOST_TO_SLIP * slip).max(0.0)
}

fn wheel_sink(
    context: &ContactModificationContext,
    body: RigidBodyHandle,
    belt: Vector,
    lean: Option<Lean>,
) -> f32 {
    let Some((m, body)) = context.rigid().zip(context.bodies.get(body)) else {
        return 0.0;
    };
    let Some(contact) = m.solver_contacts.first() else {
        return 0.0;
    };
    let normal = *m.normal;
    let along = |v: Vector| v - normal * v.dot(normal);
    let travel = along(body.linvel());
    let arm = contact.anchor1 - body.center_of_mass();
    let turn = along(body.angvel().cross(arm));
    let rolling = along((body.angvel() - normal * body.angvel().dot(normal)).cross(arm));
    let slip = (travel + turn + belt)
        .length()
        .max(lean.map_or(0.0, |l| l.worst));
    let sunk = f32::from_bits(*m.user_data);
    if rolling.length() <= TURNING {
        sunk
    } else if travel.length() <= TRAVELLING {
        sunk.max((sunk + SINKING).min(SPINNING_SINK))
    } else if slip > SLIPPING {
        rolling_sink(slip)
    } else {
        (sunk + SINKING).min(SETTLED_SINK)
    }
}

fn cylinder_support(context: &mut ContactModificationContext, sign: f32, powered: bool) {
    let [wheel, floor] = if sign < 0.0 {
        [context.collider1, context.collider2]
    } else {
        [context.collider2, context.collider1]
    }
    .map(|c| &context.colliders[c]);
    let Some((cylinder, block)) = wheel.shape().as_cylinder().zip(floor.shape().as_cuboid()) else {
        return;
    };
    let axis = wheel.position().rotation * Vector::Y;
    let half = cylinder.half_height;
    let projected = (floor.position().rotation.inverse() * axis)
        .abs()
        .dot(block.half_extents);
    let offset = (floor.position().translation - wheel.position().translation).dot(axis);
    if offset.abs() + half >= projected {
        return;
    }
    let Some(body) = wheel.parent().and_then(|h| context.bodies.get(h)) else {
        return;
    };
    let Some(m) = context.rigid_mut() else {
        return;
    };
    let tilt = if powered { 0.001 } else { 0.02 };
    if m.normal.dot(axis).abs() >= tilt {
        return;
    }
    let out = *m.normal * sign;
    let center = wheel.position().translation;
    let turn = body.angvel().cross(-out * cylinder.radius);
    let travel = body.velocity_at_point(center);
    let yaw = body.angvel().dot(out).abs();
    if !powered && turn.length() > TRAVELLING {
        let slip = (travel + turn).length();
        if slip < SLIPPING {
            for c in m.solver_contacts.iter_mut() {
                let lever = out.dot(center - (c.anchor1 + c.anchor2) * 0.5);
                let shift = out * (lever - cylinder.radius + SKIN * 0.5);
                c.anchor1 += shift;
                c.anchor2 += shift;
            }
        } else {
            let scrub = body.angvel().cross(axis).dot(out.cross(axis)).abs() * half;
            if scrub >= SLIPPING {
                for contact in m.solver_contacts.iter_mut() {
                    contact.rolling_radius = -sign * cylinder.radius;
                }
            }
        }
    }
    if yaw < DEAD {
        return;
    }
    let [one, two] = &mut m.solver_contacts[..] else {
        return;
    };
    let (edge, support) = if (two.anchor1 - one.anchor1).dot(axis) * offset >= 0.0 {
        (one, two)
    } else {
        (two, one)
    };
    let kept = if powered {
        1.0
    } else {
        fade(yaw, YAWING) * fade(travel.length(), RACING)
    };
    let inward = 0.5 * kept * (1.0 - offset.abs() / (projected + half));
    support.anchor1 = support.anchor1.lerp(edge.anchor1, inward);
    support.anchor2 = support.anchor2.lerp(edge.anchor2, inward);
    support.dist += (edge.dist - support.dist) * inward;
}

const YAWING: [f32; 2] = [2.0, 4.0];
const RACING: [f32; 2] = [8.0, 14.0];

fn fade(speed: f32, [whole, gone]: [f32; 2]) -> f32 {
    ((gone - speed) / (gone - whole)).clamp(0.0, 1.0)
}

const SETTLING: f32 = 2.0;

const DEAD: f32 = 0.01;

fn meets(context: &ContactModificationContext) -> (f32, bool) {
    let velocity = |body: Option<RigidBodyHandle>| {
        body.and_then(|b| context.bodies.get(b))
            .map_or(Vector::ZERO, RigidBody::linvel)
    };
    let relative = velocity(context.rigid_body1) - velocity(context.rigid_body2);
    let speed = relative.length();
    let grazes = (context.rigid())
        .is_some_and(|m| m.normal.y.abs() < 0.5 && relative.dot(*m.normal).abs() < 0.5 * speed);
    (speed, grazes)
}

/// How fast a body must move across the ground, in studs a second, to pay
/// for [`Mixer`] in case it crosses from one floor to the next.
pub(crate) const SLIDING: f32 = 0.2;

/// Whether a sideways contact is one between a body and the next floor:
/// the two overlap in height by no more than [`SKIN`], as a body resting on
/// one floor does with the side of the one beside it
/// (docs/behavior/physics/landing.md#in-rook).
fn across_a_seam(normal: Vector, a: Aabb, b: Aabb, standing: f32) -> bool {
    if normal.y.abs() >= 0.5 {
        return false;
    }
    let overlap = a.maxs.y.min(b.maxs.y) - a.mins.y.max(b.mins.y);
    let thinnest = (a.maxs.y - a.mins.y).min(b.maxs.y - b.mins.y);
    overlap <= SKIN + standing && overlap * 2.0 < thinnest
}

#[derive(Clone, Copy)]
pub(crate) struct Bounce {
    out: Vector,
    depth: f32,
    approach: f32,
    friction: f32,
    restitution: f32,
    patch: [Vector; 4],
    corners: usize,
}

const IMPACT_ROUNDS: usize = 64;

struct Corner {
    arm: Vector,
    target: f32,
    friction: f32,
}

impl Bounce {
    fn strike(&self, rb: &RigidBody, v: Vector, w: Vector, kept: f32) -> (Vector, Vector) {
        let com = rb.center_of_mass();
        let n = self.out;
        let arms = self.patch.map(|p| p - com);
        let arms = &arms[..self.corners];
        let closing = -v.dot(n);
        let share = if closing > kept {
            self.restitution.min(kept / closing)
        } else {
            self.restitution
        };
        let mut corners: Vec<Corner> = (arms.iter())
            .map(|&arm| Corner {
                arm,
                target: (-(v + w.cross(arm)).dot(n)).max(0.0) * share,
                friction: 0.0,
            })
            .collect();
        let unrubbed = self.push_apart(rb, &corners, v, w);
        let slip = |(v, w): (Vector, Vector), arm: Vector| {
            let moving = v + w.cross(arm);
            moving - n * moving.dot(n)
        };
        for corner in &mut corners {
            if slip((v, w), corner.arm).dot(slip(unrubbed, corner.arm)) >= 0.0 {
                corner.friction = self.friction;
            }
        }
        self.push_apart(rb, &corners, v, w)
    }

    fn push_apart(
        &self,
        rb: &RigidBody,
        corners: &[Corner],
        mut v: Vector,
        mut w: Vector,
    ) -> (Vector, Vector) {
        let inverse_mass = 1.0 / rb.mass();
        let inverse_inertia = rb.mass_properties().effective_world_inv_inertia;
        let n = self.out;
        let mut given = [(0.0, Vector::ZERO); 4];
        let along = n.any_orthonormal_pair();
        for _ in 0..IMPACT_ROUNDS {
            for (corner, (pushed, rubbed)) in corners.iter().zip(&mut given) {
                let r = corner.arm;
                let give =
                    |d: Vector| inverse_mass + d.dot((inverse_inertia * r.cross(d)).cross(r));
                let push = |j: Vector, v: &mut Vector, w: &mut Vector| {
                    *v += j * inverse_mass;
                    *w += inverse_inertia * r.cross(j);
                };
                let now = (v + w.cross(r)).dot(n);
                let total = (*pushed + (corner.target - now) / give(n)).max(0.0);
                push(n * (total - *pushed), &mut v, &mut w);
                *pushed = total;
                let mut wanted = *rubbed;
                for d in [along.0, along.1] {
                    wanted -= d * ((v + w.cross(r)).dot(d) / give(d));
                }
                let wanted = wanted.clamp_length_max(corner.friction * *pushed);
                push(wanted - *rubbed, &mut v, &mut w);
                *rubbed = wanted;
            }
        }
        (v, w)
    }

    fn outranks(&self, other: &Self) -> bool {
        let key = |b: &Self| [b.depth, b.out.y, b.out.x, b.out.z, b.approach];
        let (a, b) = (key(self), key(other));
        a.iter()
            .zip(&b)
            .map(|(a, b)| a.total_cmp(b))
            .find(|order| order.is_ne())
            .is_some_and(std::cmp::Ordering::is_gt)
    }
}

pub(crate) type Bounced = Mutex<FxHashMap<RigidBodyHandle, Bounce>>;

pub(crate) fn leave_bounces(
    bounced: &mut Bounced,
    bodies: &mut RigidBodySet,
    joints: &ImpulseJointSet,
    before: &[(RigidBodyHandle, Vector, Vector)],
    gravity: Vector,
    h: f32,
) {
    let Ok(bounced) = bounced.get_mut() else {
        return;
    };
    for (handle, bounce) in bounced.drain() {
        let Bounce {
            out,
            depth,
            approach,
            ..
        } = bounce;
        let Some(rb) = bodies.get_mut(handle) else {
            continue;
        };
        let speed = rb.linvel().dot(out);
        let alone = bounce.corners > 0 && joints.attached_joints(handle).next().is_none();
        let arriving = (before.iter())
            .find(|(b, ..)| alone && *b == handle)
            .map(|&(_, v, w)| (v + gravity * rb.gravity_scale() * h, w));
        if bounce.restitution < DEAD {
            if let Some((v, w)) = arriving
                && speed > -SETTLING
            {
                let (v, w) = bounce.strike(rb, v, w, 0.0);
                rb.set_linvel(v, false);
                rb.set_angvel(w, false);
                rb.set_translation(rb.translation() + out * (depth - SKIN).max(0.0), false);
            }
            continue;
        }
        let time = (h - (-depth).max(0.0) / approach).clamp(0.0, h);
        let lift = depth.max(0.0);
        let against = (-gravity.dot(out) * rb.gravity_scale()).max(0.0);
        let cost = 2.0 * against * (lift + speed * time);
        if speed <= 0.0 || speed * speed <= cost {
            continue;
        }
        let kept = speed.min((approach * approach - cost).max(0.0).sqrt());
        match arriving {
            Some((v, w)) => {
                let (v, w) = bounce.strike(rb, v, w, kept);
                rb.set_linvel(v, false);
                rb.set_angvel(w, false);
            }
            None => rb.set_linvel(rb.linvel() + out * (kept - speed), false),
        }
        rb.set_translation(rb.translation() + out * (lift + kept * time), false);
    }
}

/// Sets each contact's friction and elasticity to the two parts' values
/// averaged by their weights (measured in Studio), makes anchored parts
/// with a velocity carry what touches them along, and lets a falling
/// body's grazing or settling contacts sink [`SKIN`] deep before they push back. A body that
/// has just landed keeps the hook one step more without the skin
/// (`Physics::landed`), so the contacts Rapier goes on reusing are plain.
pub(crate) struct Mixer<'a> {
    pub(crate) gravity: Vector,
    /// [`crate::Physics::flying`]: the bodies only gravity moved.
    pub(crate) flying: &'a FxHashSet<RigidBodyHandle>,
    pub(crate) upright: &'a FxHashSet<RigidBodyHandle>,
    pub(crate) landed: &'a [RigidBodyHandle],
    pub(crate) sliding: &'a FxHashMap<RigidBodyHandle, crate::step::Slide>,
    pub(crate) passing: &'a Passing,
    pub(crate) bounced: &'a Bounced,
    pub(crate) parts: &'a FxHashMap<ColliderHandle, InstanceId>,
    pub(crate) wheels: &'a FxHashMap<InstanceId, InstanceId>,
    pub(crate) leans: &'a FxHashMap<InstanceId, Lean>,
}

impl Mixer<'_> {
    fn is_flying(&self, body: Option<RigidBodyHandle>) -> bool {
        body.is_some_and(|b| self.flying.contains(&b))
    }

    fn alone_against_fixed(context: &ContactModificationContext) -> Option<(RigidBodyHandle, f32)> {
        let moves = |body: Option<RigidBodyHandle>| {
            body.filter(|&b| context.bodies.get(b).is_some_and(|rb| !rb.is_fixed()))
        };
        match (moves(context.rigid_body1), moves(context.rigid_body2)) {
            (Some(body), None) => Some((body, -1.0)),
            (None, Some(body)) => Some((body, 1.0)),
            _ => None,
        }
    }

    fn note_bounce(&self, body: RigidBodyHandle, bounce: Bounce) {
        let Ok(mut bounced) = self.bounced.lock() else {
            return;
        };
        bounced
            .entry(body)
            .and_modify(|known| {
                if bounce.outranks(known) {
                    *known = bounce;
                }
                known.corners = 0;
            })
            .or_insert(bounce);
    }

    fn standing_depth(&self, context: &ContactModificationContext) -> Option<f32> {
        [context.rigid_body1, context.rigid_body2]
            .into_iter()
            .filter_map(|body| self.sliding.get(&body?).map(|s| s.depth))
            .reduce(f32::max)
    }
}

impl PhysicsHooks for Mixer<'_> {
    fn wake_on_contact(
        &self,
        sleeping: &RigidBody,
        moving: &RigidBody,
        normal: Vector,
        manifold: &ContactManifold,
        dt: f32,
    ) -> bool {
        let gravity = self.gravity * moving.gravity_scale();
        let contacts = &manifold.data.solver_contacts;
        let landing = -gravity.dot(normal) > gravity.length() * std::f32::consts::FRAC_1_SQRT_2
            && manifold.points.iter().all(|p| p.data.impulse == 0.0);
        let velocity = moving.linvel() + if landing { gravity * dt } else { Vector::ZERO };
        if -velocity.dot(normal) > 1.0 {
            return true;
        }
        let center = contacts
            .iter()
            .map(|c| (c.anchor1 + c.anchor2) * 0.5)
            .sum::<Vector>()
            / contacts.len() as f32;
        let arm = center - sleeping.center_of_mass();
        let weight = normal * gravity.dot(normal).min(0.0) * moving.mass();
        let angular = sleeping.mass_properties().effective_world_inv_inertia * arm.cross(weight);
        -angular.cross(arm).dot(normal) * (0.5 * dt * dt) > SKIN
    }

    fn filter_contact_pair(&self, context: &PairFilterContext) -> Option<SolverFlags> {
        let [a, b] = [context.collider1, context.collider2].map(|c| self.parts.get(&c));
        let passes = a.zip(b).is_some_and(|(&a, &b)| self.passing.passes(a, b));
        Some(if passes {
            SolverFlags::empty()
        } else {
            SolverFlags::COMPUTE_RIGID_IMPULSES
        })
    }

    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        let falling = self.is_flying(context.rigid_body1) || self.is_flying(context.rigid_body2);
        if let Some(standing) = self.standing_depth(context) {
            let parts = [context.collider1, context.collider2].map(|c| &context.colliders[c]);
            if parts.iter().all(|c| c.shape().as_support_map().is_some()) {
                let [a, b] = parts.map(Collider::compute_aabb);
                if let Some(m) = context.rigid_mut()
                    && across_a_seam(*m.normal, a, b, standing)
                {
                    m.solver_contacts.clear();
                    return;
                }
            }
        }
        let [f1, fw1, e1, ew1] = unpack(context.colliders[context.collider1].user_data);
        let [f2, fw2, e2, ew2] = unpack(context.colliders[context.collider2].user_data);
        let belt = surface_velocity(context, context.rigid_body1)
            - surface_velocity(context, context.rigid_body2);
        let restitution = mix(e1, ew1, e2, ew2);
        let (speed, grazes) = meets(context);
        let soft = falling && (restitution < DEAD || grazes);
        let struck = falling && restitution < DEAD && !grazes && speed >= SETTLING;
        let landing = (struck || (falling && !soft))
            .then(|| Self::alone_against_fixed(context))
            .flatten()
            .filter(|(body, _)| self.flying.contains(body))
            .and_then(|(body, sign)| {
                let normal = *context.rigid()?.normal;
                let approach = -context.bodies[body].linvel().dot(normal * sign);
                (approach > 0.0).then_some((body, sign, approach))
            });
        let alone = Self::alone_against_fixed(context);
        let wheel = alone.and_then(|_| {
            [context.collider1, context.collider2]
                .iter()
                .filter_map(|c| self.parts.get(c))
                .find(|&p| self.wheels.contains_key(p))
        });
        let rolled = wheel.is_some();
        if let Some((_, sign)) = alone
            && !falling
        {
            cylinder_support(context, sign, rolled);
        }
        let lean = wheel.and_then(|p| self.leans.get(p)).copied();
        let sunk = match alone {
            Some((body, _)) if rolled => wheel_sink(context, body, belt, lean),
            _ => 0.0,
        };
        let allowed = match soft {
            _ if rolled => sunk + lean.map_or(0.0, |l| l.extra),
            true => SKIN,
            false => 0.0,
        };
        let weighted = [
            (context.collider1, context.rigid_body1),
            (context.collider2, context.rigid_body2),
        ]
        .into_iter()
        .any(|(collider, body)| {
            let body = body
                .and_then(|b| context.bodies.get(b))
                .map_or(0, |rb| rb.user_data);
            !hooks_for(context.colliders[collider].user_data, body).is_empty()
        });
        let landed = [context.rigid_body1, context.rigid_body2]
            .into_iter()
            .any(|body| body.is_some_and(|b| self.landed.contains(&b)));
        let [held1, held2] = [context.rigid_body1, context.rigid_body2]
            .map(|body| body.is_some_and(|b| self.upright.contains(&b)));
        let held = held1 || held2;
        if !(falling || landed || held || weighted || rolled) {
            return;
        }
        let centered = held && centered_load(context);
        if let Some(m) = context.rigid_mut() {
            *m.friction = mix(f1, fw1, f2, fw2);
            let friction = *m.friction;
            let mut patch = [Vector::ZERO; 4];
            let corners = m.solver_contacts.len().min(patch.len());
            for (corner, c) in patch.iter_mut().zip(m.solver_contacts.iter()) {
                *corner = (c.anchor1 + c.anchor2) * 0.5;
            }
            let corners = if belt == Vector::ZERO { corners } else { 0 };
            *m.restitution = restitution;
            let steep = std::f32::consts::FRAC_1_SQRT_2;
            if centered || held1 && m.normal.y < -steep || held2 && m.normal.y > steep {
                as_one(m.solver_contacts);
            } else if *m.restitution > 0.0 {
                land_as_one(m.solver_contacts);
            }
            if (*m.restitution > 0.0 || struck)
                && let Some((body, sign, approach)) = landing
            {
                let deepest = m.solver_contacts.iter().map(|c| -c.dist);
                if let Some(depth) = deepest.reduce(f32::max) {
                    let out = *m.normal * sign;
                    let bounce = Bounce {
                        out,
                        depth,
                        approach,
                        friction,
                        restitution,
                        patch,
                        corners,
                    };
                    self.note_bounce(body, bounce);
                }
            }
            if rolled {
                *m.sinks = false;
                let touching = m.solver_contacts.iter().any(|c| c.dist <= 0.0);
                let loaded = m.manifold.points.iter().any(|p| p.data.impulse > 0.0);
                let supported = touching && (loaded || *m.user_data != 0);
                if supported {
                    *m.restitution = 0.0;
                }
                *m.user_data = if supported {
                    sunk.max(f32::MIN_POSITIVE).to_bits()
                } else {
                    0
                };
                for c in m.solver_contacts.iter_mut() {
                    let middle = (c.anchor1 + c.anchor2) * 0.5;
                    (c.anchor1, c.anchor2) = (middle, middle);
                }
            }
            if allowed > 0.0 {
                for c in m.solver_contacts.iter_mut() {
                    c.dist += allowed;
                }
            }
            if belt != Vector::ZERO {
                let n = *m.normal;
                let tangent = belt - n * belt.dot(n);
                for c in m.solver_contacts.iter_mut() {
                    c.tangent_velocity = tangent;
                }
            }
        }
    }
}
