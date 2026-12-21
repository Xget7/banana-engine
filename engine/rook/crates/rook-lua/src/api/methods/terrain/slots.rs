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
use crate::types::{LColor3, enums};

use super::{enum_id, material_arg};

/// The slots the voxel grid can hold: Air, Water and the default materials.
const GRID_SLOTS: usize = 23;
const SLOT_COUNT: usize = 64;
/// Air and Water, which a script cannot configure.
const RESERVED: usize = 2;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    pub material: Material,
    pub variant: String,
    pub color: Color3,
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

/// Every Terrain's material slots, by instance.
#[derive(Debug, Default)]
pub(crate) struct MaterialSlots {
    by_terrain: FxHashMap<InstanceId, Slots>,
}

impl MaterialSlots {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.by_terrain.remove(&id);
    }

    /// What `GetMaterialSlot` reports: a slot a script set, else the grid's
    /// own slot, unless it was freed.
    pub(crate) fn current(&self, dom: &Dom, terrain: InstanceId, index: usize) -> Option<Slot> {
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

    fn set(&mut self, terrain: InstanceId, index: usize, slot: Slot) {
        let slots = self.by_terrain.entry(terrain).or_default();
        slots.set[index] = Some(slot);
        slots.freed[index] = false;
    }

    fn reset(&mut self, terrain: InstanceId, index: usize) {
        let slots = self.by_terrain.entry(terrain).or_default();
        slots.set[index] = None;
        slots.freed[index] = true;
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
/// is checked against `lowest` to 63.
fn slot_index(a: &Args, lowest: usize) -> ApiResult<usize> {
    let out_of_range = || ScriptError("slotIndex is out of range".into());
    let value = match a.get(0) {
        LuaValue::Boolean(b) => f64::from(u8::from(*b)),
        v => number_of(v).ok_or_else(|| a.cast_error(0, "int"))?,
    };
    if !value.is_finite() {
        return Err(out_of_range());
    }
    let n = value.round();
    if n < lowest as f64 || n >= SLOT_COUNT as f64 {
        return Err(out_of_range());
    }
    Ok(n as usize)
}

pub(super) fn get_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = slot_index(a, 0)?;
    let Some(slot) = with_world(lua, |w| w.material_slots.current(&w.dom, this, index)) else {
        // An empty slot returns no values at all: one nil would make
        // `select('#', ...)` report 1 (measured).
        return Outcome::ret(lua, ());
    };
    let material = enums::push_item(lua, enum_id("Material"), slot.material.value())?;
    Outcome::ret(lua, (material, slot.variant, LColor3(slot.color)))
}

pub(super) fn set_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = slot_index(a, RESERVED)?;
    let material = material_arg(lua, a, 1)?;
    let terrain = TerrainMaterial::from_material(material)
        .ok_or_else(|| ScriptError("Invalid terrain material".into()))?;
    if matches!(terrain, TerrainMaterial::Air | TerrainMaterial::Water) {
        return Err(ScriptError("Unsupported terrain material".into()));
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
                "MaterialVariant '{variant}' for material '{}' was not found in MaterialService",
                material.name()
            )));
        }
    }
    with_world(lua, |w| {
        w.material_slots.set(
            this,
            index,
            Slot {
                material,
                variant,
                color,
            },
        );
    });
    Outcome::ret(lua, ())
}

pub(super) fn reset_material_slot(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = slot_index(a, RESERVED)?;
    with_world(lua, |w| w.material_slots.reset(this, index));
    Outcome::ret(lua, ())
}
