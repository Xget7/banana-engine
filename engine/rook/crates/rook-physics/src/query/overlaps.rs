//! Which parts a region, a part or a part's own shape overlaps or touches.

use super::*;

impl Physics {
    /// Parts whose collider overlaps `shape` at `pose`, its bounds grown
    /// by `margin`, by `test`, in id order (Approximation: Roblox lists
    /// them in space, docs/behavior/physics/queries.md#order-and-timing),
    /// at most `max` of them (0: all).
    pub(crate) fn overlapping(
        &self,
        dom: &Dom,
        (shape, pose, margin): (&dyn Shape, Pose, f32),
        filter: &Filter,
        max: usize,
        skip: Option<InstanceId>,
        test: impl Fn(InstanceId, &Collider) -> bool,
    ) -> Vec<InstanceId> {
        let accept = self.part_filter(dom, filter);
        let aabb = shape.compute_aabb(&pose).loosened(margin.max(0.0));
        let mut found: Vec<InstanceId> = self
            .world
            .query_pipeline()
            .intersect_aabb_conservative(aabb)
            .filter_map(|(h, co)| {
                if self.terrain.material(h).is_some() {
                    return None;
                }
                let part = accept(h).filter(|p| Some(*p) != skip)?;
                test(part, co).then_some(part)
            })
            .collect::<FxHashSet<_>>()
            .into_iter()
            .collect();
        found.sort_unstable();
        if max > 0 {
            found.truncate(max);
        }
        found
    }

    /// Parts whose `Size` box meets `shape` at `pose`: Region3 (an
    /// axis-aligned box), `GetPartBoundsInBox` and `GetPartBoundsInRadius`,
    /// in id order, at most `max` of them (0: all). Candidates come from
    /// the parts' boxes ([`bounds`]), so a turned cylinder or wedge is
    /// found near its box's corners too.
    pub fn parts_in_bounds(
        &mut self,
        dom: &mut Dom,
        region: Region,
        filter: &Filter,
        max: usize,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::parts_in_bounds");
        self.prepare(dom);
        let dom = &*dom;
        let (shape, pose) = region.shape();
        let aabb = shape.compute_aabb(&pose);
        // Built from the fields it reads: the boxes below are borrowed too.
        let Some(props) = self.props.as_ref() else {
            return Vec::new();
        };
        let accepting = Accepting::new(filter, dom, props, &self.groups);
        let mut found: Vec<InstanceId> = self
            .bounds
            .near(dom, &aabb)
            .filter(|&part| {
                accepting.accepts(part)
                    && shape::world_box(dom, part).is_some_and(|(b, at)| {
                        parry::intersection_test(&pose, &*shape, &at, &*b)
                            .is_ok_and(|t| t.intersecting)
                    })
            })
            .collect();
        found.sort_unstable();
        if max > 0 {
            found.truncate(max);
        }
        found
    }

    pub fn solid_terrain_meets_box(&mut self, dom: &mut Dom, cframe: CFrame, size: Vec3) -> bool {
        self.prepare(dom);
        let (shape, pose) = Region::Box { cframe, size }.shape();
        let aabb = shape.compute_aabb(&pose);
        self.build_terrain_in(aabb.mins, aabb.maxs);
        self.world
            .query_pipeline()
            .intersect_aabb_conservative(aabb)
            .any(|(h, co)| {
                self.terrain.material(h).is_some()
                    && !self.terrain.is_water(h)
                    && overlaps(&*shape, &pose, co)
            })
    }

    /// A listed part must penetrate a collidable part outside the list.
    /// Compare exact ids so an unlisted child remains eligible.
    pub fn are_parts_touching_others(
        &mut self,
        dom: &mut Dom,
        model: Option<InstanceId>,
        parts: &[InstanceId],
        ignored: Option<f32>,
    ) -> bool {
        let listed: FxHashSet<_> = parts.iter().copied().collect();
        // GetPartsInPart accepts signed distances below tolerance - OVERLAP.
        // A negative tolerance here requires a deeper penetration.
        let tolerance = OVERLAP - ignored.unwrap_or(OVERLAP).max(0.0);
        parts.iter().copied().any(|part| {
            if dom.bool_property(part, "CanCollide") == Some(false) {
                return false;
            }
            let filter = Filter {
                group: Some(groups::part_group(dom, part)),
                respect_can_collide: true,
                ..Default::default()
            };
            let hits = match model {
                Some(root) => self.model_parts_in_part(dom, root, part, &filter, 0, tolerance),
                None => self.parts_in_part(dom, part, &filter, 0, tolerance),
            };
            hits.iter().any(|other| !listed.contains(other))
        })
    }

    /// `WorldRoot:GetPartsInPart`: parts whose shape overlaps `part`'s, or
    /// comes within `tolerance` (`OverlapParams.Tolerance`) of it (measured:
    /// a gap of 0.03 needs a Tolerance over 0.03). The part needn't be in
    /// Workspace (observed).
    pub fn parts_in_part(
        &mut self,
        dom: &mut Dom,
        part: InstanceId,
        filter: &Filter,
        max: usize,
        tolerance: f32,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::parts_in_part");
        self.prepare(dom);
        let Some((shape, pose)) = shape::world_shape(dom, &mut self.saved, part) else {
            return Vec::new();
        };
        self.overlapping(
            dom,
            (&*shape, pose, tolerance.max(0.0)),
            filter,
            max,
            Some(part),
            |_, co| overlaps_within(&*shape, &pose, co, tolerance),
        )
    }

