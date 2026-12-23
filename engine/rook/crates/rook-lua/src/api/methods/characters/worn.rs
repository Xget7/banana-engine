//! What an avatar wears, by asset id: its accessories, classic clothes,
//! face and body parts, as the avatar API lists them and as a
//! HumanoidDescription's properties hold them
//! (docs/behavior/characters/looks.md).

use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;
use serde_json::Value as Json;

/// HumanoidDescription's accessory properties, each a comma-separated list
/// of asset ids (Confirmed: creator-docs HumanoidDescription.HatAccessory),
/// with the avatar API's asset type ids that go in each and the
/// `Enum.AccessoryType` item an accessory put on from it gets.
pub(crate) const ACCESSORY_SLOTS: [(&str, u64, &str); 8] = [
    ("HatAccessory", 8, "Hat"),
    ("HairAccessory", 41, "Hair"),
    ("FaceAccessory", 42, "Face"),
    ("NeckAccessory", 43, "Neck"),
    ("ShouldersAccessory", 44, "Shoulder"),
    ("FrontAccessory", 45, "Front"),
    ("BackAccessory", 46, "Back"),
    ("WaistAccessory", 47, "Waist"),
];

pub(crate) fn without_repeats(list: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for entry in list.split(',') {
        if !kept.iter().any(|k| k.trim() == entry.trim()) {
            kept.push(entry);
        }
    }
    kept.join(",")
}

/// HumanoidDescription's single-asset properties, with the avatar API's
/// asset type ids that go in each: 79 is a dynamic head, which a
/// description holds as its Head (Inference: the API lists no type 17
/// beside it).
pub(crate) const SINGLE_SLOTS: [(&str, &[u64]); 10] = [
    ("Shirt", &[11]),
    ("Pants", &[12]),
    ("GraphicTShirt", &[2]),
    ("Face", &[18]),
    ("Head", &[17, 79]),
    ("Torso", &[27]),
    ("LeftArm", &[29]),
    ("RightArm", &[28]),
    ("LeftLeg", &[30]),
    ("RightLeg", &[31]),
];

pub(crate) const LAYERED_SLOTS: [(&str, &str); 9] = [
    ("TShirtAccessory", "TShirt"),
    ("ShirtAccessory", "Shirt"),
    ("PantsAccessory", "Pants"),
    ("JacketAccessory", "Jacket"),
    ("SweaterAccessory", "Sweater"),
    ("ShortsAccessory", "Shorts"),
    ("LeftShoeAccessory", "LeftShoe"),
    ("RightShoeAccessory", "RightShoe"),
    ("DressSkirtAccessory", "DressSkirt"),
];

/// Where a worn asset goes on a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Slot {
    /// An [`ACCESSORY_SLOTS`] index.
    Accessory(u8),
    /// A [`SINGLE_SLOTS`] index.
    Single(u8),
    Layered(u8),
}

impl Slot {
    pub(crate) const SHIRT: Self = Self::Single(0);
    pub(crate) const PANTS: Self = Self::Single(1);
    pub(crate) const GRAPHIC: Self = Self::Single(2);
    pub(crate) const FACE: Self = Self::Single(3);
    pub(crate) const HEAD: Self = Self::Single(4);

    /// The description property it comes from.
    pub(crate) fn property(self) -> &'static str {
        match self {
            Self::Accessory(i) => ACCESSORY_SLOTS[usize::from(i)].0,
            Self::Single(i) => SINGLE_SLOTS[usize::from(i)].0,
            Self::Layered(i) => LAYERED_SLOTS[usize::from(i)].0,
        }
    }

    /// Whether it's a body part (the head included).
    pub(crate) fn is_body(self) -> bool {
        matches!(self, Self::Single(i) if i >= 4)
    }
}

/// The assets an avatar wears. Ids are whole numbers kept as `i64`, as
/// Roblox's are (never narrowed to a pointer-sized integer).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Worn {
    /// Each accessory property's ids, in [`ACCESSORY_SLOTS`] order.
    pub accessories: [Vec<i64>; 8],
    /// Each single-asset property's id, 0 for none, in [`SINGLE_SLOTS`]
    /// order.
    pub singles: [i64; 10],
}

