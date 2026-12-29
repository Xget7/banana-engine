//! Rays and swept shapes cast through the parts and terrain, stopping at
//! the first hit the filter accepts.

use super::*;
use glam::Mat3;

const APART: f32 = 5e-3;
const FARTHEST: f32 = 0.05;

impl Physics {
    pub(crate) fn sole_contact(
        &self,
        floor: &Collider,
        frame: &CFrame,
        sole: &dyn Shape,
        distance: f32,
    ) -> Option<(Vec3, Vec3)> {
        let half = floor
            .shape()
            .as_cuboid()?
            .half_extents
            .max(Vec3::splat(0.025));
        let target = Cuboid::new(half);
        let pose = floor.position();
        let into = Mat3::from_quat(pose.rotation).transpose();
        let cast = Growing {
            from: into * (frame.position - pose.translation),
            turn: into * frame.rotation,
            dir: into * Vec3::NEG_Y,
            length: distance + FARTHEST,
            gradient: 0.0,
            margin: 0.0,
        };
        let (t, point, normal) = cast.meet((&Pose::IDENTITY, sole), &target, cast.length)?;
        ((t - distance).abs() <= FARTHEST).then(|| (pose * point, pose.rotation * normal))
    }

    /// The first part along a ray from `origin` covering `direction` (its
    /// length is the maximum distance, up to [`MAX_RAY_LENGTH`]).
    pub fn raycast(
        &mut self,
        dom: &mut Dom,
        origin: Vec3,
        direction: Vec3,
        filter: &Filter,
    ) -> Option<Hit> {
        profiling::scope!("Physics::raycast");
        self.prepare(dom);
        let dom = &*dom;
        let length = direction.length();
        if !length.is_finite() || length <= 0.0 || !origin.is_finite() {
            return None;
        }
        let dir = direction / length;
        let max = length.min(MAX_RAY_LENGTH);
        let ray = Ray::new(origin, dir);
        let accept = self.part_filter(dom, filter);
        // Parts: the nearest hit, found nearest first so the search stops
        // there instead of testing every part the ray passes. A part the
        // ray starts inside (or on) would be hit at 0: it's skipped, and
        // the next part along is hit.
        let part_ok = |h: ColliderHandle, co: &Collider| {
            self.terrain.material(h).is_none()
                && accept(h).is_some()
                && !(co.compute_aabb().contains_local_point(ray.origin)
                    && co
                        .shape()
                        .cast_ray(co.position(), &ray, max, true)
                        .is_some_and(|t| t <= 0.0))
        };
        let parts = self
            .world
            .query_pipeline_with_filter(QueryFilter::new().predicate(&part_ok))
            .cast_ray_and_get_normal(&ray, max, true)
            .and_then(|(h, hit)| Some((h, *self.colliders.get(&h)?, hit)));
        drop(accept);
        // Terrain is a surface, hit only from outside, and only nearer
        // than the part hit: its chunks are built only that far.
        let reach = parts.map_or(max, |(.., hit)| hit.time_of_impact);
        let terrain = if self.accepts_terrain(dom, filter) {
            self.first_terrain_along((origin, dir, reach), |physics, upto| {
                physics.terrain_hit(dom, filter, &ray, upto)
            })
        } else {
            None
        };
        let (h, part, hit) = terrain.or(parts)?;
        let distance = hit.time_of_impact;
        Some(Hit {
            part,
            position: hit_position(dom, part, (origin, dir), distance),
            normal: surface_normal(hit.normal),
            distance,
            material: self.material_of(dom, h, part),
        })
    }

    /// Every part a ray from `origin` passes before its end at `origin +
    /// direction`, nearest first, however long it is: a part the ray
    /// starts in or only reaches at its end is left out, one holding its
    /// end is in, and Terrain never is (all observed, for
    /// `Camera:GetPartsObscuringTarget`).
    pub fn parts_along(
        &mut self,
        dom: &mut Dom,
        origin: Vec3,
        direction: Vec3,
        filter: &Filter,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::parts_along");
        self.prepare(dom);
        let dom = &*dom;
        let length = direction.length();
        if !length.is_finite() || length <= 0.0 || !origin.is_finite() {
            return Vec::new();
        }
        let ray = Ray::new(origin, direction / length);
        let accept = self.part_filter(dom, filter);
        let is_part = |h: ColliderHandle, _: &Collider| self.terrain.material(h).is_none();
        let mut hits: Vec<(f32, InstanceId)> = self
            .world
            .query_pipeline_with_filter(QueryFilter::new().predicate(&is_part))
            .intersect_ray(ray, length, true)
            .filter(|(.., hit)| hit.time_of_impact > 0.0 && hit.time_of_impact < length)
            .filter_map(|(h, _, hit)| Some((hit.time_of_impact, accept(h)?)))
            .collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A part of several colliders comes once, where the ray meets it.
        let mut seen = FxHashSet::default();
        hits.into_iter()
            .filter_map(|(_, part)| seen.insert(part).then_some(part))
            .collect()
    }

