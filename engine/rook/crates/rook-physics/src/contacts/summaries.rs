//! Contact patches recorded for BasePart:BindToCollisionSummaries.
//!
//! Recording runs only while at least one part is subscribed. The step
//! snapshots moving bodies' pre-solver velocities, then records each active
//! contact manifold after the substep using the solver's contact normals
//! and world points. Terrain contact patches are grouped by part pair and
//! contact normal. Summaries remain local to this physics world.

use super::*;
use crate::Physics;
use crate::assembly::bodies::{Body, Home};
use crate::shape::terrain::Terrain;

/// One contact patch observed during a physics substep, oriented for the
/// subscribed part it is delivered to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionSummary {
    pub time: f64,
    pub part0: InstanceId,
    pub part1: InstanceId,
    pub point: glam::Vec3,
    pub normal: glam::Vec3,
    pub relative_velocity: glam::Vec3,
    pub area: f32,
}

#[derive(Debug, Clone, Copy)]
struct PreBody {
    lin: Vector,
    ang: Vector,
    com: Vector,
}

#[derive(Debug, Clone)]
struct Patch {
    terrain: bool,
    part0: InstanceId,
    part1: InstanceId,
    normal: Vector,
    points: Vec<Vector>,
}

#[derive(Debug, Default)]
pub(crate) struct Recorder {
    parts: FxHashSet<InstanceId>,
    elapsed: f64,
    pre: FxHashMap<RigidBodyHandle, PreBody>,
    recorded: Vec<CollisionSummary>,
}

impl Recorder {
    pub(crate) fn advance(&mut self, h: f64) {
        self.elapsed += h;
    }

    pub(crate) fn recording(&self) -> bool {
        !self.parts.is_empty()
    }

    pub(crate) fn subscribe(&mut self, part: InstanceId) {
        self.parts.insert(part);
    }

    pub(crate) fn unsubscribe(&mut self, part: InstanceId) {
        if self.parts.remove(&part) {
            self.recorded.retain(|s| s.part0 != part);
        }
    }

    pub(crate) fn take(&mut self) -> Vec<CollisionSummary> {
        if self.parts.is_empty() {
            self.recorded.clear();
        }
        std::mem::take(&mut self.recorded)
    }

    pub(crate) fn prepare(
        &mut self,
        world: &PhysicsWorld,
        before_step: impl Iterator<Item = (RigidBodyHandle, Vector, Vector)>,
    ) {
        self.pre.clear();
        if self.parts.is_empty() {
            return;
        }
        for (handle, lin, ang) in before_step {
            if let Some(rb) = world.bodies.get(handle) {
                self.pre.insert(
                    handle,
                    PreBody {
                        lin,
                        ang,
                        com: rb.center_of_mass(),
                    },
                );
            }
        }
    }

    pub(crate) fn record(
        &mut self,
        world: &PhysicsWorld,
        colliders: &FxHashMap<ColliderHandle, InstanceId>,
        terrain: &Terrain,
        parts: &FxHashMap<InstanceId, Home>,
        bodies: &FxHashMap<RigidBodyHandle, Body>,
        serves: bool,
    ) {
        if self.parts.is_empty() {
            self.pre.clear();
            return;
        }
        let time = self.elapsed;
        let mut patches: Vec<Patch> = Vec::new();
        for pair in world.narrow_phase.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let (c1, c2) = (pair.collider1, pair.collider2);
            let (Some(&p1), Some(&p2)) = (colliders.get(&c1), colliders.get(&c2)) else {
                continue;
            };
            if p1 == p2 {
                continue;
            }
            let subscribed1 = self.parts.contains(&p1);
            let subscribed2 = self.parts.contains(&p2);
            if !subscribed1 && !subscribed2 {
                continue;
            }
            if !serves && [p1, p2].iter().any(|&p| is_remote(parts, bodies, p)) {
                continue;
            }
            let (Some(co1), Some(co2)) = (world.colliders.get(c1), world.colliders.get(c2)) else {
                continue;
            };
            if co1.is_sensor() || co2.is_sensor() {
                continue;
            }
            let active1 = active_body(world, co1.parent());
            let active2 = active_body(world, co2.parent());
            if !active1 && !active2 {
                continue;
            }
            let terrain_pair = terrain.material(c1).is_some() || terrain.material(c2).is_some();
            for manifold in pair.solver_manifolds() {
                if manifold.data.solver_contacts.is_empty() {
                    continue;
                }
                let raw = manifold.data.normal;
                if !raw.is_finite() || raw.length_squared() < 1e-8 {
                    continue;
                }
                let normal = raw.normalize();
                let mut points = Vec::with_capacity(manifold.data.solver_contacts.len());
                for contact in &manifold.data.solver_contacts {
                    let (a, b) = manifold
                        .data
                        .solver_contact_world_points(contact, &world.bodies);
                    let mid = (a + b) * 0.5;
                    if mid.is_finite() {
                        points.push(mid);
                    }
                }
                if points.is_empty() {
                    continue;
                }
                if subscribed1 {
                    add_patch(&mut patches, terrain_pair, p1, p2, normal, &points);
                }
                if subscribed2 {
                    add_patch(&mut patches, terrain_pair, p2, p1, -normal, &points);
                }
            }
        }
        for patch in patches {
            let share = 1.0 / patch.points.len() as f32;
            let point = patch.points.iter().copied().sum::<Vector>() * share;
            let area = patch_area(&patch.points, patch.normal);
            let v0 = part_velocity_at(world, parts, &self.pre, patch.part0, point);
            let v1 = part_velocity_at(world, parts, &self.pre, patch.part1, point);
            let relative_velocity = v1 - v0;
            if !(point.is_finite() && area.is_finite() && relative_velocity.is_finite()) {
                continue;
            }
            self.recorded.push(CollisionSummary {
                time,
                part0: patch.part0,
                part1: patch.part1,
                point,
                normal: patch.normal,
                relative_velocity,
                area,
            });
        }
        self.pre.clear();
    }
}

