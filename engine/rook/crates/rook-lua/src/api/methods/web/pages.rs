//! Snapshot cursors for storage Pages objects.
//! Only the requested page crosses into Luau. The DOM owns cursor lifetime.

use crate::api::methods::create_instance;
use mlua::{AnyUserData, Lua, Table};
use rook_dom::InstanceId;
use rook_types::Value;
use serde_json::Value as Json;

use super::data_stores::CLIENT_DENIED as DATASTORE_CLIENT_DENIED;
use super::memory_store_value::CLIENT_DENIED as MEMORY_CLIENT_DENIED;
use super::storage_value::json_to_lua;
use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

#[derive(Debug, Clone)]
pub(crate) enum PageItem {
    Pair {
        key: String,
        value: Json,
    },
    Key {
        key: String,
    },
    StoreInfo {
        name: String,
        created: i64,
        updated: i64,
    },
    Version {
        version: String,
        created: i64,
        deleted: bool,
    },
    /// A ready-made table (`FriendPages` entries and `BanHistoryPages` entries).
    Table(Json),
}

impl PageItem {
    fn cursor_key(&self) -> Option<&str> {
        match self {
            Self::Key { key } => Some(key),
            Self::StoreInfo { name, .. } => Some(name),
            Self::Pair { .. } | Self::Version { .. } | Self::Table(_) => None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Listing {
    entries: Vec<PageItem>,
    offset: usize,
    size: usize,
}

impl Listing {
    fn end(&self) -> usize {
        (self.offset + self.size).min(self.entries.len())
    }

    fn is_finished(&self) -> bool {
        self.end() == self.entries.len()
    }

    fn cursor(&self) -> String {
        let end = self.end();
        if end >= self.entries.len() || end == 0 {
            return String::new();
        }
        self.entries[end - 1]
            .cursor_key()
            .unwrap_or_default()
            .to_owned()
    }
}

fn ensure_server(lua: &Lua, class: &str) -> ApiResult<()> {
    if !with_world(lua, |world| world.is_client) {
        return Ok(());
    }
    if matches!(class, "FriendPages" | "BanHistoryPages" | "InventoryPages") {
        return Ok(());
    }
    if class.starts_with("DataStore") {
        Err(ScriptError(DATASTORE_CLIENT_DENIED.into()))
    } else {
        Err(ScriptError(MEMORY_CLIENT_DENIED.into()))
    }
}

fn set_page_properties(lua: &Lua, id: InstanceId, finished: bool, cursor: &str) -> ApiResult<()> {
    with_world(lua, |world| {
        world
            .dom
            .set_property_by_name(id, "IsFinished", Value::Bool(finished))?;
        world
            .dom
            .set_property_by_name(id, "Cursor", Value::String(cursor.to_owned()))
    })
    .map_err(ScriptError::from)
}

fn create_items(
    lua: &Lua,
    class: &str,
    entries: Vec<PageItem>,
    size: usize,
) -> ApiResult<AnyUserData> {
    ensure_server(lua, class)?;
    let id = create_instance(lua, class, class)?;
    let listing = Listing {
        entries,
        size: size.max(1),
        offset: 0,
    };
    let finished = listing.is_finished();
    let cursor = listing.cursor();
    set_page_properties(lua, id, finished, &cursor)?;
    with_world(lua, |world| world.listings.insert(id, listing));
    Ok(push_instance(lua, id)?)
}

pub(super) fn create(
    lua: &Lua,
    class: &str,
    entries: Vec<(String, Json)>,
    size: usize,
) -> ApiResult<AnyUserData> {
    let items = entries
        .into_iter()
        .map(|(key, value)| PageItem::Pair { key, value })
        .collect();
    create_items(lua, class, items, size)
}

pub(super) fn create_keys(
    lua: &Lua,
    class: &str,
    keys: Vec<String>,
    size: usize,
) -> ApiResult<AnyUserData> {
    let items = keys.into_iter().map(|key| PageItem::Key { key }).collect();
    create_items(lua, class, items, size)
}

pub(super) fn create_store_infos(
    lua: &Lua,
    class: &str,
    entries: Vec<(String, i64, i64)>,
    size: usize,
) -> ApiResult<AnyUserData> {
    let items = entries
        .into_iter()
        .map(|(name, created, updated)| PageItem::StoreInfo {
            name,
            created,
            updated,
        })
        .collect();
    create_items(lua, class, items, size)
}

pub(super) fn create_versions(
    lua: &Lua,
    class: &str,
    entries: Vec<(String, i64, bool)>,
    size: usize,
) -> ApiResult<AnyUserData> {
    let items = entries
        .into_iter()
        .map(|(version, created, deleted)| PageItem::Version {
            version,
            created,
            deleted,
        })
        .collect();
    create_items(lua, class, items, size)
}

pub(crate) fn create_values(
    lua: &Lua,
    class: &str,
    entries: Vec<Json>,
    size: usize,
) -> ApiResult<AnyUserData> {
    let items = entries.into_iter().map(PageItem::Table).collect();
    create_items(lua, class, items, size)
}

pub(super) fn ordered(lua: &Lua, (rows, size): (Table, usize)) -> mlua::Result<AnyUserData> {
    let mut entries = Vec::with_capacity(rows.raw_len());
    for row in rows.sequence_values::<Table>() {
        let row = row?;
        let number = serde_json::Number::from_f64(row.raw_get("value")?)
            .ok_or_else(|| mlua::Error::runtime("Expected a finite ordered store value"))?;
        entries.push((row.raw_get("key")?, Json::Number(number)));
    }
    create(lua, "DataStorePages", entries, size).map_err(|e| mlua::Error::runtime(e.0))
}

fn missing_listing() -> ScriptError {
    ScriptError("No local listing for this Pages object".into())
}

fn render_item(lua: &Lua, item: &PageItem) -> ApiResult<mlua::Value> {
    match item {
        PageItem::Pair { key, value } => {
            let row = lua.create_table()?;
            row.set("key", key.as_str())?;
            row.set("value", json_to_lua(lua, value)?)?;
            Ok(mlua::Value::Table(row))
        }
        PageItem::Key { key } => {
            let id = create_instance(lua, "DataStoreKey", "DataStoreKey")?;
            with_world(lua, |world| {
                world
                    .dom
                    .set_property_by_name(id, "KeyName", Value::String(key.clone()))
            })
            .map_err(ScriptError::from)?;
            Ok(mlua::Value::UserData(push_instance(lua, id)?))
        }
        PageItem::StoreInfo {
            name,
            created,
            updated,
        } => {
            let id = create_instance(lua, "DataStoreInfo", "DataStoreInfo")?;
            with_world(lua, |world| {
                world
                    .dom
                    .set_property_by_name(id, "DataStoreName", Value::String(name.clone()))?;
                world
                    .dom
                    .set_property_by_name(id, "CreatedTime", Value::Int64(*created))?;
                world
                    .dom
                    .set_property_by_name(id, "UpdatedTime", Value::Int64(*updated))
            })
            .map_err(ScriptError::from)?;
            Ok(mlua::Value::UserData(push_instance(lua, id)?))
        }
        PageItem::Version {
            version,
            created,
            deleted,
        } => {
            let id = create_instance(
                lua,
                "DataStoreObjectVersionInfo",
                "DataStoreObjectVersionInfo",
            )?;
            with_world(lua, |world| {
                world
                    .dom
                    .set_property_by_name(id, "Version", Value::String(version.clone()))?;
                world
                    .dom
                    .set_property_by_name(id, "CreatedTime", Value::Int64(*created))?;
                world
                    .dom
                    .set_property_by_name(id, "IsDeleted", Value::Bool(*deleted))
            })
            .map_err(ScriptError::from)?;
            Ok(mlua::Value::UserData(push_instance(lua, id)?))
        }
        PageItem::Table(value) => super::storage_value::json_to_lua(lua, value),
    }
}

fn page_class(lua: &Lua, this: InstanceId) -> Option<String> {
    with_world(lua, |world| {
        world.dom.get(this)?;
        Some(world.dom.class_name(this).to_owned())
    })
}

fn current_page(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let class = page_class(lua, this).unwrap_or_default();
    ensure_server(lua, &class)?;
    let entries = with_world(lua, |world| {
        let listing = world.listings.get(&this)?;
        Some(listing.entries[listing.offset..listing.end()].to_vec())
    })
    .ok_or_else(missing_listing)?;
    let list = lua.create_table()?;
    for (index, item) in entries.iter().enumerate() {
        list.raw_set(index + 1, render_item(lua, item)?)?;
    }
    Outcome::ret(lua, list)
}

fn advance_page(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let class = page_class(lua, this).unwrap_or_default();
    ensure_server(lua, &class)?;
    let past_end = if class == "MemoryStoreHashMapPages" {
        "InternalError: Unknown Error."
    } else {
        "No pages to advance to"
    };
    let (finished, cursor) = with_world(lua, |world| {
        let listing = world.listings.get_mut(&this)?;
        if listing.is_finished() {
            return Some(Err(ScriptError(past_end.into())));
        }
        listing.offset = listing.end();
        Some(Ok((listing.is_finished(), listing.cursor())))
    })
    .ok_or_else(missing_listing)??;
    set_page_properties(lua, this, finished, &cursor)?;
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Pages", "GetCurrentPage") => current_page,
        ("Pages", "AdvanceToNextPageAsync") => advance_page,
        _ => return None,
    })
}
