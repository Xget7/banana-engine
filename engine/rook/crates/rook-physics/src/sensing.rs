use rapier3d::parry::query::{
    ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher, ShapeCastOptions,
};

use super::*;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Footprint {
    pub(crate) frame: CFrame,
    pub(crate) half: glam::Vec3,
    pub(crate) start: f32,
    pub(crate) length: f32,
}

const NEAR_RAY: f32 = 0.8;
const SOLE_SCALE: f32 = 0.95;
const SOLE_ROUND: f32 = 0.01;
const SOLE_RISE: f32 = 0.2;
const SOLE_NOSE: f32 = 1.5;
const SOLE_TIE: f32 = 0.001;
const SOLE_PREDICTION: f32 = 0.01;

fn sole(half: glam::Vec3) -> Option<SharedShape> {
    let reach = half * SOLE_SCALE;
    let rim = SOLE_RISE - reach.y + SOLE_ROUND;
    SharedShape::round_convex_hull(
        &[
            glam::Vec3::new(0.0, SOLE_ROUND - reach.y, 0.0),
            glam::Vec3::new(reach.x, rim, reach.z),
            glam::Vec3::new(-reach.x, rim, reach.z),
            glam::Vec3::new(reach.x, rim, -reach.z),
            glam::Vec3::new(-reach.x, rim, -reach.z),
            glam::Vec3::new(0.0, rim, -reach.z * SOLE_NOSE),
        ],
        SOLE_ROUND,
    )
}

fn touching(
    floor: &Collider,
    shape: &dyn Shape,
    at: &Pose,
    hit: glam::Vec3,
    normal: glam::Vec3,
) -> Option<glam::Vec3> {
    let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();
    DefaultQueryDispatcher
        .contact_manifolds(
            &floor.position().inv_mul(at),
            floor.shape(),
            shape,
            SOLE_PREDICTION,
            &mut manifolds,
            &mut None,
        )
        .ok()?;
    let points: Vec<(f32, glam::Vec3)> = manifolds
        .iter()
        .flat_map(|manifold| {
            let pose = *floor.position() * manifold.subshape_pos1().copied().unwrap_or_default();
            manifold
                .points
                .iter()
                .map(move |point| (point.dist, pose * point.local_p1))
        })
        .filter(|&(_, p)| normal.dot(p - hit).abs() <= SOLE_PREDICTION)
        .collect();
    let nearest = points.iter().map(|&(d, _)| d).fold(f32::INFINITY, f32::min);
    let (lo, hi) = points
        .iter()
        .filter(|&&(d, _)| d <= nearest + SOLE_TIE)
        .fold(
            (glam::Vec3::INFINITY, glam::Vec3::NEG_INFINITY),
            |(lo, hi), &(_, p)| (lo.min(p), hi.max(p)),
        );
    lo.is_finite().then(|| (lo + hi) * 0.5)
}