    /// Whether `filter` lets a query see the Terrain at all.
    pub(super) fn accepts_terrain(&self, dom: &Dom, filter: &Filter) -> bool {
        (self.terrain.instance)
            .is_some_and(|t| self.accepting(dom, filter).is_some_and(|a| a.accepts(t)))
    }

    /// The nearest built terrain surface `ray` hits from outside within
    /// `max` studs that `filter` accepts.
    pub(super) fn terrain_hit(
        &self,
        dom: &Dom,
        filter: &Filter,
        ray: &Ray,
        max: f32,
    ) -> Option<(ColliderHandle, InstanceId, RayIntersection)> {
        let accept = self.part_filter(dom, filter);
        let is_terrain = |h: ColliderHandle, _: &Collider| self.terrain.material(h).is_some();
        self.world
            .query_pipeline_with_filter(QueryFilter::new().predicate(&is_terrain))
            .intersect_ray(*ray, max, true)
            .filter_map(|(h, ..)| {
                let hit = self.terrain_ray(h, ray, max)?;
                Some((h, accept(h)?, hit))
            })
            .filter(|(.., hit)| hit.time_of_impact > 0.0)
            .min_by(|a, b| a.2.time_of_impact.total_cmp(&b.2.time_of_impact))
    }

    /// The first part a shape at `cframe` hits moving along `direction`
    /// (its length is the distance). Parts the shape starts in are skipped
    /// (observed).
    pub fn shapecast(
        &mut self,
        dom: &mut Dom,
        shape: CastShape,
        cframe: CFrame,
        direction: Vec3,
        filter: &Filter,
    ) -> Option<Hit> {
        self.sweep(dom, &Sweep::new(shape, cframe, direction), filter)
    }

    /// The first part `sweep` hits: [`Physics::shapecast`] with a margin
    /// and a size gradient.
    pub fn sweep(&mut self, dom: &mut Dom, sweep: &Sweep, filter: &Filter) -> Option<Hit> {
        profiling::scope!("Physics::shapecast");
        self.prepare(dom);
        let cast = self.prepare_sweep(dom, sweep)?;
        self.build_terrain_in(cast.bounds.mins, cast.bounds.maxs);
        let accept = self.part_filter(dom, filter);
        let eligible = |h| accept(h).is_some_and(|id| Some(id) != cast.source);
        let starts_inside_terrain = |h: ColliderHandle, co: &Collider| {
            self.terrain.material(h).is_some()
                && starts_inside_terrain_piece(co, cast.start.translation)
        };
        // Retain the nearest-first query for ordinary fixed shapes.
        let (bounds, mut best) =
            if cast.gradient == 0.0 && cast.margin == 0.0 && cast.shape.as_ball().is_none() {
                let predicate = |h, co: &Collider| {
                    eligible(h)
                        && !cast.starts_in(co.position(), co.shape())
                        && !starts_inside_terrain(h, co)
                };
                let pipeline = self
                    .world
                    .query_pipeline_with_filter(QueryFilter::new().predicate(&predicate));
                let (h, hit) = pipeline.cast_shape(
                    &cast.start,
                    cast.dir,
                    &*cast.shape,
                    cast.options(cast.length),
                )?;
                let co = self.world.colliders.get(h)?;
                let t = hit.time_of_impact;
                let (t, point, normal) =
                    cast.settled(co.position(), co.shape(), t, hit.witness1, hit.normal1);
                let at = Pose::from_translation(cast.dir * t) * cast.start;
                (
                    cast.shape.compute_aabb(&at).loosened(APART),
                    Some((h, point, normal, t)),
                )
            } else {
                (cast.bounds, None)
            };
        let pipeline = self.world.query_pipeline();
        for (h, co) in pipeline.intersect_aabb_conservative(bounds) {
            if best.is_some_and(|(current, ..)| h == current)
                || !eligible(h)
                || starts_inside_terrain(h, co)
            {
                continue;
            }
            let reach = best.map_or(cast.length, |(.., t)| cast.limit(t));
            if let Some((t, p, n)) = cast.hit(co.position(), co.shape(), reach)
                && best.is_none_or(|(current, _, _, distance)| {
                    PreparedSweep::nearer(
                        dom,
                        t,
                        self.colliders[&h],
                        distance,
                        self.colliders[&current],
                    )
                })
            {
                best = Some((h, p, n, t));
            }
        }
        let (h, position, normal, distance) = best?;
        let normal =
            if self.terrain.material(h).is_some() && cast.shape.as_convex_polyhedron().is_some() {
                self.face_met(h, position, cast.dir).unwrap_or(normal)
            } else {
                normal
            };
        let position = if self.terrain.material(h).is_some() {
            cast.under_centre(distance, position, normal)
                .filter(|&under| self.on_terrain(under))
                .unwrap_or(position)
        } else {
            position
        };
        let part = *self.colliders.get(&h)?;
        Some(Hit {
            part,
            position,
            normal: surface_normal(normal),
            distance,
            material: self.material_of(dom, h, part),
        })
    }

