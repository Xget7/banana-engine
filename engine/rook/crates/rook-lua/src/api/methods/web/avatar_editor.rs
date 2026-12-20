//! AvatarEditorService's local members: the AvatarAssetType to
//! AccessoryType mapping and the HumanoidDescription transformations that
//! need no web request. Inventory, catalog, favorites, outfits and the
//! player prompts stay unimplemented: they need a signed-in session.
//! See `docs/behavior/characters/avatar-editor.md`.

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::database;
use rook_types::{Color3, Value};
use rustc_hash::FxHashMap;
use serde_json::Value as Json;

use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::{Args, cast_error};
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::types::enums::enum_item;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "AvatarEditorService" {
        return None;
    }
    Some(match name {
        "GetAccessoryType" => get_accessory_type,
        "ConformToAvatarRules" | "ConformToAvatarRulesAsync" => conform,
        "CheckApplyDefaultClothing" | "CheckApplyDefaultClothingAsync" => check_default_clothing,
        _ => return None,
    })
}

/// The accessory slot an AvatarAssetType occupies (Creator Hub
/// AvatarEditorService:GetAccessoryType). Asset types that aren't
/// accessories map to Unknown.
fn accessory_type(asset_type: &str) -> &'static str {
    match asset_type {
        "Hat" => "Hat",
        "HairAccessory" => "Hair",
        "FaceAccessory" => "Face",
        "NeckAccessory" => "Neck",
        "ShoulderAccessory" => "Shoulder",
        "FrontAccessory" => "Front",
        "BackAccessory" => "Back",
        "WaistAccessory" => "Waist",
        "TShirtAccessory" => "TShirt",
        "ShirtAccessory" => "Shirt",
        "PantsAccessory" => "Pants",
        "JacketAccessory" => "Jacket",
        "SweaterAccessory" => "Sweater",
        "ShortsAccessory" => "Shorts",
        "LeftShoeAccessory" => "LeftShoe",
        "RightShoeAccessory" => "RightShoe",
        "DressSkirtAccessory" => "DressSkirt",
        "EyebrowAccessory" => "Eyebrow",
        "EyelashAccessory" => "Eyelash",
        _ => "Unknown",
    }
}

/// `AvatarEditorService:GetAccessoryType(avatarAssetType)`: an enum item to
/// enum item mapping that performs no web request.
fn get_accessory_type(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let asset = a.enum_value(lua, 0, "AvatarAssetType")?;
    let asset_name = database()
        .enum_by_name("AvatarAssetType")
        .and_then(|e| e.item_name(asset))
        .unwrap_or("Unknown");
    let slot = accessory_type(asset_name);
    let value = database()
        .enum_by_name("AccessoryType")
        .and_then(|e| e.item_value(slot))
        .unwrap_or(0);
    Outcome::ret(lua, enum_item(lua, "AccessoryType", value)?)
}

/// One body scale's local limit. The ranges are AvatarBodyRules'
/// documented CustomBuild defaults; DepthScale has no documented range
/// there, so it uses WidthScale's (Inference).
#[derive(Clone, Copy)]
struct ScaleRule {
    property: &'static str,
    min: f32,
    max: f32,
    default: f32,
}

const SCALE_RULES: [ScaleRule; 6] = [
    ScaleRule {
        property: "HeightScale",
        min: 0.9,
        max: 1.05,
        default: 1.0,
    },
    ScaleRule {
        property: "WidthScale",
        min: 0.7,
        max: 1.0,
        default: 1.0,
    },
    ScaleRule {
        property: "DepthScale",
        min: 0.7,
        max: 1.0,
        default: 1.0,
    },
    ScaleRule {
        property: "HeadScale",
        min: 0.95,
        max: 1.0,
        default: 1.0,
    },
    ScaleRule {
        property: "BodyTypeScale",
        min: 0.0,
        max: 1.0,
        default: 0.3,
    },
    ScaleRule {
        property: "ProportionScale",
        min: 0.0,
        max: 1.0,
        default: 1.0,
    },
];

/// The avatar editor's scales are set in hundredths.
const SCALE_INCREMENT: f32 = 0.01;

impl ScaleRule {
    /// Clamp to the range and snap to the increment, counted from the
    /// minimum. A value that isn't a finite number falls back to the
    /// documented default.
    fn conform(self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.default;
        }
        let steps = ((value - self.min) / SCALE_INCREMENT).round();
        (self.min + steps * SCALE_INCREMENT).clamp(self.min, self.max)
    }
}

/// HumanoidDescription's rigid accessory properties, with how many of each
/// a local avatar may wear. These are Rook's local limits, not measured
/// platform values; the hat slot is the only one that takes more than one.
const ACCESSORY_LIMITS: [(&str, usize); 8] = [
    ("HatAccessory", 3),
    ("HairAccessory", 1),
    ("FaceAccessory", 1),
    ("NeckAccessory", 1),
    ("ShouldersAccessory", 1),
    ("FrontAccessory", 1),
    ("BackAccessory", 1),
    ("WaistAccessory", 1),
];