fn on_edge(
    floor: &Collider,
    at: &Pose,
    half: glam::Vec3,
    normal: glam::Vec3,
) -> Option<glam::Vec3> {
    let box_half = floor.shape().as_cuboid()?.half_extents;
    let up = floor.position().rotation.inverse() * normal;
    let flat = up.abs().cmplt(glam::Vec3::splat(1e-3));
    if flat.bitmask().count_ones() != 1 {
        return None;
    }
    let along = flat.bitmask().trailing_zeros() as usize;
    let mut end = glam::Vec3::select(flat, glam::Vec3::ZERO, box_half.copysign(up));
    end[along] = -box_half[along];
    let start = at.inverse_transform_point(floor.position() * end);
    end[along] = box_half[along];
    let end = at.inverse_transform_point(floor.position() * end);

    let toward = at.rotation.inverse() * -normal;
    let (across, side) = match (toward.x.abs() > 1e-3, toward.z.abs() > 1e-3) {
        (true, false) => (0, 2),
        (false, true) => (2, 0),
        _ => return None,
    };
    let reach = half * SOLE_SCALE;
    let nose = across == 2 && toward.z < 0.0;
    let mut out = glam::Vec3::new(0.0, -reach[across], 0.0);
    out[across] = SOLE_RISE.copysign(toward[across]);
    if nose {
        out.y *= SOLE_NOSE;
    }
    let out = out.normalize();
    let span = end - start;
    if (toward - out).length() > 2e-3 || span[side].abs() < span.length() - 1e-4 {
        return None;
    }
    let middle = (start + end) * 0.5;
    let apex = glam::Vec3::new(0.0, SOLE_ROUND - reach.y, 0.0);
    let gap = out.dot(middle - apex);
    let core = middle[across] - gap * out[across];
    let length = reach[across] * if nose { SOLE_NOSE } else { 1.0 };
    let weight = 1.0 - core.abs() / length;
    if !(1e-3..=1.0).contains(&weight) || (gap - SOLE_ROUND).abs() > SOLE_PREDICTION {
        return None;
    }
    let (mid, long) = (middle[side], span[side].abs() * 0.5);
    let limit = (1.0 - weight) * reach[side];
    let point = if nose {
        0.0
    } else {
        let end = if mid.abs() + long > limit {
            1.0
        } else if mid > 1e-4 {
            -1.0
        } else if mid < -1e-4 || across == 2 || toward.x < 0.0 {
            1.0
        } else {
            -1.0
        };
        (mid + end * long * weight) / (1.0 + long / reach[side])
    };
    let mut found = middle;
    let limit = if nose { 0.0 } else { limit };
    found[side] = point.clamp(-limit, limit).clamp(mid - long, mid + long);
    Some(at * found)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Floor {
    /// Its height under the footprint's center.
    pub(crate) y: f32,
    /// Its averaged surface normal.
    pub(crate) normal: glam::Vec3,
    /// How fast it moves where the footprint stands (a platform's, or a
    /// conveyor's surface velocity).
    pub(crate) velocity: glam::Vec3,
    pub(crate) point: glam::Vec3,
    pub(crate) part: InstanceId,
    pub(crate) collider: ColliderHandle,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ahead {
    pub(crate) at: glam::Vec3,
    pub(crate) way: glam::Vec3,
    pub(crate) heights: [f32; 2],
    pub(crate) reach: f32,
}

/// Rays ahead are at most this far apart. Measured in Studio on rungs 1.44
/// apart: 0.2 studs tall always climbed, 0.1 and 0.05 caught for a moment
/// and let go.
const RAY_SPACING: f32 = 0.2;

/// How far behind the nearest hit a ray's hit counts as a gap. Measured
/// in Studio with rungs in front of a board: 0.28 studs between their
/// faces never climbed, 0.30 always did, 0.29 sometimes, wherever the
/// climb began (it began 0.9 to 1.15 studs from the rungs either way).
const LADDER_DEPTH: f32 = 0.29;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Climb {
    /// The face's normal, horizontal, pointing at what feels it.
    pub(crate) normal: glam::Vec3,
    pub(crate) point: glam::Vec3,
    pub(crate) part: InstanceId,
    pub(crate) collider: ColliderHandle,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Feeler {
    Body(RigidBodyHandle),
    Sensor(RigidBodyHandle),
    Still(Option<ColliderHandle>),
}

impl Physics {
    fn feel<R>(&self, feeler: Feeler, ask: impl FnOnce(QueryPipeline<'_>) -> R) -> R {
        let collider = match feeler {
            Feeler::Body(body) | Feeler::Sensor(body) => {
                let own = self.bodies.get(&body);
                let first = own.and_then(|b| b.colliders.iter().flatten().next());
                first.map(|(collider, _)| *collider)
            }
            Feeler::Still(collider) => collider,
        };
        let groups = collider
            .and_then(|c| self.world.colliders.get(c))
            .map(Collider::collision_groups);
        let mut filter = QueryFilter::new().exclude_sensors();
        filter = match (feeler, collider) {
            (Feeler::Body(body) | Feeler::Sensor(body), _) => filter.exclude_rigid_body(body),
            (Feeler::Still(_), Some(own)) => filter.exclude_collider(own),
            (Feeler::Still(_), None) => filter,
        };
        if let Some(g) = groups {
            filter = filter.groups(g);
        }
        let through = match feeler {
            Feeler::Body(_) => collider
                .and_then(|c| self.colliders.get(&c))
                .copied()
                .filter(|&p| self.passing.holds(p)),
            Feeler::Sensor(_) | Feeler::Still(_) => None,
        };
        let collides = |h: ColliderHandle, _: &Collider| {
            !(self.colliders.get(&h))
                .zip(through)
                .is_some_and(|(&part, own)| self.passing.passes(own, part))
        };
        if through.is_some() {
            filter = filter.predicate(&collides);
        }
        ask(self.world.query_pipeline_with_filter(filter))
    }

    pub(crate) fn floor_under(&self, feeler: Feeler, foot: &Footprint) -> Option<Floor> {
        let right = foot.frame.rotation * glam::Vec3::X;
        let back = foot.frame.rotation * glam::Vec3::Z;
        let right = horizontal(right).normalize_or_zero() * foot.half.x * NEAR_RAY;
        let back = horizontal(back).normalize_or_zero() * foot.half.z * NEAR_RAY;
        let bottom = foot.frame.position - glam::Vec3::Y * foot.start;
        let hits: Vec<_> = self.feel(feeler, |pipeline| {
            let cast = |offset: glam::Vec3| {
                let origin = bottom + offset;
                let ray = Ray::new(origin, Vector::NEG_Y);
                pipeline
                    .cast_ray_and_get_normal(&ray, foot.length, true)
                    .filter(|(_, hit)| hit.time_of_impact > 0.0 && hit.time_of_impact < foot.length)
                    .map(|(floor, hit)| {
                        let point = origin - glam::Vec3::Y * hit.time_of_impact;
                        (floor, point, hit.normal)
                    })
            };
            let middle = [glam::Vec3::ZERO, back, -back];
            let corners = [-right - back, -right + back, right - back, right + back];
            let mut hits: Vec<_> = middle.into_iter().filter_map(cast).collect();
            if hits.is_empty() {
                hits.extend(corners.into_iter().filter_map(cast));
            }
            if !hits.is_empty() {
                hits.extend([back, -back].into_iter().filter_map(|far| cast(far * 2.0)));
            }
            hits
        });
        let &(collider, point, _) = hits.first()?;
        let part = *self.colliders.get(&collider)?;
        let height: f32 = hits.iter().map(|(_, at, _)| at.y).sum();
        let normal: glam::Vec3 = hits.iter().map(|(_, _, normal)| *normal).sum();
        Some(Floor {
            y: height / hits.len() as f32,
            normal: normal.normalize_or(glam::Vec3::Y),
            velocity: self.velocity_at(collider, point),
            point,
            part,
            collider,
        })
    }

    pub(crate) fn sole_under(
        &self,
        feeler: Feeler,
        frame: &CFrame,
        half: glam::Vec3,
        distance: f32,
    ) -> Option<Floor> {
        let shape = sole(half)?;
        let start = pose_of(frame);
        let (collider, hit) = self.feel(feeler, |pipeline| {
            let inside: Vec<ColliderHandle> = pipeline
                .intersect_shape(start, &*shape)
                .map(|(handle, _)| handle)
                .collect();
            let outside = |handle: ColliderHandle, _: &Collider| !inside.contains(&handle);
            let mut filter = pipeline.filter;
            if !inside.is_empty() {
                filter.predicate = Some(&outside);
            }
            QueryPipeline { filter, ..pipeline }.cast_shape(
                &start,
                Vector::NEG_Y,
                &*shape,
                ShapeCastOptions::with_max_time_of_impact(distance),
            )
        })?;
        let part = *self.colliders.get(&collider)?;
        let mut at = start;
        at.translation += Vector::NEG_Y * hit.time_of_impact;
        let raw = hit.normal1.normalize_or(glam::Vec3::Y);
        let normal = glam::Vec3::select(
            raw.abs().cmplt(glam::Vec3::splat(5e-4)),
            glam::Vec3::ZERO,
            raw,
        );
        let point = self
            .world
            .colliders
            .get(collider)
            .and_then(|floor| {
                on_edge(floor, &at, half, normal)
                    .or_else(|| touching(floor, &*shape, &at, hit.witness1, normal))
            })
            .unwrap_or(hit.witness1);
        let across =
            normal.x * (frame.position.x - point.x) + normal.z * (frame.position.z - point.z);
        let y = if normal.y > 0.1 {
            point.y - across / normal.y
        } else {
            point.y
        };
        Some(Floor {
            y,
            normal,
            velocity: self.velocity_at(collider, point),
            point,
            part,
            collider,
        })
    }

    /// How fast the surface of `collider` moves at `point`: a moving body's
    /// velocity there, or an anchored part's conveyor velocity.
    pub(crate) fn velocity_at(&self, collider: ColliderHandle, point: glam::Vec3) -> glam::Vec3 {
        let Some(rb) = (self.world.colliders.get(collider))
            .and_then(Collider::parent)
            .and_then(|b| self.world.bodies.get(b))
        else {
            return glam::Vec3::ZERO;
        };
        let surface = contacts::unpack_velocity(rb.user_data);
        if rb.is_fixed() {
            surface
        } else {
            rb.velocity_at_point(point) + surface
        }
    }

    pub(crate) fn climb_ahead(&self, feeler: Feeler, ahead: &Ahead) -> Option<Climb> {
        let [bottom, top] = ahead.heights;
        let span = (top - bottom).max(0.0);
        let rays = (span / RAY_SPACING).ceil() as usize + 1;
        let step = span / (rays - 1).max(1) as f32;
        let hits: Vec<Option<(ColliderHandle, RayIntersection, glam::Vec3)>> =
            self.feel(feeler, |pipeline| {
                (0..rays)
                    .map(|i| {
                        let height = bottom + step * i as f32;
                        let origin = glam::Vec3::new(ahead.at.x, height, ahead.at.z);
                        let ray = Ray::new(origin, ahead.way);
                        pipeline
                            .cast_ray_and_get_normal(&ray, ahead.reach, true)
                            .map(|(h, hit)| (h, hit, origin + ahead.way * hit.time_of_impact))
                    })
                    .collect()
            });
        let truss = hits.iter().flatten().find(|(h, ..)| {
            self.colliders
                .get(h)
                .is_some_and(|p| self.trusses.contains(p))
        });
        // A ladder: rungs hit with a gap between them.
        let nearest = (hits.iter().flatten())
            .map(|(_, hit, _)| hit.time_of_impact)
            .fold(f32::INFINITY, f32::min);
        let rung = |hit: &Option<(_, RayIntersection, _)>| {
            hit.is_some_and(|(_, hit, _)| hit.time_of_impact < nearest + LADDER_DEPTH)
        };
        let first = hits.iter().position(rung);
        let last = hits.iter().rposition(rung);
        let ladder = match (first, last) {
            (Some(a), Some(b)) => !hits[a..=b].iter().all(rung),
            _ => false,
        };
        let (collider, hit, point) = truss.or_else(|| {
            ladder
                .then(|| hits.iter().filter(|h| rung(h)).flatten().next())
                .flatten()
        })?;
        let normal = horizontal(hit.normal).normalize_or_zero();
        (normal != glam::Vec3::ZERO).then_some(Climb {
            normal,
            point: *point,
            part: *self.colliders.get(collider)?,
            collider: *collider,
        })
    }
}

pub(crate) fn horizontal(v: glam::Vec3) -> glam::Vec3 {
    glam::Vec3::new(v.x, 0.0, v.z)
}
