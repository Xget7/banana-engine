//! WorldModels' queries (docs/behavior/physics/queries.md#worldmodels):
//! each WorldModel is a world of its own. Its `Raycast`, shape casts and
//! overlaps find only the parts whose nearest WorldRoot it is (not those
//! of a WorldModel inside it), nothing simulates them, and Workspace's
//! queries never see them (`shape::in_workspace_world`).
//!
//! A WorldModel's parts and their shapes are gathered when it's first
//! queried and kept until something in it changes, as a scene keeps its
//! query structure between queries: the journal Physics reads anyway
//! marks the WorldModel a change is in, and only that one is gathered
//! again. A WorldModel holds a model or two for a ViewportFrame, so its
//! queries test its parts' boxes one by one.

use rustc_hash::FxHashMap;

use glam::Vec3;
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rapier3d::parry::query as parry;
use rapier3d::prelude::*;
use rook_dom::{Change, Dom, InstanceId};
use rook_types::CFrame;

use super::casts::PreparedSweep;
use super::filter::Accepting;
use super::{
    CastShape, Filter, Hit, MAX_RAY_LENGTH, OVERLAP, Region, Sweep, hit_position, surface_normal,
};
use crate::Physics;
use crate::contacts::groups::CollisionGroups;
use crate::shape::{self, is_part, is_world_model};

/// The WorldModels queried so far, with their parts as last gathered
/// (`None` once something in one changed).
#[derive(Debug, Default)]
pub(crate) struct WorldModels {
    worlds: FxHashMap<InstanceId, Option<Vec<Placed>>>,
}

#[derive(Debug)]
struct Placed {
    part: InstanceId,
    shape: SharedShape,
    pose: Pose,
    aabb: Aabb,
}

impl WorldModels {
    /// Mark the WorldModels `change` touches as changed: the one an
    /// instance is in, those a moved instance came from and went to, and
    /// a WorldModel moved itself; forget freed ones.
    pub(crate) fn note(&mut self, dom: &Dom, change: &Change) {
        if self.worlds.is_empty() {
            return;
        }
        match change {
            Change::Property { id, .. } => self.mark(dom, dom.ancestors(*id)),
            Change::Reparented {
                id,
                old_ancestors,
                new_ancestors,
                ..
            } => {
                self.mark(dom, old_ancestors.iter().copied());
                self.mark(dom, new_ancestors.iter().copied());
                if let Some(gathered) = self.worlds.get_mut(id) {
                    *gathered = None;
                }
            }
            Change::Collected(id) => {
                self.worlds.remove(id);
            }
            _ => {}
        }
    }

    /// Mark the nearest WorldModel among `ancestors` (nearest first), if
    /// it was queried.
    fn mark(&mut self, dom: &Dom, ancestors: impl Iterator<Item = InstanceId>) {
        for a in ancestors {
            if let Some(gathered) = self.worlds.get_mut(&a) {
                *gathered = None;
                return;
            }
            if dom.class_name(a) == "Workspace" || is_world_model(dom, a) {
                return;
            }
        }
    }
}

/// What a query in a WorldModel reads: its parts, and what decides which
/// it accepts.
struct InModel<'a> {
    parts: &'a [Placed],
    accepting: Accepting<'a>,
}