/// How many layered accessories of one AccessoryType are kept.
const LAYERED_LIMIT: usize = 1;

const BODY_COLORS: [&str; 6] = [
    "HeadColor",
    "TorsoColor",
    "LeftArmColor",
    "RightArmColor",
    "LeftLegColor",
    "RightLegColor",
];

/// Rook's local threshold for "body colors are too similar": the CIE76
/// just-noticeable difference. Roblox's own value is platform data.
const MINIMUM_DELTA_E: f32 = 3.0;

/// The classic shirt and pants a local session applies as default
/// clothing. No default clothing assets are available offline, so none is
/// applied and CheckApplyDefaultClothing answers nil.
const DEFAULT_CLOTHING: Option<(i64, i64)> = None;

fn description_arg(lua: &Lua, a: &Args) -> ApiResult<InstanceId> {
    let value = a.get(0);
    if value.is_nil() {
        return Err(a.missing(0));
    }
    if !matches!(value, mlua::Value::UserData(_)) {
        return Err(cast_error(value, "HumanoidDescription"));
    }
    let id = a.instance(0)?;
    if with_world(lua, |w| w.dom.is_a(id, "HumanoidDescription")) {
        Ok(id)
    } else {
        Err(cast_error(value, "HumanoidDescription"))
    }
}

/// `AvatarEditorService:ConformToAvatarRules(Async)(humanoidDescription)`:
/// a detached copy with scales clamped to the local rules, accessory counts
/// trimmed and default clothing applied when needed. The original is not
/// changed.
fn conform(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = description_arg(lua, a)?;
    let copy = mutate(lua, |w| {
        let dom = &mut w.dom;
        let copy = dom.copy_instance(description);
        conform_description(dom, copy)?;
        Ok(copy)
    })?;
    ret_instance(lua, Some(copy))
}

fn conform_description(dom: &mut Dom, d: InstanceId) -> Result<(), DomError> {
    for rule in &SCALE_RULES {
        let value = dom.float_property(d, rule.property).unwrap_or(rule.default);
        dom.set_property_by_name(d, rule.property, Value::Float32(rule.conform(value)))?;
    }
    trim_rigid(dom, d)?;
    trim_layered(dom, d)?;
    if let Some((shirt, pants)) = DEFAULT_CLOTHING
        && default_clothing_needed(dom, d)
    {
        set_classic(dom, d, shirt, pants)?;
    }
    Ok(())
}

/// An accessory property's asset ids: positive whole numbers, without
/// repeats. Bad entries are skipped the way the avatar API reads them.
fn parse_ids(text: &str) -> Vec<i64> {
    let mut ids = Vec::new();
    for id in text.split(',').filter_map(|s| s.trim().parse::<i64>().ok()) {
        if id > 0 && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

fn trim_rigid(dom: &mut Dom, d: InstanceId) -> Result<(), DomError> {
    for (name, limit) in ACCESSORY_LIMITS {
        let Some(text) = dom.string_property(d, name) else {
            continue;
        };
        let ids = parse_ids(&text);
        if ids.len() > limit {
            let kept = ids[..limit]
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            dom.set_property_by_name(d, name, Value::String(kept))?;
        }
    }
    Ok(())
}

fn blob_accessory_type(item: &Json) -> Option<&'static str> {
    let e = database().enum_by_name("AccessoryType")?;
    let field = item
        .get("AccessoryType")
        .or_else(|| item.get("accessoryType"))?;
    let value = match field {
        Json::String(name) => e.item_value(name),
        Json::Number(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()),
        _ => None,
    }?;
    e.item_name(value)
}

/// Keep the lowest-Order layered accessories of each type. Entries without a
/// known AccessoryType are kept, and a malformed blob is left unchanged.
fn trim_layered(dom: &mut Dom, d: InstanceId) -> Result<(), DomError> {
    let Some(text) = dom.string_property(d, "AccessoryBlob") else {
        return Ok(());
    };
    let Ok(Json::Array(items)) = serde_json::from_str::<Json>(&text) else {
        return Ok(());
    };
    let mut by_type: FxHashMap<&'static str, Vec<(usize, f64)>> = FxHashMap::default();
    for (i, item) in items.iter().enumerate() {
        let Some(kind) = blob_accessory_type(item) else {
            continue;
        };
        let order = item
            .get("Order")
            .or_else(|| item.get("order"))
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        by_type.entry(kind).or_default().push((i, order));
    }
    let mut drop = std::collections::BTreeSet::new();
    for (_, mut entries) in by_type {
        entries.sort_by(|a, b| a.1.total_cmp(&b.1));
        drop.extend(entries.into_iter().skip(LAYERED_LIMIT).map(|(i, _)| i));
    }
    if drop.is_empty() {
        return Ok(());
    }
    let kept: Vec<Json> = items
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !drop.contains(i))
        .map(|(_, item)| item)
        .collect();
    let trimmed = serde_json::to_string(&Json::Array(kept)).unwrap_or(text);
    dom.set_property_by_name(d, "AccessoryBlob", Value::String(trimmed))
}