    /// `BasePart:GetTouchingParts`: Workspace parts overlapping `part`,
    /// its own assembly's included. A colliding part only reports
    /// colliding parts; one with `CanCollide` off reports nothing unless
    /// `touch_listened` (something is connected to its Touched, which
    /// gives it a TouchInterest), and then every part it overlaps
    /// (observed; creator-docs says the same). `CanQuery` doesn't matter.
    /// Terrain's solid surface counts for every part (observed).
    pub fn touching_parts(
        &mut self,
        dom: &mut Dom,
        part: InstanceId,
        touch_listened: bool,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::touching_parts");
        self.prepare(dom);
        if !self.parts.contains_key(&part) {
            let model = shape::world_of(dom, part).filter(|&w| shape::is_world_model(dom, w));
            let collides = dom.bool_property(part, "CanCollide").unwrap_or(true);
            let Some(model) = model.filter(|_| collides || touch_listened) else {
                return Vec::new();
            };
            let filter = Filter {
                respect_can_collide: collides,
                ..Default::default()
            };
            return self.model_parts_in_part(dom, model, part, &filter, 0, 0.0);
        }
        let collides = |p| dom.bool_property(p, "CanCollide").unwrap_or(true);
        // Parts that touch it, if any: all of them, or only colliding ones.
        let others = if collides(part) {
            Some(false)
        } else if touch_listened {
            Some(true)
        } else {
            None
        };
        let Some((shape, pose)) = shape::world_shape(dom, &mut self.saved, part) else {
            return Vec::new();
        };
        let aabb = shape.compute_aabb(&pose);
        let center = pose.translation;
        self.build_terrain_in(aabb.mins, aabb.maxs);
        // Solid terrain counts whatever the part's CanCollide, and so does
        // a part inside it (observed); water doesn't.
        let mut buried_in = None;
        let mut found: Vec<InstanceId> = Vec::new();
        for (h, co) in self
            .world
            .query_pipeline()
            .intersect_aabb_conservative(aabb)
        {
            let Some(&other) = self.colliders.get(&h) else {
                continue;
            };
            let touching = match self.terrain.material(h) {
                Some(_) if self.terrain.is_water(h) => false,
                Some(_) => {
                    let touching = overlaps(&*shape, &pose, co);
                    if !touching && overlaps_within(&*shape, &pose, co, MEETS) {
                        buried_in = Some(other);
                    }
                    touching
                }
                None => {
                    others.is_some_and(|all| other != part && (all || collides(other)))
                        && (overlaps(&*shape, &pose, co) || self.presses(part, h))
                }
            };
            if touching {
                found.push(other);
            }
        }
        // Only a piece of terrain around it that it doesn't touch asks
        // whether it's inside, which looks up from it.
        if let Some(terrain) = buried_in
            && others.is_some()
            && self.inside_terrain(center)
        {
            found.push(terrain);
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    fn presses(&self, part: InstanceId, onto: ColliderHandle) -> bool {
        let steps = self.world.integration_parameters.num_solver_iterations as f32;
        let fall = self.world.gravity.length() * self.world.integration_parameters.dt / steps;
        let mass = |collider: ColliderHandle| {
            let body = self.world.colliders.get(collider)?.parent()?;
            let body = self.world.bodies.get(body).filter(|b| b.is_dynamic())?;
            Some(body.mass())
        };
        self.world
            .narrow_phase
            .contact_pairs_with(onto)
            .any(|pair| {
                let (one, two) = (pair.collider1, pair.collider2);
                let other = if one == onto { two } else { one };
                let lighter = mass(one).into_iter().chain(mass(two)).reduce(f32::min);
                let points = pair.manifolds().iter().flat_map(|m| &m.points);
                self.colliders.get(&other) == Some(&part)
                    && lighter.is_some_and(|mass| {
                        points.map(|p| p.data.impulse).sum::<f32>() > PRESSED * mass * fall
                    })
            })
    }
}

/// How far shapes must overlap to count as touching, in studs, so faces
/// that only meet don't (measured near the origin, where float error is
/// small: 0.00018 studs of overlap didn't count, 0.0002 did, for
/// `GetPartsInPart`, `GetTouchingParts` and `ArePartsTouchingOthers` alike).
pub(crate) const OVERLAP: f32 = 1.9e-4;

const MEETS: f32 = 0.01;
const PRESSED: f32 = 0.1;

/// Whether `shape` at `pose` overlaps a collider by more than [`OVERLAP`].
pub(super) fn overlaps(shape: &dyn Shape, pose: &Pose, co: &Collider) -> bool {
    overlaps_within(shape, pose, co, 0.0)
}

/// Whether `shape` at `pose` overlaps a collider by more than [`OVERLAP`]
/// once `margin` of gap counts as overlap.
pub(super) fn overlaps_within(shape: &dyn Shape, pose: &Pose, co: &Collider, margin: f32) -> bool {
    let deep = |other: &dyn Shape| {
        parry::contact(pose, shape, co.position(), other, margin.max(0.0))
            .ok()
            .flatten()
            .is_some_and(|c| c.dist < margin - OVERLAP)
    };
    match co.shape().as_trimesh() {
        // Terrain: parry's contact query takes its triangles one at a time.
        Some(mesh) => {
            let local = shape
                .compute_aabb(&(co.position().inverse() * *pose))
                .loosened(margin.max(0.0));
            mesh.bvh()
                .intersect_aabb(&local)
                .any(|i| deep(&mesh.triangle(i)))
        }
        None => deep(co.shape()),
    }
}
