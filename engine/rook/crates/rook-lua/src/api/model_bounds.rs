use std::cell::RefCell;

use rook_dom::{Change, InstanceId};
use rook_types::{CFrame, Value, Vector3};
use rustc_hash::FxHashMap;

use crate::api::properties::{cframe, part_cframe, part_ids};
use crate::runtime::world::World;

pub fn parts_of(w: &World, model: InstanceId) -> Vec<InstanceId> {
    w.dom
        .descendants(model)
        .into_iter()
        .filter(|d| w.dom.is_a_class(*d, part_ids().class))
        .collect()
}

#[derive(Default, Debug)]
pub(crate) struct ModelTurns(RefCell<FxHashMap<InstanceId, (u64, InstanceId)>>);

impl ModelTurns {
    fn pick(&self, w: &World, model: InstanceId) -> Option<InstanceId> {
        let journal = w.dom.journal();
        let mut picks = self.0.borrow_mut();
        let kept = picks.get(&model).copied().filter(|&(seen, _)| {
            !(seen..journal.end())
                .filter_map(|at| journal.get(at))
                .any(|change| moves_within(change, model))
        });
        let part = kept.map(|(_, part)| part).or_else(|| widest_part(w, model));
        match part {
            Some(part) => picks.insert(model, (journal.end(), part)),
            None => picks.remove(&model),
        };
        part
    }

    pub(crate) fn note_change(&mut self, change: &Change) {
        if matches!(change, Change::Reparented { .. }) {
            self.0
                .get_mut()
                .retain(|model, _| !moves_within(change, *model));
        }
    }

    pub(crate) fn forget(&mut self, model: InstanceId) {
        self.0.get_mut().remove(&model);
    }
}

fn moves_within(change: &Change, model: InstanceId) -> bool {
    matches!(change, Change::Reparented { old_ancestors, new_ancestors, .. }
        if old_ancestors.contains(&model) || new_ancestors.contains(&model))
}

fn widest_part(w: &World, model: InstanceId) -> Option<InstanceId> {
    let mut widest: Option<(InstanceId, f32)> = None;
    for part in parts_of(w, model) {
        let size = (w.dom)
            .read_property(part, part_ids().size, Value::as_vector3)
            .unwrap_or(glam::Vec3::ONE);
        let reach = part_cframe(w, part).box_reach(size);
        let area = reach.x * reach.z;
        if widest.is_none_or(|(_, most)| area > most * (1.0 + 1e-6)) {
            widest = Some((part, area));
        }
    }
    widest.map(|(part, _)| part)
}

pub fn primary_part(w: &World, model: InstanceId) -> Option<InstanceId> {
    match w.dom.ref_property(model, "PrimaryPart") {
        Some(id) => w.dom.get(id).is_some().then_some(id),
        None => None,
    }
}

/// `PVInstance:GetPivot` for a part is `CFrame * PivotOffset`; a model
/// with a PrimaryPart pivots on that part, whatever its stored pivot says
/// (measured in Studio 0.744: `WorldPivot` still reads the stored one).
pub fn pivot_of(w: &World, id: InstanceId) -> CFrame {
    if w.dom.is_a(id, "BasePart") {
        let offset = w
            .dom
            .cframe_property(id, "PivotOffset")
            .unwrap_or(CFrame::IDENTITY);
        return cframe(w, id) * offset;
    }
    if let Some(primary) = primary_part(w, id) {
        return pivot_of(w, primary);
    }
    match w.dom.optional_cframe_property(id, "WorldPivotData") {
        Some(c) => c,
        None => bounding_box(w, id).0,
    }
}

/// Bounds of a model's parts as (center, size), in a box turned to the
/// primary part's orientation, else to the saved pivot's, else to the world
/// axes (Confirmed: creator-docs and Studio; the pivot's observed in Studio
/// 0.742 on an archived spinning light, whose script turns it about
/// `GetModelCFrame()`'s X axis).
pub fn bounding_box(w: &World, model: InstanceId) -> (CFrame, Vector3) {
    let turn = match primary_part(w, model) {
        Some(p) => Some(cframe(w, p)),
        None => (w.dom.optional_cframe_property(model, "WorldPivotData"))
            .or_else(|| w.model_turns.pick(w, model).map(|p| part_cframe(w, p))),
    };
    let basis = match turn {
        Some(c) => CFrame {
            position: glam::Vec3::ZERO,
            ..c
        },
        None => CFrame::IDENTITY,
    };
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for part in parts_of(w, model) {
        let c = basis.to_object_space(part_cframe(w, part));
        let size = (w.dom)
            .read_property(part, part_ids().size, Value::as_vector3)
            .unwrap_or(glam::Vec3::ONE);
        let extent = c.box_reach(size);
        min = min.min(c.position - extent);
        max = max.max(c.position + extent);
    }
    if min.x > max.x {
        let pivot = w.dom.optional_cframe_property(model, "WorldPivotData");
        return (pivot.unwrap_or(CFrame::IDENTITY), Vector3::ZERO);
    }
    let center = basis.to_world_space(CFrame::from_position((min + max) * 0.5));
    (center, Vector3(max - min))
}