/// An asset or user id property, 0 when unset (as `worn::id_property`).
fn id_property(dom: &Dom, d: InstanceId, name: &str) -> i64 {
    dom.read_by_name(d, name, |v| match v {
        Value::Int64(n) => Some(*n),
        v => v.as_number().map(rook_types::int64),
    })
    .unwrap_or(0)
}

fn set_classic(dom: &mut Dom, d: InstanceId, shirt: i64, pants: i64) -> Result<(), DomError> {
    dom.set_property_by_name(d, "Shirt", Value::Int64(shirt))?;
    dom.set_property_by_name(d, "Pants", Value::Int64(pants))
}

/// Whether default clothing is necessary: no shirt or pants, and body colors
/// too similar (Creator Hub AvatarEditorService:CheckApplyDefaultClothing).
fn default_clothing_needed(dom: &Dom, d: InstanceId) -> bool {
    id_property(dom, d, "Shirt") == 0
        && id_property(dom, d, "Pants") == 0
        && body_colors_too_similar(dom, d)
}

fn body_colors_too_similar(dom: &Dom, d: InstanceId) -> bool {
    let colors: Vec<Color3> = BODY_COLORS
        .iter()
        .filter_map(|name| dom.color3_property(d, name))
        .collect();
    let mut furthest = 0.0f32;
    for (i, a) in colors.iter().enumerate() {
        for b in &colors[i + 1..] {
            furthest = furthest.max(delta_e(*a, *b));
        }
    }
    furthest < MINIMUM_DELTA_E
}

/// CIE76 color difference from sRGB, through D65 XYZ and Lab.
fn delta_e(a: Color3, b: Color3) -> f32 {
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn lab(c: Color3) -> [f32; 3] {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// `AvatarEditorService:CheckApplyDefaultClothing(Async)(humanoidDescription)`:
/// a new description with default shirt and pants when they're needed, else
/// nil. With no default clothing assets available offline it answers nil.
fn check_default_clothing(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = description_arg(lua, a)?;
    let needed = with_world(lua, |w| default_clothing_needed(&w.dom, description));
    let Some((shirt, pants)) = DEFAULT_CLOTHING.filter(|_| needed) else {
        return Outcome::ret(lua, mlua::Value::Nil);
    };
    let copy = mutate(lua, |w| {
        let copy = w.dom.copy_instance(description);
        set_classic(&mut w.dom, copy, shirt, pants)?;
        Ok(copy)
    })?;
    ret_instance(lua, Some(copy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_snap_to_the_increment_and_stay_in_range() {
        let height = &SCALE_RULES[0];
        assert!((height.conform(5.0) - 1.05).abs() < 1e-6);
        assert!((height.conform(0.1) - 0.9).abs() < 1e-6);
        assert!((height.conform(0.943) - 0.94).abs() < 1e-6);
        assert!((height.conform(f32::NAN) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn delta_e_separates_colors_of_different_lightness() {
        let black = Color3::new(0.0, 0.0, 0.0);
        let white = Color3::new(1.0, 1.0, 1.0);
        assert!(delta_e(black, white) > MINIMUM_DELTA_E);
        assert!(delta_e(black, black) < MINIMUM_DELTA_E);
    }

    #[test]
    fn classic_clothing_is_written_as_asset_ids() {
        let mut dom = Dom::new();
        let d = dom.create_by_name("HumanoidDescription").unwrap();
        set_classic(&mut dom, d, 123, 456).unwrap();
        assert_eq!(id_property(&dom, d, "Shirt"), 123);
        assert_eq!(id_property(&dom, d, "Pants"), 456);
    }

    #[test]
    fn layered_entries_keep_the_lowest_order_of_each_type() {
        let mut dom = Dom::new();
        let d = dom.create_by_name("HumanoidDescription").unwrap();
        dom.set_property_by_name(
            d,
            "AccessoryBlob",
            Value::String(
                r#"[{"AssetId":1,"AccessoryType":"Shirt","Order":2},
                    {"AssetId":2,"AccessoryType":"Shirt","Order":1},
                    {"AssetId":3,"AccessoryType":"Hat","Order":1},
                    {"AssetId":4,"Order":9}]"#
                    .into(),
            ),
        )
        .unwrap();
        trim_layered(&mut dom, d).unwrap();
        let text = dom.string_property(d, "AccessoryBlob").unwrap();
        let kept: Vec<i64> = serde_json::from_str::<Json>(&text)
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["AssetId"].as_i64().unwrap())
            .collect();
        assert_eq!(kept, vec![2, 3, 4]);
    }
}