    fn face_met(&self, collider: ColliderHandle, point: Vec3, dir: Vec3) -> Option<Vec3> {
        let back = APART * 4.0;
        let ray = Ray::new(point - dir * back, dir);
        self.terrain_ray(collider, &ray, back * 2.0)
            .map(|hit| hit.normal)
    }

    fn on_terrain(&self, point: Vec3) -> bool {
        let near = Aabb::new(point - Vec3::splat(APART), point + Vec3::splat(APART));
        (self.world.query_pipeline())
            .intersect_aabb_conservative(near)
            .any(|(h, co)| {
                self.terrain.material(h).is_some()
                    && co.shape().distance_to_point(co.position(), point, false) <= APART
            })
    }

    pub(super) fn prepare_sweep(&mut self, dom: &Dom, sweep: &Sweep) -> Option<PreparedSweep> {
        let length = sweep.direction.length();
        if !length.is_finite()
            || length <= 0.0
            || !sweep.cframe.position.is_finite()
            || !sweep.cframe.rotation.is_finite()
            || !sweep.margin.is_finite()
            || sweep.margin < 0.0
            || !sweep.gradient.is_finite()
            || sweep.gradient < -1.0
        {
            return None;
        }
        let mut start = pose_of(&sweep.cframe);
        let mut turn = sweep.cframe.rotation;
        let mut source = None;
        let mut margin = sweep.margin;
        let mut shape = match sweep.shape {
            CastShape::Sphere(radius) => {
                // A sphere's margin scales with its radius.
                let radius = radius + margin;
                margin = 0.0;
                SharedShape::ball(radius.max(TINY_RADIUS))
            }
            CastShape::Block(size) => {
                let h = size.max(Vec3::splat(shape::MIN_PART_SIZE)) * 0.5;
                SharedShape::cuboid(h.x, h.y, h.z)
            }
            CastShape::Part { part, size } => {
                // Studio 0.751 sweeps the Size box for a MeshPart without mesh data.
                source = Some(part);
                let (shape, local) = shape::local_shape_at(dom, &mut self.saved, part, size)?;
                start *= local;
                turn *= Mat3::from_quat(local.rotation);
                shape
            }
        };
        if let Some(ball) = shape.as_ball() {
            shape = SharedShape::ball(ball.radius + margin);
            margin = 0.0;
        }
        // The union of endpoint bounds encloses every intermediate point
        // under linear translation and uniform scaling.
        let from = shape.compute_aabb(&start);
        let scale = 1.0 + sweep.gradient;
        let end = start.translation + sweep.direction;
        let to = Aabb::new(
            end + (from.mins - start.translation) * scale,
            end + (from.maxs - start.translation) * scale,
        );
        let bounds = from.merged(&to).loosened(margin);
        Some(PreparedSweep {
            shape,
            start,
            source,
            margin,
            bounds,
            length,
            turn,
            dir: sweep.direction * (1.0 / length),
            gradient: sweep.gradient,
        })
    }
}

/// A shape swept along a straight line: `Blockcast`, `Spherecast`,
/// `Shapecast`, and `Raycast` with a margin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sweep {
    pub shape: CastShape,
    /// Where the shape starts.
    pub cframe: CFrame,
    /// Its length is the distance the shape travels.
    pub direction: Vec3,
    /// `RaycastParams.Margin`: the shape grows by this much on every side.
    pub margin: f32,
    /// `RaycastParams.SizeGradient`: the shape's size is `1 +` this many
    /// times its own by the end of the sweep, growing evenly on the way. A
    /// sphere's margin grows with it; another shape's stays.
    pub gradient: f32,
}

impl Sweep {
    pub fn new(shape: CastShape, cframe: CFrame, direction: Vec3) -> Self {
        Self {
            shape,
            cframe,
            direction,
            margin: 0.0,
            gradient: 0.0,
        }
    }
}

