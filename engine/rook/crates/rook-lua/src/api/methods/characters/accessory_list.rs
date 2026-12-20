//! HumanoidDescription's accessories: layered clothing in `AccessoryBlob`
//! and rigid accessories in the eight coordinate properties
//! (docs/behavior/characters/looks.md#descriptions).

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_reflection::database;
use rook_types::Value;
use serde_json::Value as Json;

use super::worn::ACCESSORY_SLOTS;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::{Args, cast_error};
use crate::runtime::ctx::{ApiResult, Outcome};
use crate::types::enums::enum_item;

const BLOB: &str = "AccessoryBlob";

/// One layered accessory as `AccessoryBlob` holds it.
#[derive(Debug, Clone, PartialEq)]
struct Layered {
    asset_id: i64,
    /// `Enum.AccessoryType` value.
    kind: u32,
    order: i64,
    puffiness: f32,
}

fn enum_item_value(name: &str) -> Option<u32> {
    let e = database().enum_by_name("AccessoryType")?;
    e.item_value(name)
}

fn enum_name(value: u32) -> Option<&'static str> {
    let e = database().enum_by_name("AccessoryType")?;
    e.items.iter().find(|(_, v)| *v == value).map(|(n, _)| *n)
}

/// A JSON field by any of its spellings, since the blob's own casing is
/// not documented.
fn field<'a>(object: &'a serde_json::Map<String, Json>, names: &[&str]) -> Option<&'a Json> {
    names.iter().find_map(|name| object.get(*name))
}

fn json_i64(v: &Json) -> Option<i64> {
    match v {
        Json::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.round() as i64)
        }),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn json_f32(v: &Json) -> Option<f32> {
    let n = v.as_f64().filter(|f| f.is_finite())? as f32;
    Some(n)
}

/// Read the layered accessories `AccessoryBlob` holds. A malformed blob
/// yields whatever entries read (Inference: Studio's parsing of bad JSON
/// is unmeasured).
fn read_layered(dom: &Dom, d: InstanceId) -> Vec<Layered> {
    let text = dom.string_property(d, BLOB).unwrap_or_default();
    let Ok(json) = serde_json::from_str::<Json>(&text) else {
        return Vec::new();
    };
    let Some(items) = json.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(asset_id) = field(object, &["AssetId", "assetId"]).and_then(json_i64) else {
            continue;
        };
        if asset_id <= 0 {
            continue;
        }
        let Some(kind) = field(object, &["AccessoryType", "accessoryType"]).and_then(|v| match v {
            Json::String(name) => enum_item_value(name),
            other => json_i64(other).and_then(|n| u32::try_from(n).ok()),
        }) else {
            continue;
        };
        if enum_name(kind).is_none() {
            continue;
        }
        let order = field(object, &["Order", "order"])
            .and_then(json_i64)
            .unwrap_or(0);
        let puffiness = field(object, &["Puffiness", "puffiness"])
            .and_then(json_f32)
            .unwrap_or(0.0);
        out.push(Layered {
            asset_id,
            kind,
            order,
            puffiness,
        });
    }
    out
}

fn write_layered(
    dom: &mut Dom,
    d: InstanceId,
    layered: &[Layered],
) -> Result<(), rook_dom::DomError> {
    let value = Json::Array(
        layered
            .iter()
            .map(|l| {
                serde_json::json!({
                    "AssetId": l.asset_id,
                    "AccessoryType": enum_name(l.kind).unwrap_or("Unknown"),
                    "IsLayered": true,
                    "Order": l.order,
                    "Puffiness": l.puffiness,
                })
            })
            .collect(),
    );
    let text = serde_json::to_string(&value).unwrap_or_else(|_| "[]".into());
    dom.set_property_by_name(d, BLOB, Value::String(text))
}

/// The rigid accessories each property lists, by slot index.
fn read_rigid(dom: &Dom, d: InstanceId) -> [Vec<i64>; 8] {
    std::array::from_fn(|i| {
        let text = dom
            .string_property(d, ACCESSORY_SLOTS[i].0)
            .unwrap_or_default();
        let mut ids = Vec::new();
        for id in text.split(',').filter_map(|s| s.trim().parse::<i64>().ok()) {
            if id > 0 && !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    })
}

fn write_rigid(
    dom: &mut Dom,
    d: InstanceId,
    rigid: &[Vec<i64>; 8],
) -> Result<(), rook_dom::DomError> {
    for (i, ids) in rigid.iter().enumerate() {
        let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        dom.set_property_by_name(d, ACCESSORY_SLOTS[i].0, Value::String(list))?;
    }
    Ok(())
}

fn info_table(
    lua: &Lua,
    asset_id: i64,
    kind: u32,
    layered: bool,
    order: i64,
    puffiness: f32,
) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set("AssetId", asset_id as f64)?;
    t.raw_set("AccessoryType", enum_item(lua, "AccessoryType", kind)?)?;
    t.raw_set("IsLayered", layered)?;
    t.raw_set("Order", order as f64)?;
    t.raw_set("Puffiness", puffiness as f64)?;
    Ok(t)
}

