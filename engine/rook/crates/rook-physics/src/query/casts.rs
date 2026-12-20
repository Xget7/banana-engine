//! Rays and swept shapes cast through the parts and terrain, stopping at
//! the first hit the filter accepts.

use super::*;

impl Physics {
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
            position: origin + dir * distance,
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
        let (h, position, normal, distance) = if cast.gradient == 0.0 && cast.margin == 0.0 {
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
            (h, hit.witness1, hit.normal1, hit.time_of_impact)
        } else {
            let pipeline = self.world.query_pipeline();
            let mut best = None;
            let mut reach = cast.length;
            for (h, co) in pipeline.intersect_aabb_conservative(cast.bounds) {
                if eligible(h)
                    && !starts_inside_terrain(h, co)
                    && let Some((t, p, n)) = cast.hit(co.position(), co.shape(), reach)
                {
                    best = Some((h, p, n, t));
                    reach = t;
                }
            }
            best?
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
        let mut source = None;
        let mut margin = sweep.margin;
        let shape = match sweep.shape {
            CastShape::Sphere(radius) => {
                // A sphere's margin scales with its radius.
                let radius = radius + margin;
                margin = 0.0;
                SharedShape::ball(radius.max(shape::MIN_PART_SIZE))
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
                shape
            }
        };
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
            dir: sweep.direction / length,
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
    dir: Vec3,
    margin: f32,
    gradient: f32,
    pub(super) length: f32,
    pub(super) source: Option<InstanceId>,
    pub(super) bounds: Aabb,
}

impl PreparedSweep {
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
            return Some((
                hit.time_of_impact,
                pose * hit.witness1,
                pose.rotation * hit.normal1,
            ));
        }

        // Conservative advancement bounds how fast any surface point can
        // close the gap. Recompute the actual shape at each trial distance.
        const TOUCH: f32 = 1e-4;
        let sphere = self.shape.compute_local_bounding_sphere();
        let radius = sphere.center().length() + sphere.radius();
        let speed = 1.0 + self.gradient.abs() * radius / self.length;
        let mut t = 0.0;
        for _ in 0..128 {
            let scale = (1.0 + self.gradient * (t / self.length)).max(f32::EPSILON);
            let cast = self.shape.scale_dyn(Vec3::splat(scale), 16)?;
            let at = Pose::from_translation(self.dir * t) * self.start;
            let gap = parry::distance(&at, &*cast, pose, other).ok()?.distance - self.margin;
            if gap <= TOUCH {
                let contact = parry::contact(pose, other, &at, &*cast, self.margin + TOUCH)
                    .ok()
                    .flatten()?;
                return Some((t, contact.point1, contact.normal1));
            }
            t += gap / speed;
            if t > reach {
                return None;
            }
        }
        None
    }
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

/// A unit normal with float noise around zero removed, so a face's
/// normal reads (0, 0.71, -0.71) as in Roblox, not (-0, 0.71, -0.71).
pub(super) fn surface_normal(n: Vec3) -> Vec3 {
    let n = n.normalize_or_zero();
    Vec3::select(n.abs().cmplt(Vec3::splat(1e-4)), Vec3::ZERO, n)
}
