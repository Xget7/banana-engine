use crate::characters_area::AT;
use glam::Vec3;
use rook_dom::{Dom, DomError, InstanceId};
use rook_physics::joints::held_frame;
use rook_types::{CFrame, Value, Vector3};
use rustc_hash::FxHashMap;

use super::rule_settings::{Category, Setting};
use super::worn::Slot;
use super::{accessories, body, root_part};
use crate::runtime::world::World;

const OVERRIDES: [&str; 8] = [
    "HeadAccessoryOverride",
    "HairAccessoryOverride",
    "FaceAccessoryOverride",
    "NeckAccessoryOverride",
    "ShoulderAccessoryOverride",
    "FrontAccessoryOverride",
    "BackAccessoryOverride",
    "WaistAccessoryOverride",
];

const SOUND: [&str; 3] = ["Sound", "Script", "LocalScript"];
const EFFECTS: [&str; 6] = [
    "ParticleEmitter",
    "Sparkles",
    "Light",
    "Smoke",
    "Trail",
    "Fire",
];

const TOLERANCE: f32 = 1e-3;
const SMALLEST_SCALE: f32 = 0.05;
const SMALLEST_SIZE: f32 = 0.01;

#[derive(Debug, Clone, Copy)]
pub(super) struct AccessoryRules {
    limited: bool,
    shrink: bool,
    bounds: Vec3,
    sound: bool,
    effects: bool,
    emissives: bool,
    overrides: [i64; OVERRIDES.len()],
}

impl Default for AccessoryRules {
    fn default() -> Self {
        Self {
            limited: false,
            shrink: false,
            bounds: Vec3::ZERO,
            sound: true,
            effects: true,
            emissives: true,
            overrides: [-1; OVERRIDES.len()],
        }
    }
}

impl Category for AccessoryRules {
    const CLASS: &'static str = "AvatarAccessoryRules";