fn is_remote(
    parts: &FxHashMap<InstanceId, Home>,
    bodies: &FxHashMap<RigidBodyHandle, Body>,
    part: InstanceId,
) -> bool {
    match parts.get(&part) {
        Some(Home::Body(h)) => bodies.get(h).is_some_and(|b| b.remote),
        _ => false,
    }
}

fn active_body(world: &PhysicsWorld, body: Option<RigidBodyHandle>) -> bool {
    body.and_then(|h| world.bodies.get(h))
        .is_some_and(|rb| !rb.is_fixed() && !rb.is_sleeping())
}

fn add_patch(
    patches: &mut Vec<Patch>,
    terrain: bool,
    part0: InstanceId,
    part1: InstanceId,
    normal: Vector,
    points: &[Vector],
) {
    if terrain
        && let Some(existing) = patches.iter_mut().find(|patch| {
            patch.terrain
                && patch.part0 == part0
                && patch.part1 == part1
                && patch.normal.dot(normal) >= 0.999
        })
    {
        existing.points.extend_from_slice(points);
        return;
    }
    patches.push(Patch {
        terrain,
        part0,
        part1,
        normal,
        points: points.to_vec(),
    });
}

fn part_velocity_at(
    world: &PhysicsWorld,
    parts: &FxHashMap<InstanceId, Home>,
    pre: &FxHashMap<RigidBodyHandle, PreBody>,
    part: InstanceId,
    point: Vector,
) -> Vector {
    let Some(&Home::Body(h)) = parts.get(&part) else {
        return Vector::ZERO;
    };
    let Some(rb) = world.bodies.get(h) else {
        return Vector::ZERO;
    };
    if rb.is_fixed() {
        return unpack_velocity(rb.user_data);
    }
    pre.get(&h)
        .map_or(Vector::ZERO, |p| p.lin + p.ang.cross(point - p.com))
}

fn patch_area(points: &[Vector], normal: Vector) -> f32 {
    if points.len() < 3 {
        return 0.0;
    }
    let hint = if normal.x.abs() < 0.9 {
        Vector::X
    } else {
        Vector::Y
    };
    let u = normal.cross(hint).normalize();
    let v = normal.cross(u).normalize();
    let mut flat: Vec<(f32, f32)> = points
        .iter()
        .map(|p| (p.dot(u), p.dot(v)))
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    flat.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    flat.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
    if flat.len() < 3 {
        return 0.0;
    }
    let turn = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f32, f32)> = Vec::with_capacity(flat.len() * 2);
    for &p in &flat {
        while hull.len() >= 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in flat.iter().rev() {
        while hull.len() >= lower && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    if hull.len() < 3 {
        return 0.0;
    }
    let origin = hull[0];
    let mut twice = 0.0f64;
    for i in 0..hull.len() {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        twice += f64::from(a.0 - origin.0) * f64::from(b.1 - origin.1)
            - f64::from(a.1 - origin.1) * f64::from(b.0 - origin.0);
    }
    (twice.abs() * 0.5) as f32
}

impl Physics {
    pub fn subscribe_collision_summaries(&mut self, part: InstanceId) {
        self.touch.summaries.subscribe(part);
    }

    pub fn unsubscribe_collision_summaries(&mut self, part: InstanceId) {
        self.touch.summaries.unsubscribe(part);
    }

    pub fn take_collision_summaries(&mut self) -> Vec<CollisionSummary> {
        self.touch.summaries.take()
    }

    pub(crate) fn prepare_collision_summaries(&mut self) {
        let mut summaries = std::mem::take(&mut self.touch.summaries);
        let moving = self.before_step.iter().map(|&(h, linear, angular)| {
            if self.bodies.get(&h).is_some_and(|b| b.remote) {
                let (linear, angular) = self.exposed_velocity(h);
                return (h, linear, angular);
            }
            (h, linear, angular)
        });
        summaries.prepare(&self.world, moving);
        self.touch.summaries = summaries;
    }

    pub(crate) fn record_collision_summaries(&mut self) {
        let serves = self.serves();
        let Physics {
            world,
            colliders,
            terrain,
            parts,
            bodies,
            touch,
            ..
        } = self;
        touch
            .summaries
            .record(world, colliders, terrain, parts, bodies, serves);
    }
}