/// Geometry shared by the Workspace broad phase and WorldModel queries.
pub(super) struct PreparedSweep {
    shape: SharedShape,
    start: Pose,
    turn: Mat3,
    dir: Vec3,
    margin: f32,
    gradient: f32,
    pub(super) length: f32,
    pub(super) source: Option<InstanceId>,
    pub(super) bounds: Aabb,
}

impl PreparedSweep {
    pub(super) fn limit(&self, nearest: f32) -> f32 {
        self.length.min(nearest + TOUCH)
    }

    pub(super) fn nearer(
        dom: &Dom,
        t: f32,
        part: InstanceId,
        nearest: f32,
        current: InstanceId,
    ) -> bool {
        if t.to_bits().abs_diff(nearest.to_bits()) > 1 || part == current {
            return t < nearest;
        }
        if let Some(parent) = dom.parent(part)
            && dom.parent(current) == Some(parent)
        {
            return dom
                .children(parent)
                .iter()
                .find(|&&id| id == part || id == current)
                == Some(&part);
        }
        dom.creation_order(part) < dom.creation_order(current)
    }

    fn starts_in(&self, pose: &Pose, other: &dyn Shape) -> bool {
        if self.margin == 0.0 {
            return parry::intersection_test(&self.start, &*self.shape, pose, other)
                .is_ok_and(|hit| hit.intersecting);
        }
        parry::distance(&self.start, &*self.shape, pose, other)
            .is_ok_and(|d| d.distance <= self.margin)
    }

    fn options(&self, reach: f32) -> ShapeCastOptions {
        ShapeCastOptions {
            max_time_of_impact: reach,
            target_distance: self.margin,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        }
    }

    fn growing(&self, target: &Pose) -> Growing {
        let into = Mat3::from_quat(target.rotation).transpose();
        Growing {
            from: into * (self.start.translation - target.translation),
            turn: into * self.turn,
            dir: into * self.dir,
            length: self.length,
            gradient: self.gradient,
            margin: self.margin,
        }
    }

    fn settled(
        &self,
        pose: &Pose,
        other: &dyn Shape,
        t: f32,
        point: Vec3,
        normal: Vec3,
    ) -> (f32, Vec3, Vec3) {
        if other.as_support_map().is_none() {
            let mut local = pose.inverse_transform_point(point);
            if self.margin > 0.0 {
                local = other.project_local_point(local, false).point;
            }
            let at = Pose::from_translation(self.dir * t) * self.start;
            let met = pose * local;
            if self.shape.distance_to_point(&at, met, true) <= self.margin + APART {
                let point = if self.margin > 0.0 { met } else { point };
                return (t, point, normal);
            }
        }
        self.meet(pose, other, t + FARTHEST)
            .filter(|(met, ..)| (met - t).abs() <= FARTHEST)
            .unwrap_or((t, point, normal))
    }

    fn under_centre(&self, t: f32, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let at = Pose::from_translation(self.dir * t) * self.start;
        let under = at.translation - normal * (at.translation - point).dot(normal);
        (self.shape.distance_to_point(&at, under, true) <= self.margin + APART).then_some(under)
    }

    fn meet(&self, pose: &Pose, other: &dyn Shape, reach: f32) -> Option<(f32, Vec3, Vec3)> {
        let whole = self.growing(pose);
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        convex_pieces(&*self.shape, &mut |cast_at, cast| {
            let from = whole.bounds_at(cast_at, cast, 0.0);
            let to = whole.bounds_at(cast_at, cast, reach);
            let swept = from.merged(&to).loosened(self.margin + TOUCH);
            convex_pieces_near(other, &swept, &mut |at, piece| {
                let limit = best.map_or(reach, |(t, ..)| t);
                let at = pose * at;
                if let Some((t, point, normal)) =
                    self.growing(&at).meet((cast_at, cast), piece, limit)
                    && best.is_none_or(|(nearest, ..)| t < nearest)
                {
                    best = Some((t, at * point, at.rotation * normal));
                }
            });
        });
        best
    }

    /// Time, point and normal on the target, all in world coordinates.
    pub(super) fn hit(
        &self,
        pose: &Pose,
        other: &dyn Shape,
        reach: f32,
    ) -> Option<(f32, Vec3, Vec3)> {
        if self.starts_in(pose, other) {
            return None;
        }
        if self.gradient == 0.0 {
            if self.shape.as_ball().is_some() && other.as_cuboid().is_some() {
                let ball = self.shape.as_ball()?;
                let cuboid = other.as_cuboid()?;
                let hit = cast_ball_cuboid(
                    &self.start,
                    self.dir,
                    ball.radius,
                    pose,
                    cuboid.half_extents,
                    reach,
                )?;
                return Some(hit);
            }
            let hit = parry::cast_shapes(
                pose,
                Vec3::ZERO,
                other,
                &self.start,
                self.dir,
                &*self.shape,
                self.options(reach),
            )
            .ok()??;
            let t = hit.time_of_impact;
            let (t, point, normal) = self.settled(
                pose,
                other,
                t,
                pose * hit.witness1,
                pose.rotation * hit.normal1,
            );
            return Some((t, point, normal));
        }

        self.meet(pose, other, reach)
    }
}