    fn read(&mut self, name: &str, setting: Setting) -> Option<()> {
        if let Some(i) = OVERRIDES.iter().position(|n| *n == name) {
            self.overrides[i] = setting.asset()?;
            return Some(());
        }
        match name {
            "AccessoryMode" => self.limited = setting.item()? == "CustomLimit",
            "LimitMethod" => {
                self.shrink = match setting.item()? {
                    "Remove" => false,
                    "Scale" => true,
                    _ => return None,
                }
            }
            "LimitBounds" => self.bounds = setting.percentages()?,
            "EnableSound" => self.sound = setting.bool()?,
            "EnableVFX" => self.effects = setting.bool()?,
            "EnableEmissives" => self.emissives = setting.bool()?,
            "EnableSpawnEffects" => _ = setting.bool()?,
            _ => return None,
        }
        Some(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Extent {
    low: Vec3,
    high: Vec3,
}

impl Extent {
    fn of(dom: &Dom, part: InstanceId, space: CFrame) -> Option<Self> {
        let at = space * dom.cframe_property(part, "CFrame")?;
        let reach = at.box_reach(dom.vector3_property(part, "Size")?);
        Some(Self {
            low: at.position - reach,
            high: at.position + reach,
        })
    }

    fn body(dom: &Dom, character: InstanceId, space: CFrame) -> Option<Self> {
        dom.children(character)
            .iter()
            .filter(|&&part| body::limb_name(dom, part) != "Unknown")
            .filter_map(|&part| Self::of(dom, part, space))
            .reduce(|a, b| Self {
                low: a.low.min(b.low),
                high: a.high.max(b.high),
            })
    }

    fn widened(self, percent: Vec3) -> Self {
        let margin = (self.high - self.low) * percent / 100.0;
        Self {
            low: self.low - margin,
            high: self.high + margin,
        }
    }

    fn holds(self, inner: Self) -> bool {
        inner.low.cmpge(self.low - TOLERANCE).all() && inner.high.cmple(self.high + TOLERANCE).all()
    }

    fn scale_to_hold(self, inner: Self, pivot: Vec3) -> Option<f32> {
        if !self.holds(Self {
            low: pivot,
            high: pivot,
        }) {
            return None;
        }
        let mut scale = 1.0f32;
        for axis in 0..3 {
            let above = inner.high[axis] - pivot[axis];
            let below = pivot[axis] - inner.low[axis];
            if above > 0.0 {
                scale = scale.min((self.high[axis] - pivot[axis]).max(0.0) / above);
            }
            if below > 0.0 {
                scale = scale.min((pivot[axis] - self.low[axis]).max(0.0) / below);
            }
        }
        Some(scale)
    }
}

impl AccessoryRules {
    pub(super) fn overrides(&self, r15: bool) -> impl Iterator<Item = (Slot, i64)> {
        (0u8..)
            .zip(self.overrides)
            .map(|(i, id)| (Slot::Accessory(i), id))
            .filter(move |&(_, id)| r15 && id >= 0)
    }

    pub(super) fn enforce(&self, w: &mut World, character: InstanceId) -> Result<(), DomError> {
        let dom = &mut w.dom;
        let r15 = dom
            .find_first_child_of_class(character, "Humanoid")
            .is_some_and(|h| dom.enum_item_property(h, "RigType") == Some("R15"));
        if !r15 {
            return Ok(());
        }
        if self.limited {
            let scales = &mut w.area[AT].looks.accessory_scales;
            scales.retain(|&accessory, _| !dom.is_destroyed(accessory));
            self.limit(dom, scales, character)?;
        }
        for accessory in accessories::worn(dom, character) {
            for inside in dom.descendants(accessory) {
                let silenced = !self.sound && SOUND.contains(&dom.class_name(inside));
                let dimmed = !self.effects && EFFECTS.iter().any(|class| dom.is_a(inside, class));
                if (silenced || dimmed) && !dom.is_destroyed(inside) {
                    dom.destroy(inside)?;
                }
            }
        }
        if !self.emissives {
            for skin in dom.descendants(character) {
                if dom.is_a(skin, "SurfaceAppearance") {
                    dom.set_property_by_name(skin, "EmissiveStrength", Value::Float32(0.0))?;
                }
            }
        }
        if let Some(worn) = w.area[AT].looks.put_on.get_mut(&character) {
            worn.retain(|&(_, _, instance)| !dom.is_destroyed(instance));
        }
        Ok(())
    }

    fn limit(
        &self,
        dom: &mut Dom,
        scales: &mut FxHashMap<InstanceId, f32>,
        character: InstanceId,
    ) -> Result<(), DomError> {
        let Some(space) = root_part(dom, character)
            .and_then(|root| dom.cframe_property(root, "CFrame"))
            .map(|at| at.inverse())
        else {
            return Ok(());
        };
        let Some(bounds) = Extent::body(dom, character, space) else {
            return Ok(());
        };
        let bounds = bounds.widened(self.bounds);
        for accessory in accessories::worn(dom, character) {
            let Some(handle) = accessories::handle(dom, accessory) else {
                continue;
            };
            let layered = dom
                .children(handle)
                .iter()
                .any(|&c| dom.is_a(c, "WrapLayer"));
            let Some(extent) = Extent::of(dom, handle, space) else {
                continue;
            };
            if layered || bounds.holds(extent) {
                continue;
            }
            let applied = scales.get(&accessory).copied().unwrap_or(1.0);
            let scale = self
                .shrink
                .then(|| bounds.scale_to_hold(extent, (space * pivot(dom, handle)).position))
                .flatten()
                .filter(|&scale| scale * applied >= SMALLEST_SCALE)
                .filter(|&scale| {
                    dom.vector3_property(handle, "Size")
                        .is_some_and(|size| (size * scale).min_element() >= SMALLEST_SIZE)
                });
            match scale {
                Some(scale) => {
                    shrink(dom, handle, scale)?;
                    scales.insert(accessory, scale * applied);
                }
                None => dom.destroy(accessory)?,
            }
        }
        Ok(())
    }
}

fn pivot(dom: &Dom, handle: InstanceId) -> CFrame {
    let at = dom
        .cframe_property(handle, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let own =
        accessories::weld(dom, handle).map_or(CFrame::IDENTITY, |weld| held_frame(dom, weld, "C0"));
    at * own
}

fn shrink(dom: &mut Dom, handle: InstanceId, scale: f32) -> Result<(), DomError> {
    let pivot = pivot(dom, handle).position;
    if let Some(size) = dom.vector3_property(handle, "Size") {
        dom.set_property_by_name(handle, "Size", Value::Vector3(Vector3(size * scale)))?;
    }
    if let Some(mut at) = dom.cframe_property(handle, "CFrame") {
        at.position = pivot + (at.position - pivot) * scale;
        dom.set_property_by_name(handle, "CFrame", Value::CFrame(at))?;
    }
    if let Some(weld) = accessories::weld(dom, handle)
        && let Some(mut own) = dom.cframe_property(weld, "C0")
    {
        own.position *= scale;
        dom.set_property_by_name(weld, "C0", Value::CFrame(own))?;
    }
    for child in dom.children(handle).to_vec() {
        if dom.is_a(child, "Attachment")
            && let Some(mut at) = dom.cframe_property(child, "CFrame")
        {
            at.position *= scale;
            dom.set_property_by_name(child, "CFrame", Value::CFrame(at))?;
        } else if dom.is_a(child, "SpecialMesh") {
            let own_size = dom.enum_item_property(child, "MeshType") == Some("FileMesh");
            for name in ["Scale", "Offset"] {
                if (own_size || name == "Offset")
                    && let Some(v) = dom.vector3_property(child, name)
                {
                    dom.set_property_by_name(child, name, Value::Vector3(Vector3(v * scale)))?;
                }
            }
        }
    }
    Ok(())
}