pub(super) fn get_accessories(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let include_rigid = a.bool_or(0, false)?;
    let (layered, rigid) = crate::runtime::ctx::with_world(lua, |w| {
        (read_layered(&w.dom, this), read_rigid(&w.dom, this))
    });
    let out = lua.create_table()?;
    for l in &layered {
        out.raw_push(info_table(
            lua,
            l.asset_id,
            l.kind,
            true,
            l.order,
            l.puffiness,
        )?)?;
    }
    if include_rigid {
        for (i, ids) in rigid.iter().enumerate() {
            let Some(kind) = enum_item_value(ACCESSORY_SLOTS[i].2) else {
                continue;
            };
            for &asset_id in ids {
                out.raw_push(info_table(lua, asset_id, kind, false, 0, 0.0)?)?;
            }
        }
    }
    Outcome::ret(lua, out)
}

fn field_value(entry: &Table, name: &str) -> mlua::Result<LuaValue> {
    entry.raw_get::<LuaValue>(name)
}

fn number_field(v: &LuaValue) -> Option<f64> {
    match v {
        LuaValue::Integer(i) => Some(*i as f64),
        LuaValue::Number(n) => Some(*n),
        LuaValue::String(s) => s.to_string_lossy().trim().parse().ok(),
        _ => None,
    }
}

pub(super) fn set_accessories(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(given) = a.get(0) else {
        return Err(match a.get(0) {
            LuaValue::Nil => a.missing(0),
            v => cast_error(v, "Array"),
        });
    };
    if given.raw_get::<LuaValue>(1)?.is_nil() && !given.is_empty() {
        return Err(crate::runtime::ctx::ScriptError(
            "Unable to cast Dictionary to Array".into(),
        ));
    }
    let include_rigid = a.bool_or(1, false)?;
    let mut layered = Vec::new();
    let mut rigid: [Vec<i64>; 8] = std::array::from_fn(|_| Vec::new());
    for value in given.sequence_values::<LuaValue>() {
        let LuaValue::Table(entry) = value? else {
            continue;
        };
        let Some(asset_id) = number_field(&field_value(&entry, "AssetId")?)
            .and_then(|n| (n.is_finite() && n > 0.0).then(|| n.round() as i64))
        else {
            continue;
        };
        let Some(kind) = crate::types::enums::item_value(
            lua,
            &field_value(&entry, "AccessoryType")?,
            "AccessoryType",
        ) else {
            continue;
        };
        if enum_name(kind).is_none() {
            continue;
        }
        let order_value = field_value(&entry, "Order")?;
        if order_value.is_nil() {
            if !include_rigid {
                continue;
            }
            let Some(i) = ACCESSORY_SLOTS
                .iter()
                .position(|(_, _, name)| *name == enum_name(kind).unwrap_or(""))
            else {
                continue;
            };
            if !rigid[i].contains(&asset_id) {
                rigid[i].push(asset_id);
            }
        } else {
            let order = number_field(&order_value)
                .filter(|n| n.is_finite())
                .map(|n| n.round() as i64)
                .unwrap_or(0);
            let puffiness = number_field(&field_value(&entry, "Puffiness")?)
                .filter(|n| n.is_finite())
                .map(|n| n as f32)
                .unwrap_or(0.0);
            layered.push(Layered {
                asset_id,
                kind,
                order,
                puffiness,
            });
        }
    }
    mutate(lua, |w| {
        write_layered(&mut w.dom, this, &layered)?;
        if include_rigid {
            write_rigid(&mut w.dom, this, &rigid)?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_reads_names_and_numbers_and_skips_bad_entries() {
        let mut dom = Dom::new();
        let d = dom.create_by_name("HumanoidDescription").unwrap();
        dom.set_property_by_name(
            d,
            BLOB,
            Value::String(
                r#"[{"AssetId":1,"AccessoryType":"Sweater","Order":2,"Puffiness":0.5},
                    {"assetId":"2","accessoryType":13,"order":1},
                    {"AssetId":0,"AccessoryType":"Jacket"},
                    {"AssetId":3,"AccessoryType":"Nope"},
                    {"AssetId":4,"AccessoryType":"Hat"}]"#
                    .into(),
            ),
        )
        .unwrap();
        let list = read_layered(&dom, d);
        // Sweater=1, numeric 13 (Sweater)=2 and Hat=4 are valid; the
        // zero id and the unknown "Nope" type are skipped.
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].asset_id, 1);
        assert_eq!(list[0].kind, enum_item_value("Sweater").unwrap());
        assert_eq!(list[0].order, 2);
        assert_eq!(list[0].puffiness, 0.5);
        assert_eq!(list[1].asset_id, 2);
        assert_eq!(list[1].kind, enum_item_value("Sweater").unwrap());
        assert_eq!(list[1].order, 1);
        assert_eq!(list[1].puffiness, 0.0);
        assert_eq!(list[2].asset_id, 4);
        assert_eq!(list[2].kind, enum_item_value("Hat").unwrap());
        assert_eq!(list[2].order, 0);
        assert_eq!(list[2].puffiness, 0.0);
    }
}