const TOUCH: f32 = 1e-4;
const TINY_RADIUS: f32 = 1e-5;

fn convex_pieces(shape: &dyn Shape, visit: &mut dyn FnMut(&Pose, &dyn Shape)) {
    match shape.as_compound() {
        Some(compound) => {
            for (at, piece) in compound.shapes() {
                visit(at, &**piece);
            }
        }
        None => visit(&Pose::IDENTITY, shape),
    }
}

fn convex_pieces_near(shape: &dyn Shape, near: &Aabb, visit: &mut dyn FnMut(&Pose, &dyn Shape)) {
    if let Some(mesh) = shape.as_trimesh() {
        for i in mesh.bvh().intersect_aabb(near) {
            visit(&Pose::IDENTITY, &mesh.triangle(i));
        }
        return;
    }
    convex_pieces(shape, &mut |at, piece| {
        if piece.compute_aabb(at).intersects(near) {
            visit(at, piece);
        }
    });
}

struct Growing {
    from: Vec3,
    turn: Mat3,
    dir: Vec3,
    length: f32,
    gradient: f32,
    margin: f32,
}

#[derive(Clone, Copy)]
struct Corners {
    still: Vec3,
    moving: Vec3,
    apart: Vec3,
}

impl Growing {
    fn scale(&self, t: f32) -> f32 {
        (1.0 + self.gradient / self.length * t).max(f32::EPSILON)
    }

    fn bounds_at(&self, piece: &Pose, shape: &dyn Shape, t: f32) -> Aabb {
        let scale = self.scale(t);
        let bounds = shape.compute_aabb(piece);
        Aabb::from_half_extents(
            self.from + self.dir * t + self.turn * bounds.center() * scale,
            self.turn.abs() * bounds.half_extents() * scale,
        )
    }