impl Worn {
    /// Read the avatar API's `assets` list (`[{id, assetType: {id}}]`);
    /// types it has no slot for (animations, emotes, layered clothing)
    /// are left out.
    pub(crate) fn from_json(assets: &Json) -> Self {
        let mut worn = Self::default();
        for asset in assets.as_array().into_iter().flatten() {
            let (Some(id), Some(kind)) = (asset["id"].as_i64(), asset["assetType"]["id"].as_u64())
            else {
                continue;
            };
            if let Some(i) = ACCESSORY_SLOTS.iter().position(|s| s.1 == kind) {
                if !worn.accessories[i].contains(&id) {
                    worn.accessories[i].push(id);
                }
            } else if let Some(i) = SINGLE_SLOTS.iter().position(|s| s.1.contains(&kind)) {
                worn.singles[i] = id;
            }
        }
        worn
    }

    /// Every asset with where it goes, in slot order, so loading and
    /// putting on go the same way every run.
    pub(crate) fn assets(&self) -> Vec<(Slot, i64)> {
        let mut out = Vec::new();
        for (i, ids) in self.accessories.iter().enumerate() {
            out.extend(ids.iter().map(|&id| (Slot::Accessory(i as u8), id)));
        }
        for (i, &id) in self.singles.iter().enumerate() {
            if id != 0 {
                out.push((Slot::Single(i as u8), id));
            }
        }
        out
    }

    pub(crate) fn write(&self, dom: &mut Dom, d: InstanceId) -> Result<(), DomError> {
        for (i, ids) in self.accessories.iter().enumerate() {
            let list: Vec<String> = ids.iter().map(i64::to_string).collect();
            dom.set_property_by_name(d, ACCESSORY_SLOTS[i].0, Value::String(list.join(",")))?;
        }
        for (i, &id) in self.singles.iter().enumerate() {
            dom.set_property_by_name(d, SINGLE_SLOTS[i].0, Value::Int64(id))?;
        }
        Ok(())
    }

    pub(crate) fn read(dom: &Dom, d: InstanceId) -> Self {
        let mut worn = Self::default();
        for (i, (name, ..)) in ACCESSORY_SLOTS.iter().enumerate() {
            worn.accessories[i] = parse_list(&dom.string_property(d, name).unwrap_or_default());
        }
        for (i, (name, _)) in SINGLE_SLOTS.iter().enumerate() {
            worn.singles[i] = id_property(dom, d, name);
        }
        worn
    }
}

/// An asset or user id property, 0 when unset. An `int64` is read as it
/// is: through `f64` an id past 2^53 would change.
pub(crate) fn id_property(dom: &Dom, id: InstanceId, name: &str) -> i64 {
    dom.read_by_name(id, name, |v| match v {
        Value::Int64(n) => Some(*n),
        v => v.as_number().map(rook_types::int64),
    })
    .unwrap_or(0)
}

/// An accessory property's ids: whole numbers between commas, the rest
/// (blanks, words, repeats) skipped. Inference: Studio's own parsing of
/// bad lists isn't documented.
fn parse_list(list: &str) -> Vec<i64> {
    let mut ids = Vec::new();
    for id in list.split(',').filter_map(|s| s.trim().parse::<i64>().ok()) {
        if id > 0 && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    /// User 1's answer as the avatar API gave it on 2026-12-12 (its
    /// animations and mood left out by having no slot).
    #[test]
    fn the_avatar_api_lists_what_is_worn() {
        let assets = serde_json::json!([
            {"id": 301811432, "assetType": {"id": 12, "name": "Pants"}},
            {"id": 607702162, "assetType": {"id": 8, "name": "Hat"}},
            {"id": 607785314, "assetType": {"id": 11, "name": "Shirt"}},
            {"id": 2510230574u64, "assetType": {"id": 48, "name": "ClimbAnimation"}},
            {"id": 10638267973u64, "assetType": {"id": 79, "name": "DynamicHead"}},
            {"id": 12995014400u64, "assetType": {"id": 29, "name": "LeftArm"}},
            {"id": 12995020128u64, "assetType": {"id": 27, "name": "Torso"}},
            {"id": 1, "assetType": {"id": 8}},
            {"id": 1, "assetType": {"id": 8}},
            {"assetType": {"id": 8}},
        ]);
        let worn = Worn::from_json(&assets);
        assert_eq!(worn.accessories[0], [607702162, 1]);
        assert_eq!(
            worn.singles[..6],
            [607785314, 301811432, 0, 0, 10638267973, 12995020128]
        );
        assert_eq!(worn.singles[6], 12995014400);
        assert_eq!(
            worn.assets()[..3],
            [
                (Slot::Accessory(0), 607702162),
                (Slot::Accessory(0), 1),
                (Slot::SHIRT, 607785314)
            ]
        );
    }

    #[test]
    fn accessory_lists_keep_whole_ids_once() {
        assert_eq!(
            parse_list(" 5, 6,,x,5,-3, 9007199254740993"),
            [5, 6, 9007199254740993]
        );
    }
}