impl Physics {
    /// Bring the world up to the DOM, and gather WorldModel `model`'s
    /// parts again if anything in it changed.
    fn gather(&mut self, dom: &mut Dom, model: InstanceId) {
        self.prepare(dom);
        let gathered = self.world_models.worlds.entry(model).or_default();
        if gathered.is_some() {
            return;
        }
        let mut parts = Vec::new();
        let mut stack: Vec<InstanceId> = dom.children(model).iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            // A WorldModel inside is a world of its own (observed).
            if is_world_model(dom, id) {
                continue;
            }
            if is_part(dom, id)
                && let Some((shape, pose)) = shape::world_shape(dom, &mut self.saved, id)
            {
                let aabb = shape.compute_aabb(&pose);
                parts.push(Placed {
                    part: id,
                    shape,
                    pose,
                    aabb,
                });
            }
            stack.extend(dom.children(id).iter().rev());
        }
        *gathered = Some(parts);
    }

    /// WorldModel `model`'s parts (gathered first) and `filter` for them;
    /// `None` while it's out of the DataModel, where its queries find
    /// nothing (observed).
    fn in_model<'a>(
        &'a self,
        dom: &'a Dom,
        model: InstanceId,
        filter: &'a Filter,
    ) -> Option<InModel<'a>> {
        if !dom.is_ancestor_of(dom.root(), model) {
            return None;
        }
        let parts = self.world_models.worlds.get(&model)?.as_deref()?;
        // UseWorkspaceCollisionGroups makes the model read Workspace's
        // current groups for queries; its own state stays separate for
        // the WorldRoot collision-group methods.
        let groups = if dom.bool_property(model, "UseWorkspaceCollisionGroups") == Some(true) {
            self.groups.clone()
        } else {
            CollisionGroups::read_world(dom, model)
        };
        let accepting = Accepting::new_owned(filter, dom, self.props.as_ref()?, groups);
        Some(InModel { parts, accepting })
    }

    /// [`Physics::raycast`] in WorldModel `model`.
    pub fn model_raycast(
        &mut self,
        dom: &mut Dom,
        model: InstanceId,
        origin: Vec3,
        direction: Vec3,
        filter: &Filter,
    ) -> Option<Hit> {
        profiling::scope!("Physics::model_raycast");
        self.gather(dom, model);
        let dom = &*dom;
        let length = direction.length();
        if !length.is_finite() || length <= 0.0 || !origin.is_finite() {
            return None;
        }
        let dir = direction / length;
        let max = length.min(MAX_RAY_LENGTH);
        let ray = Ray::new(origin, dir);
        let m = self.in_model(dom, model, filter)?;
        let mut best: Option<(&Placed, RayIntersection)> = None;
        for p in m.parts {
            let reach = best.as_ref().map_or(max, |(_, hit)| hit.time_of_impact);
            if p.aabb.cast_local_ray(&ray, reach, true).is_none() || !m.accepting.accepts(p.part) {
                continue;
            }
            // A part the ray starts inside (or on) is skipped, as in
            // Workspace.
            if (p.shape)
                .cast_ray(&p.pose, &ray, max, true)
                .is_some_and(|t| t <= 0.0)
            {
                continue;
            }
            if let Some(hit) = p.shape.cast_ray_and_get_normal(&p.pose, &ray, reach, true) {
                best = Some((p, hit));
            }
        }
        let (p, hit) = best?;
        let distance = hit.time_of_impact;
        Some(Hit {
            part: p.part,
            position: hit_position(dom, p.part, (origin, dir), distance),
            normal: surface_normal(hit.normal),
            distance,
            material: dom.enum_property(p.part, "Material").unwrap_or(0),
        })
    }

    /// [`Physics::shapecast`] in WorldModel `model`.
    pub fn model_shapecast(
        &mut self,
        dom: &mut Dom,
        model: InstanceId,
        cast: CastShape,
        cframe: CFrame,
        direction: Vec3,
        filter: &Filter,
    ) -> Option<Hit> {
        self.model_sweep(dom, model, &Sweep::new(cast, cframe, direction), filter)
    }

    /// A part or primitive swept through one isolated WorldModel.
    pub fn model_sweep(
        &mut self,
        dom: &mut Dom,
        model: InstanceId,
        sweep: &Sweep,
        filter: &Filter,
    ) -> Option<Hit> {
        profiling::scope!("Physics::model_shapecast");
        self.gather(dom, model);
        let cast = self.prepare_sweep(dom, sweep)?;
        let m = self.in_model(dom, model, filter)?;
        let mut best: Option<Hit> = None;
        let mut reach = cast.length;
        for p in m.parts {
            if Some(p.part) == cast.source
                || !p.aabb.intersects(&cast.bounds)
                || !m.accepting.accepts(p.part)
            {
                continue;
            }
            if let Some((distance, position, normal)) = cast.hit(&p.pose, &*p.shape, reach) {
                if let Some(hit) = &best
                    && !PreparedSweep::nearer(dom, distance, p.part, hit.distance, hit.part)
                {
                    continue;
                }
                reach = cast.limit(distance);
                best = Some(Hit {
                    part: p.part,
                    position,
                    normal: surface_normal(normal),
                    distance,
                    material: dom.enum_property(p.part, "Material").unwrap_or(0),
                });
            }
        }
        best
    }

    /// [`Physics::parts_in_bounds`] in WorldModel `model`.
    pub fn model_parts_in_bounds(
        &mut self,
        dom: &mut Dom,
        model: InstanceId,
        region: Region,
        filter: &Filter,
        max: usize,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::model_parts_in_bounds");
        self.gather(dom, model);
        let dom = &*dom;
        let (shape, pose) = region.shape();
        let aabb = shape.compute_aabb(&pose);
        let Some(m) = self.in_model(dom, model, filter) else {
            return Vec::new();
        };
        let found = (m.parts.iter())
            .filter(|p| {
                m.accepting.accepts(p.part)
                    && shape::world_box(dom, p.part).is_some_and(|(b, at)| {
                        b.compute_aabb(&at).intersects(&aabb)
                            && parry::intersection_test(&pose, &*shape, &at, &*b)
                                .is_ok_and(|t| t.intersecting)
                    })
            })
            .map(|p| p.part);
        sorted(found, max)
    }

    /// [`Physics::parts_in_part`] in WorldModel `model`.
    pub fn model_parts_in_part(
        &mut self,
        dom: &mut Dom,
        model: InstanceId,
        part: InstanceId,
        filter: &Filter,
        max: usize,
        tolerance: f32,
    ) -> Vec<InstanceId> {
        profiling::scope!("Physics::model_parts_in_part");
        self.gather(dom, model);
        let Some((shape, pose)) = shape::world_shape(dom, &mut self.saved, part) else {
            return Vec::new();
        };
        let dom = &*dom;
        let aabb = shape.compute_aabb(&pose).loosened(tolerance.max(0.0));
        let Some(m) = self.in_model(dom, model, filter) else {
            return Vec::new();
        };
        let found = (m.parts.iter())
            .filter(|p| {
                p.part != part
                    && p.aabb.intersects(&aabb)
                    && m.accepting.accepts(p.part)
                    && parry::contact(&pose, &*shape, &p.pose, &*p.shape, tolerance.max(0.0))
                        .ok()
                        .flatten()
                        .is_some_and(|c| c.dist < tolerance - OVERLAP)
            })
            .map(|p| p.part);
        sorted(found, max)
    }
}

/// `found` in id order, as Workspace's overlaps are, at most `max` (0:
/// all).
fn sorted(found: impl Iterator<Item = InstanceId>, max: usize) -> Vec<InstanceId> {
    let mut found: Vec<InstanceId> = found.collect();
    found.sort_unstable();
    if max > 0 {
        found.truncate(max);
    }
    found
}