    fn meet(
        &self,
        (cast_at, cast): (&Pose, &dyn Shape),
        target: &dyn Shape,
        reach: f32,
    ) -> Option<(f32, Vec3, Vec3)> {
        let rounded = cast.as_round_convex_polyhedron();
        let closed = if rounded.is_some() {
            4.0 * f32::EPSILON
        } else {
            1e-6
        };
        const REPEATED: f32 = 1e-4;
        const STEPS: usize = 64;
        let offset = self.turn * cast_at.translation;
        let turn = self.turn * Mat3::from_quat(cast_at.rotation);
        let back = turn.transpose();
        let still_round = target.as_ball().map_or(0.0, |ball| ball.radius);
        let (cast, moving_round): (&dyn Shape, _) = match rounded {
            Some(hull) => (&hull.inner_shape, hull.border_radius),
            None => (cast, cast.as_ball().map_or(0.0, |ball| ball.radius)),
        };
        let skin = |t: f32| self.margin + still_round + moving_round * self.scale(t);
        let growth = self.gradient / self.length;
        let corners = |toward: Vec3| {
            let still = farthest(target, toward, f32::signum);
            let ahead = |along: f32| if along >= 0.0 { 1.0 } else { -1.0 };
            let moving = turn * farthest(cast, back * -toward, ahead) + offset;
            (still, moving)
        };
        let apart = |still: Vec3, moving: Vec3, t: f32| {
            let offset = self.from + self.dir * t;
            let moving = moving * self.scale(t);
            if rounded.is_some() {
                (moving + offset) - still
            } else {
                (moving - still) + offset
            }
        };

        let mut t = 0.0;
        let face = |dir: Vec3| dir.cmpeq(Vec3::ZERO).bitmask().count_ones() == 2;
        let opposed = cast.as_cuboid().is_some()
            && target.as_cuboid().is_some()
            && face(self.dir)
            && face(back * self.dir);
        let tied_face = rounded.is_some() || opposed;
        let initial = if tied_face {
            Vec3::select(self.dir.cmpeq(Vec3::ZERO), self.dir, -self.dir)
        } else {
            -self.dir
        };
        let (still, moving) = corners(initial);
        let mut nearest = apart(still, moving, t);
        let mut held: Vec<Corners> = Vec::with_capacity(4);
        let mut met = None;
        let mut point = still;
        let weights_for = |held: &[Corners], solid| nearest_weights(held, solid, tied_face);
        for _ in 0..STEPS {
            let gap = nearest.length();
            if gap - skin(t) <= closed {
                break;
            }
            let (still, moving) = corners(nearest);
            let support = apart(still, moving, t);
            let left = if rounded.is_some() {
                nearest.dot(support - nearest * (skin(t) / gap))
            } else {
                nearest.dot(support) - skin(t) * gap
            };
            let advanced = left > closed * gap;
            if advanced {
                let closing = nearest.dot(self.dir + moving * growth) - moving_round * growth * gap;
                if closing >= 0.0 {
                    return None;
                }
                t -= left / closing;
                if t > reach {
                    return None;
                }
                met = Some(nearest * (1.0 / gap));
                for corner in &mut held {
                    corner.apart = apart(corner.still, corner.moving, t);
                }
            }
            let next = Corners {
                still,
                moving,
                apart: apart(still, moving, t),
            };
            let repeated = (held.iter())
                .any(|corner| corner.apart.distance_squared(next.apart) <= REPEATED * REPEATED);
            if repeated && !advanced {
                break;
            }
            if !repeated {
                held.push(next);
            }
            let weights = match weights_for(&held, true) {
                Some(weights) => weights,
                None if advanced && held.len() == 4 => {
                    let Some(weights) = weights_for(&held[..3], true) else {
                        break;
                    };
                    point = blend(&held, weights, |corner| corner.still);
                    nearest = blend(&held, weights, |corner| corner.apart);
                    if nearest.length() - skin(t) <= FLAT {
                        break;
                    }
                    let Some(weights) = weights_for(&held, false) else {
                        break;
                    };
                    weights
                }
                None => break,
            };
            point = blend(&held, weights, |corner| corner.still);
            nearest = blend(&held, weights, |corner| corner.apart);
            let mut kept = weights.into_iter().map(|weight| weight > 0.0);
            held.retain(|_| kept.next().unwrap_or(false));
            if let [a, b, c] = held[..] {
                let (out, origin) = if rounded.is_some() {
                    ((a.apart - b.apart).cross(b.apart - c.apart), b.apart)
                } else {
                    ((b.apart - a.apart).cross(c.apart - a.apart), a.apart)
                };
                let plane = out * (out.dot(origin) / out.dot(out));
                if plane.is_finite() {
                    nearest = plane;
                }
            }
        }
        met.map(|normal| (t, point + normal * still_round, normal))
    }
}

fn farthest(shape: &dyn Shape, toward: Vec3, side: impl Fn(f32) -> f32) -> Vec3 {
    if shape.as_ball().is_some() {
        return Vec3::ZERO;
    }
    if let Some(cuboid) = shape.as_cuboid() {
        return Vec3::new(side(toward.x), side(toward.y), side(toward.z)) * cuboid.half_extents;
    }
    if let Some(cylinder) = shape.as_cylinder() {
        let out = Vec3::new(toward.x, 0.0, toward.z)
            .try_normalize()
            .unwrap_or(Vec3::NEG_X);
        return out * cylinder.radius + Vec3::Y * (side(toward.y) * cylinder.half_height);
    }
    if let Some(hull) = shape.as_convex_polyhedron() {
        let mut best = (f32::NEG_INFINITY, Vec3::ZERO);
        for &corner in hull.points() {
            let along = corner.dot(toward);
            if along > best.0 {
                best = (along, corner);
            }
        }
        return best.1;
    }
    shape
        .as_support_map()
        .map_or(Vec3::ZERO, |shape| shape.local_support_point(toward))
}

fn blend(held: &[Corners], weights: [f32; 4], of: impl Fn(&Corners) -> Vec3) -> Vec3 {
    (held.iter().zip(weights))
        .map(|(corner, weight)| of(corner) * weight)
        .sum()
}

const FLAT: f32 = 1e-3;

