//! Material slots: `GetMaterialSlot`, `SetMaterialSlot` and
//! `ResetMaterialSlot` (`docs/behavior/terrain/material-slots.md`).
//!
//! Slots 0 to 22 are the voxel grid's own materials, so they read from the
//! grid's material list and from `MaterialColors`. A script's
//! `SetMaterialSlot` is kept beside them, per Terrain. Slots 23 to 63 have
//! no voxel storage yet.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_terrain::TerrainMaterial;
use rook_types::{Color3, Material, MaterialSet};
use rustc_hash::FxHashMap;

use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::space_area::SPACE;
use crate::types::{LColor3, enums};

use super::{enum_id, material_arg};

/// The slots the voxel grid can hold: Air, Water and the default materials.
const GRID_SLOTS: usize = 23;
const SLOT_COUNT: usize = 64;
/// Air and Water, which a script cannot configure.
const RESERVED: usize = 2;

#[derive(Debug, Clone, PartialEq)]
struct Slot {
    material: Material,
    variant: String,
    color: Color3,
}

#[derive(Debug, Clone)]
struct Slots {
    set: [Option<Slot>; SLOT_COUNT],
    /// A slot `ResetMaterialSlot` freed: `GetMaterialSlot` is nil, but a
    /// voxel may still name it, as Roblox keeps a freed slot writable.
    freed: [bool; SLOT_COUNT],
}

impl Default for Slots {
    fn default() -> Self {
        Self {
            set: std::array::from_fn(|_| None),
            freed: [false; SLOT_COUNT],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialSlotChange {
    pub terrain: InstanceId,
    index: usize,
    slot: Option<Slot>,
}

/// Every Terrain's material slots, by instance.
#[derive(Debug, Default)]
pub(crate) struct MaterialSlots {
    by_terrain: FxHashMap<InstanceId, Slots>,
    changes: Vec<MaterialSlotChange>,
}

impl MaterialSlots {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.by_terrain.remove(&id);
        self.changes.retain(|c| c.terrain != id);
    }

    pub(crate) fn take_changes(&mut self) -> Vec<MaterialSlotChange> {
        std::mem::take(&mut self.changes)
    }

    pub(crate) fn all(&self) -> Vec<MaterialSlotChange> {
        let mut all: Vec<_> = (self.by_terrain.iter())
            .flat_map(|(&terrain, slots)| {
                let touched =
                    move |&index: &usize| slots.set[index].is_some() || slots.freed[index];
                (0..SLOT_COUNT)
                    .filter(touched)
                    .map(move |index| MaterialSlotChange {
                        terrain,
                        index,
                        slot: slots.set[index].clone(),
                    })
            })
            .collect();
        all.sort_by_key(|c| (c.terrain, c.index));
        all
    }

    pub(crate) fn apply(&mut self, change: MaterialSlotChange) {
        let slots = self.by_terrain.entry(change.terrain).or_default();
        slots.freed[change.index] = change.slot.is_none();
        slots.set[change.index] = change.slot;
    }

    /// What `GetMaterialSlot` reports: a slot a script set, else the grid's
    /// own slot, unless it was freed.
    fn current(&self, dom: &Dom, terrain: InstanceId, index: usize) -> Option<Slot> {
        if let Some(slots) = self.by_terrain.get(&terrain) {
            if let Some(slot) = &slots.set[index] {
                return Some(slot.clone());
            }
            if slots.freed[index] {
                return None;
            }
        }
        (index < GRID_SLOTS).then(|| grid_slot(dom, terrain, index))
    }

    fn change(&mut self, change: MaterialSlotChange, replicates: bool) {
        if replicates {
            self.changes
                .retain(|c| (c.terrain, c.index) != (change.terrain, change.index));
            self.changes.push(change.clone());
        }
        self.apply(change);
    }
}

/// A grid slot's base material and its current color tint.
fn grid_slot(dom: &Dom, terrain: InstanceId, index: usize) -> Slot {
    let material = TerrainMaterial::from_index(index as u8).unwrap_or_default();
    let colors = dom.material_colors_property(terrain, "MaterialColors");
    let color = material
        .color(colors.as_ref(), MaterialSet::Materials2022)
        .map_or_else(|| Color3::new(0.0, 0.0, 0.0), Color3::from);
    Slot {
        material: material.material(),
        variant: String::new(),
        color,
    }
}

/// A `slotIndex` argument, cast to an integer as Roblox casts `int`: numbers
/// and numeric strings round to nearest with ties away from zero, and
/// booleans become 1 and 0 (measured in Studio 0.751.0.7511598). The result
/// is checked against 0 to 63.
fn slot_index(a: &Args) -> ApiResult<usize> {
    let out_of_range = || ScriptError("slotIndex is out of range".into());
    let value = match a.get(0) {
        LuaValue::Boolean(b) => f64::from(u8::from(*b)),
        v => number_of(v).ok_or_else(|| a.cast_error(0, "int"))?,
    };
    if !value.is_finite() {
        return Err(out_of_range());
    }
    let n = value.round();
    if n < 0.0 || n >= SLOT_COUNT as f64 {
        return Err(out_of_range());
    }
    Ok(n as usize)
}

fn configurable_slot(a: &Args, verb: &str) -> ApiResult<usize> {
    let index = slot_index(a)?;
    if index < RESERVED {
        return Err(ScriptError(format!("Air and water slots cannot be {verb}")));
    }
    Ok(index)
}

fn change_slot(lua: &Lua, terrain: InstanceId, index: usize, slot: Option<Slot>) {
    with_world(lua, |w| {
        let replicates = !w.is_client;
        w.area[SPACE].material_slots.change(
            MaterialSlotChange {
                terrain,
                index,
                slot,
            },
            replicates,
        );
    });
}

pub(super) fn get_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = slot_index(a)?;
    let Some(slot) = with_world(lua, |w| {
        w.area[SPACE].material_slots.current(&w.dom, this, index)
    }) else {
        // An empty slot returns no values at all: one nil would make
        // `select('#', ...)` report 1 (measured).
        return Outcome::ret(lua, ());
    };
    let material = enums::push_item(lua, enum_id("Material"), slot.material.value())?;
    Outcome::ret(lua, (material, slot.variant, LColor3(slot.color)))
}

pub(super) fn set_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = configurable_slot(a, "set")?;
    let material = material_arg(lua, a, 1)?;
    let terrain = TerrainMaterial::from_material(material)
        .ok_or_else(|| ScriptError("baseMaterial is not a terrain material".into()))?;
    if matches!(terrain, TerrainMaterial::Air | TerrainMaterial::Water) {
        return Err(ScriptError(
            "Custom air and water slots cannot be set".into(),
        ));
    }
    let variant = a.string(2)?;
    let color = a.userdata::<LColor3>(3, "Color3")?.0;
    if !variant.is_empty() {
        let found = with_world(lua, |w| {
            let service = w.dom.find_service("MaterialService")?;
            rook_physics::contacts::materials::find_variant(&w.dom, service, material, &variant)
        });
        if found.is_none() {
            return Err(ScriptError(format!(
                "MaterialVariant '{variant}' not found for the specified base material"
            )));
        }
    }
    let slot = Slot {
        material,
        variant,
        color,
    };
    change_slot(lua, this, index, Some(slot));
    Outcome::ret(lua, ())
}

pub(super) fn reset_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = configurable_slot(a, "reset")?;
    change_slot(lua, this, index, None);
    Outcome::ret(lua, ())
}