fn nearest_weights(held: &[Corners], solid: bool, tied_face: bool) -> Option<[f32; 4]> {
    const FACES: [[usize; 4]; 4] = [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 3, 1], [1, 2, 3, 0]];
    let at = |i: usize| held[i].apart;
    match held.len() {
        1 => Some([1.0, 0.0, 0.0, 0.0]),
        2 => {
            let side = at(1) - at(0);
            let along = (-at(0).dot(side) / side.length_squared()).clamp(0.0, 1.0);
            Some([1.0 - along, along, 0.0, 0.0])
        }
        3 => {
            let [a, b, c] = triangle_weights(at(0), at(1), at(2), tied_face)?;
            Some([a, b, c, 0.0])
        }
        4 => {
            let mut best: Option<(f32, [f32; 4])> = None;
            for [i, j, k, opposite] in FACES {
                let (a, b, c) = (at(i), at(j), at(k));
                let out = (a - b).cross(c - b);
                let height = (at(opposite) - b).dot(out);
                if solid && height.abs() < FLAT * out.length() {
                    return None;
                }
                if solid && (-b).dot(out) * height > 0.0 {
                    continue;
                }
                let Some(face) = triangle_weights(a, b, c, tied_face) else {
                    continue;
                };
                let far = (a * face[0] + b * face[1] + c * face[2]).length_squared();
                if best.is_none_or(|(nearest, _)| far < nearest) {
                    let mut weights = [0.0; 4];
                    for (corner, weight) in [i, j, k].into_iter().zip(face) {
                        weights[corner] = weight;
                    }
                    best = Some((far, weights));
                }
            }
            best.map(|(_, weights)| weights)
        }
        _ => None,
    }
}

fn triangle_weights(a: Vec3, b: Vec3, c: Vec3, tied_face: bool) -> Option<[f32; 3]> {
    let (ab, ac) = (b - a, c - a);
    let (ab_a, ac_a) = (ab.dot(-a), ac.dot(-a));
    if ab_a <= 0.0 && ac_a <= 0.0 {
        return Some([1.0, 0.0, 0.0]);
    }
    let (ab_b, ac_b) = (ab.dot(-b), ac.dot(-b));
    if ab_b >= 0.0 && ac_b <= ab_b {
        return Some([0.0, 1.0, 0.0]);
    }
    let over_c = ab_a * ac_b - ab_b * ac_a;
    if over_c <= 0.0 && ab_a >= 0.0 && ab_b <= 0.0 {
        let along = ab_a / (ab_a - ab_b);
        return Some([1.0 - along, along, 0.0]);
    }
    let (ab_c, ac_c) = (ab.dot(-c), ac.dot(-c));
    if ac_c >= 0.0 && ab_c <= ac_c {
        return Some([0.0, 0.0, 1.0]);
    }
    let over_b = ab_c * ac_a - ab_a * ac_c;
    if over_b <= 0.0 && ac_a >= 0.0 && ac_c <= 0.0 {
        let along = ac_a / (ac_a - ac_c);
        return Some([1.0 - along, 0.0, along]);
    }
    let over_a = ab_b * ac_c - ab_c * ac_b;
    let (from_b, from_c) = (ac_b - ab_b, ab_c - ac_c);
    if over_a <= 0.0 && from_b >= 0.0 && from_c >= 0.0 {
        let along = from_b / (from_b + from_c);
        return Some([0.0, 1.0 - along, along]);
    }
    let (b, c) = if tied_face {
        let out = ab.cross(ac);
        let share = 1.0 / out.length_squared();
        (ac.cross(a).dot(out) * share, a.cross(ab).dot(out) * share)
    } else {
        let share = 1.0 / (over_a + over_b + over_c);
        (over_b * share, over_c * share)
    };
    let weights = [1.0 - b - c, b, c];
    Vec3::from_array(weights).is_finite().then_some(weights)
}

fn cast_ball_cuboid(
    start: &Pose,
    dir: Vec3,
    radius: f32,
    target: &Pose,
    half: Vec3,
    reach: f32,
) -> Option<(f32, Vec3, Vec3)> {
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let inv_rot = target.rotation.inverse();
    let origin = inv_rot * (start.translation - target.translation);
    let local_dir = inv_rot * dir;
    let o = origin.to_array();
    let d = local_dir.to_array();
    let h = half.to_array();
    let mut best: Option<(f32, [f32; 3], [f32; 3])> = None;
    let mut consider = |t: f32, point: [f32; 3], normal: [f32; 3]| {
        if !t.is_finite() || t < 0.0 || t > reach {
            return;
        }
        let n = Vec3::from_array(normal);
        if n.dot(local_dir) > 0.0 {
            return;
        }
        if best.as_ref().is_none_or(|(best_t, ..)| t < *best_t) {
            best = Some((t, point, n.normalize_or_zero().to_array()));
        }
    };
    for axis in 0..3 {
        let (j, k) = match axis {
            0 => (1, 2),
            1 => (2, 0),
            _ => (0, 1),
        };
        if d[axis] == 0.0 {
            continue;
        }
        for sign in [-1.0_f32, 1.0] {
            if d[axis] * sign >= 0.0 {
                continue;
            }
            let t = (sign * (h[axis] + radius) - o[axis]) / d[axis];
            if !(t >= 0.0 && t <= reach) {
                continue;
            }
            let q = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
            if q[j].abs() <= h[j] && q[k].abs() <= h[k] {
                let mut point = q;
                point[axis] = sign * h[axis];
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                consider(t, point, normal);
            }
        }
    }
    for free in 0..3 {
        let (i, j) = match free {
            0 => (1, 2),
            1 => (2, 0),
            _ => (0, 1),
        };
        let a = d[i] * d[i] + d[j] * d[j];
        if a == 0.0 {
            continue;
        }
        for si in [-1.0_f32, 1.0] {
            for sj in [-1.0_f32, 1.0] {
                let ci = si * h[i];
                let cj = sj * h[j];
                let ri = o[i] - ci;
                let rj = o[j] - cj;
                let b = ri * d[i] + rj * d[j];
                let c = ri * ri + rj * rj - radius * radius;
                let disc = b * b - a * c;
                if disc < 0.0 {
                    continue;
                }
                let sqrt_disc = disc.sqrt();
                let t = if b >= 0.0 {
                    (-b - sqrt_disc) / a
                } else {
                    c / (-b + sqrt_disc)
                };
                if !(t >= 0.0 && t <= reach) {
                    continue;
                }
                let qi = o[i] + d[i] * t;
                let qj = o[j] + d[j] * t;
                let qk = o[free] + d[free] * t;
                let ni = (qi - ci) / radius;
                let nj = (qj - cj) / radius;
                if ni * si < 0.0 || nj * sj < 0.0 || qk < -h[free] || qk > h[free] {
                    continue;
                }
                let mut point = [0.0; 3];
                point[i] = ci;
                point[j] = cj;
                point[free] = qk;
                let mut normal = [0.0; 3];
                normal[i] = ni;
                normal[j] = nj;
                consider(t, point, normal);
            }
        }
    }
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                let corner = [sx * h[0], sy * h[1], sz * h[2]];
                let m = [o[0] - corner[0], o[1] - corner[1], o[2] - corner[2]];
                let a = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if a == 0.0 {
                    continue;
                }
                let b = m[0] * d[0] + m[1] * d[1] + m[2] * d[2];
                let c = m[0] * m[0] + m[1] * m[1] + m[2] * m[2] - radius * radius;
                let disc = b * b - a * c;
                if disc < 0.0 {
                    continue;
                }
                let sqrt_disc = disc.sqrt();
                let t = if b >= 0.0 {
                    (-b - sqrt_disc) / a
                } else {
                    c / (-b + sqrt_disc)
                };
                if !(t >= 0.0 && t <= reach) {
                    continue;
                }
                let q = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
                let normal = [
                    (q[0] - corner[0]) / radius,
                    (q[1] - corner[1]) / radius,
                    (q[2] - corner[2]) / radius,
                ];
                if sx * normal[0] < 0.0 || sy * normal[1] < 0.0 || sz * normal[2] < 0.0 {
                    continue;
                }
                consider(t, corner, normal);
            }
        }
    }
    let (t, point, normal) = best?;
    Some((
        t,
        target.transform_point(Vec3::from_array(point)),
        target.rotation * Vec3::from_array(normal),
    ))
}

/// Whether `point` is inside the volume a terrain `collider`'s surface
/// encloses: the nearest triangle above it faces up (the same rule
/// [`Physics::inside_terrain`] uses). Trimesh intersection tests miss a
/// shape fully inside the mesh, so a cast starting inside terrain would
/// otherwise hit its surface from behind as it leaves.
fn starts_inside_terrain_piece(collider: &Collider, point: Vec3) -> bool {
    let Some(mesh) = collider.shape().as_trimesh() else {
        return false;
    };
    let ray = Ray::new(point, Vector::Y);
    mesh.cast_ray_and_get_normal(
        collider.position(),
        &ray,
        crate::query::MAX_RAY_LENGTH,
        false,
    )
    .is_some_and(|hit| {
        hit.time_of_impact > 0.0 && mesh.triangle(hit.subshape).scaled_normal().y > 0.0
    })
}

pub(super) fn hit_position(
    dom: &Dom,
    part: InstanceId,
    (origin, dir): (Vec3, Vec3),
    distance: f32,
) -> Vec3 {
    let frame = dom.cframe_property(part, "CFrame").unwrap_or_default();
    let turned = |v: Vec3| frame.rotation.transpose() * v;
    let local = turned(origin - frame.position) + turned(dir) * distance;
    frame.position + frame.rotation * local
}

/// A unit normal with float noise around zero removed, so a face's
/// normal reads (0, 0.71, -0.71) as in Roblox, not (-0, 0.71, -0.71).
pub(super) fn surface_normal(n: Vec3) -> Vec3 {
    let n = n.normalize_or_zero();
    Vec3::select(n.abs().cmplt(Vec3::splat(1e-4)), Vec3::ZERO, n)
}
