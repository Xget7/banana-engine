//! Offline DataStoreService/GlobalDataStore/DataStore/OrderedDataStore
//! simulation for a single server DataModel.
//!
//! All stores, versions, metadata, options and rate-limit state live in
//! this Lua state's registry: each session is isolated and nothing touches
//! Roblox's live data store services. Values are owned JSON-compatible
//! copies so every read and callback gets a fresh Lua value. Timestamps are
//! milliseconds since the Unix epoch anchored to the session and advance
//! with the deterministic DataModel scheduler clock. Client DataModels are
//! refused for every service, data and option member.

use super::ensure_server;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use mlua::{AnyUserData, Function, Lua, MultiValue, Table, UserData, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;
use serde_json::{Map, Number, Value as Json};

use super::data_store_files;
use super::pages;
use super::storage_connection::SignalConnection;
use super::storage_value::{self, JsonError};
use crate::api::methods::RawMethod;
use crate::api::methods::create_instance;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message, with_world};
use crate::runtime::threads::spawn;
use crate::runtime::world::MessageType;

pub(super) const CLIENT_DENIED: &str = "DataStore can't be accessed from client";
const MAX_VALUE_BYTES: usize = 4 * 1024 * 1024;
const VERSION_RETENTION_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const MAX_UPDATE_ATTEMPTS: usize = 6;
const BACKUP_PERIOD_MS: i64 = 60 * 60 * 1000;
const BATCH_GET_UNSUPPORTED: &str = r#"{"errorType":"BatchGetUnsupportedOperation","errorMessage":"BatchGetAsync is not supported.","callbackMessage":"BatchGetAsync is not supported."}"#;
const VERSION_INVALID: &str = "502: API Services rejected request with error. Error code: 25 Reason: The provided version is not valid.";
const MAX_KEYS_PER_LIST: usize = 50;
const MAX_STORE_NAME: usize = 50;
const MAX_SCOPE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum StoreKind {
    Data,
    Ordered,
    Global,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct UnderlyingKey {
    kind: StoreKind,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ViewKey {
    underlying: UnderlyingKey,
    scope: String,
    all_scopes: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Version {
    pub(super) id: String,
    pub(super) created_at_ms: i64,
    pub(super) value: Json,
    pub(super) user_ids: Vec<i64>,
    pub(super) metadata: Json,
    pub(super) is_deleted: bool,
}

#[derive(Debug)]
pub(super) struct KeyHistory {
    pub(super) created_at_ms: i64,
    pub(super) versions: Vec<Version>,
    pub(super) revision: u64,
}

impl KeyHistory {
    fn current(&self) -> Option<&Version> {
        self.versions.last().filter(|version| !version.is_deleted)
    }
}

#[derive(Debug)]
pub(super) struct DataStoreStore {
    pub(super) kind: StoreKind,
    pub(super) name: String,
    pub(super) created_at_ms: Option<i64>,
    pub(super) updated_at_ms: i64,
    pub(super) keys: FxHashMap<String, KeyHistory>,
    pub(super) file: Option<data_store_files::StoreFile>,
}

impl DataStoreStore {
    pub(super) fn new(kind: StoreKind, name: String) -> Self {
        Self {
            kind,
            name,
            created_at_ms: None,
            updated_at_ms: 0,
            keys: FxHashMap::default(),
            file: None,
        }
    }

    fn write(&mut self, record: &Json) -> ApiResult<()> {
        let Some(mut file) = self.file.take() else {
            return Ok(());
        };
        let written = file.append(self, record);
        self.file = Some(file);
        written.map_err(|e| {
            tracing::error!("data store {:?} not saved: {e}", self.name);
            ScriptError("InternalError: The data store could not be saved.".into())
        })
    }
}

#[derive(Debug, Clone)]
struct DataStoreView {
    store: Rc<RefCell<DataStoreStore>>,
    scope: String,
    all_scopes: bool,
}

impl DataStoreView {
    fn full_key(&self, raw: &str) -> ApiResult<String> {
        let count = raw.chars().count();
        if raw.is_empty() {
            return Err(ScriptError("101: Key name can't be empty.".into()));
        }
        if count > MAX_KEYS_PER_LIST {
            return Err(ScriptError(
                "102: Key name exceeds the 50 character limit.".into(),
            ));
        }
        if self.all_scopes {
            let Some((scope, key)) = raw.split_once('/') else {
                return Err(ScriptError(
                    "InvalidRequest: key must include a scope prefix when AllScopes is enabled."
                        .into(),
                ));
            };
            if scope.is_empty() || key.is_empty() {
                return Err(ScriptError(
                    "InvalidRequest: key must include a non-empty scope prefix and key name."
                        .into(),
                ));
            }
            Ok(raw.to_owned())
        } else {
            Ok(format!("{}/{}", self.scope, raw))
        }
    }

    fn underlying_key(&self) -> UnderlyingKey {
        let store = self.store.borrow();
        UnderlyingKey {
            kind: store.kind,
            name: store.name.clone(),
        }
    }

    fn visible_key(&self, full: &str) -> Option<String> {
        if self.all_scopes {
            Some(full.to_owned())
        } else {
            full.strip_prefix(&format!("{}/", self.scope))
                .map(str::to_owned)
        }
    }
}

#[derive(Debug, Clone)]
struct KeyInfoData {
    metadata: Json,
    user_ids: Vec<i64>,
}

#[derive(Debug)]
struct UpdateSubscription {
    id: u64,
    underlying: UnderlyingKey,
    full_key: String,
    callback: Function,
    active: Rc<Cell<bool>>,
}

#[derive(Debug)]
struct Usage {
    level: f32,
    ticks: u64,
}

#[derive(Debug)]
struct DataStores {
    stores: FxHashMap<UnderlyingKey, Rc<RefCell<DataStoreStore>>>,
    instances: FxHashMap<InstanceId, DataStoreView>,
    cache: FxHashMap<ViewKey, InstanceId>,
    key_infos: FxHashMap<InstanceId, KeyInfoData>,
    set_metadata: FxHashMap<InstanceId, Json>,
    increment_metadata: FxHashMap<InstanceId, Json>,
    experimental: FxHashMap<InstanceId, Json>,
    updates: Vec<UpdateSubscription>,
    next_subscription: u64,
    next_version: u64,
    rate_limits: FxHashMap<u32, (i64, i64)>,
    usage: FxHashMap<u32, Usage>,
    budget_clock: Option<f64>,
    base_epoch_ms: i64,
    last_timestamp_ms: i64,
    folder: Option<Rc<data_store_files::Folder>>,
}

#[derive(Debug, Clone)]
struct StateHandle(Rc<RefCell<DataStores>>);

impl UserData for StateHandle {}

fn base_epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn state(lua: &Lua) -> ApiResult<StateHandle> {
    if let Some(ud) = lua.named_registry_value::<Option<AnyUserData>>("rook.datastore_state")?
        && let Ok(handle) = ud.borrow::<StateHandle>()
    {
        return Ok(handle.clone());
    }
    let epoch = base_epoch_ms();
    let handle = StateHandle(Rc::new(RefCell::new(DataStores {
        stores: FxHashMap::default(),
        instances: FxHashMap::default(),
        cache: FxHashMap::default(),
        key_infos: FxHashMap::default(),
        set_metadata: FxHashMap::default(),
        increment_metadata: FxHashMap::default(),
        experimental: FxHashMap::default(),
        updates: Vec::new(),
        next_subscription: 0,
        next_version: 0,
        rate_limits: FxHashMap::default(),
        usage: FxHashMap::default(),
        budget_clock: None,
        base_epoch_ms: epoch,
        last_timestamp_ms: epoch,
        folder: None,
    })));
    let ud = lua.create_userdata(handle.clone())?;
    lua.set_named_registry_value("rook.datastore_state", ud)?;
    Ok(handle)
}

pub(crate) fn keep(lua: &Lua, dir: &Path) -> std::io::Result<()> {
    let (folder, kept) = data_store_files::Folder::open(dir)?;
    for path in &kept.cut_short {
        tracing::warn!(
            "{}: the last record was cut short and is dropped",
            path.display()
        );
    }
    let handle = state(lua).map_err(|e| std::io::Error::other(e.0))?;
    let mut stores = handle.0.borrow_mut();
    stores.next_version = kept.last_version;
    stores.last_timestamp_ms = stores.last_timestamp_ms.max(kept.last_timestamp_ms);
    stores.folder = Some(folder);
    for store in kept.stores {
        let key = UnderlyingKey {
            kind: store.kind,
            name: store.name.clone(),
        };
        stores.stores.insert(key, Rc::new(RefCell::new(store)));
    }
    Ok(())
}

fn view_for(lua: &Lua, this: InstanceId) -> ApiResult<DataStoreView> {
    let handle = state(lua)?;
    handle
        .0
        .borrow()
        .instances
        .get(&this)
        .cloned()
        .ok_or_else(|| ScriptError("DataStore is not available in this session.".into()))
}

fn validate_store_name(name: &str) -> ApiResult<()> {
    match name.chars().count() {
        0 => Err(ScriptError("DataStore name can't be empty string".into())),
        count if count > MAX_STORE_NAME => Err(ScriptError("DataStore name is too long".into())),
        _ => Ok(()),
    }
}

fn validate_scope(scope: &str) -> ApiResult<()> {
    if scope.chars().count() > MAX_SCOPE {
        return Err(ScriptError("DataStore scope is too long".into()));
    }
    Ok(())
}

fn data_store(
    lua: &Lua,
    class: &str,
    kind: StoreKind,
    name: &str,
    display_name: &str,
    scope: &str,
    all_scopes: bool,
) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    validate_store_name(name)?;
    validate_scope(scope)?;
    let handle = state(lua)?;
    let underlying = UnderlyingKey {
        kind,
        name: name.to_owned(),
    };
    let view_key = ViewKey {
        underlying: underlying.clone(),
        scope: scope.to_owned(),
        all_scopes,
    };
    {
        let stores = handle.0.borrow();
        if let Some(&id) = stores.cache.get(&view_key)
            && with_world(lua, |world| world.dom.get(id).is_some())
        {
            return Outcome::ret(lua, crate::api::instance::push_instance(lua, id)?);
        }
    }
    let id = create_instance(lua, class, display_name)?;
    let store = {
        let stores = &mut *handle.0.borrow_mut();
        let folder = stores.folder.as_ref();
        stores
            .stores
            .entry(underlying)
            .or_insert_with(|| {
                let mut store = DataStoreStore::new(kind, name.to_owned());
                store.file = folder.map(|folder| folder.file(kind, name));
                Rc::new(RefCell::new(store))
            })
            .clone()
    };
    {
        let mut stores = handle.0.borrow_mut();
        stores.cache.insert(view_key, id);
        stores.instances.insert(
            id,
            DataStoreView {
                store,
                scope: scope.to_owned(),
                all_scopes,
            },
        );
    }
    Outcome::ret(lua, crate::api::instance::push_instance(lua, id)?)
}

fn get_data_store(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let name = a.string(0)?;
    let scope = a.opt_string(1)?.unwrap_or_else(|| "global".into());
    let options = a.opt_instance(2)?;
    let all_scopes = if let Some(id) = options {
        let is_options = with_world(lua, |world| world.dom.is_a(id, "DataStoreOptions"));
        if !is_options {
            return Err(ScriptError(
                "InvalidRequest: options must be a DataStoreOptions instance.".into(),
            ));
        }
        with_world(lua, |world| world.dom.bool_property(id, "AllScopes")) == Some(true)
    } else {
        false
    };
    if all_scopes && !scope.is_empty() {
        return Err(ScriptError(
            "InvalidRequest: GetDataStore scope must be empty when AllScopes is enabled.".into(),
        ));
    }
    data_store(
        lua,
        "DataStore",
        StoreKind::Data,
        &name,
        &name,
        &scope,
        all_scopes,
    )
}

fn get_global_data_store(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    data_store(
        lua,
        "DataStore",
        StoreKind::Global,
        "GlobalDataStore",
        "GlobalDataStore",
        "global",
        false,
    )
}

fn get_ordered_data_store(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let scope = a.opt_string(1)?.unwrap_or_else(|| "global".into());
    data_store(
        lua,
        "OrderedDataStore",
        StoreKind::Ordered,
        &name,
        &name,
        &scope,
        false,
    )
}

fn version_arg(a: &Args, index: usize) -> ApiResult<String> {
    let version = a.string(index)?;
    if version.len() != 16 || !version.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ScriptError(VERSION_INVALID.into()));
    }
    Ok(version)
}

fn key_arg(a: &Args, index: usize) -> ApiResult<String> {
    let key = a.string(index)?;
    if key.is_empty() {
        return Err(ScriptError("101: Key name can't be empty.".into()));
    }
    if key.chars().count() > MAX_KEYS_PER_LIST {
        return Err(ScriptError(
            "102: Key name exceeds the 50 character limit.".into(),
        ));
    }
    Ok(key)
}

fn int_arg(a: &Args, index: usize) -> ApiResult<i64> {
    if a.get(index).is_nil() {
        return Err(a.missing(index));
    }
    let n = a.number(index)?;
    if !n.is_finite() || n.fract() != 0.0 || n < i64::MIN as f64 || n > i64::MAX as f64 {
        return Err(ScriptError("Unable to cast double to int64".into()));
    }
    Ok(n as i64)
}

fn opt_int_arg(a: &Args, index: usize, default: i64) -> ApiResult<i64> {
    if a.get(index).is_nil() {
        Ok(default)
    } else {
        int_arg(a, index)
    }
}

fn data_value(lua: &Lua, value: &LuaValue) -> ApiResult<Json> {
    let json = match storage_value::to_json(lua, value) {
        Ok(json) => json,
        Err(JsonError::Unsupported(kind)) => {
            let mut letters = kind.chars();
            let kind: String = letters
                .next()
                .map(|first| first.to_ascii_uppercase())
                .into_iter()
                .chain(letters)
                .collect();
            return Err(ScriptError(format!(
                "104: Cannot store {kind} in data store. Data stores can only accept valid UTF-8 characters."
            )));
        }
        Err(JsonError::InvalidUtf8) => {
            return Err(ScriptError(
                "Cannot store string in data store. Data stores can only accept valid UTF-8 characters."
                    .into(),
            ));
        }
        Err(JsonError::Cycle) => {
            return Err(ScriptError("Tables with cycles cannot be stored".into()));
        }
        Err(JsonError::NonFinite) => {
            return Err(ScriptError(
                "Cannot store number in data store. Data stores can only accept valid UTF-8 characters."
                    .into(),
            ));
        }
        Err(JsonError::TooLarge) => {
            return Err(ScriptError(
                "ValueTooLarge: Serialized value exceeds limit.".into(),
            ));
        }
        Err(JsonError::TooDeep) => {
            return Err(ScriptError(
                "Cannot store table in data store. Data stores can only accept valid UTF-8 characters."
                    .into(),
            ));
        }
    };
    let Ok(serialized) = serde_json::to_vec(&json) else {
        return Err(ScriptError(
            "ValueTooLarge: Serialized value exceeds limit.".into(),
        ));
    };
    if serialized.len() > MAX_VALUE_BYTES {
        return Err(ScriptError(
            "ValueTooLarge: Serialized value exceeds limit.".into(),
        ));
    }
    Ok(json)
}

fn ordered_value(json: Json) -> ApiResult<Json> {
    if let Json::Number(number) = &json {
        if number.is_i64() || number.is_u64() {
            return Ok(json);
        }
        if let Some(value) = number.as_f64()
            && value.is_finite()
            && value.fract() == 0.0
            && value >= i64::MIN as f64
            && value <= i64::MAX as f64
        {
            return Ok(Json::Number(Number::from(value as i64)));
        }
    }
    let kind = match json {
        Json::String(_) => "string",
        Json::Bool(_) => "boolean",
        Json::Array(_) | Json::Object(_) => "table",
        _ => {
            return Err(ScriptError(
                "InvalidRequest: OrderedDataStore values must be integers.".into(),
            ));
        }
    };
    Err(ScriptError(format!(
        "103: {kind} is not allowed in data stores."
    )))
}

fn json_integer(json: &Json) -> Option<i64> {
    let Json::Number(number) = json else {
        return None;
    };
    if let Some(value) = number.as_i64() {
        return Some(value);
    }
    let value = number.as_f64()?;
    if value.is_finite()
        && value.fract() == 0.0
        && value >= i64::MIN as f64
        && value <= i64::MAX as f64
    {
        Some(value as i64)
    } else {
        None
    }
}

fn metadata_from_lua(lua: &Lua, value: &LuaValue) -> ApiResult<Json> {
    let LuaValue::Table(table) = value else {
        return Err(ScriptError(
            "AttributeFormatError: Attribute metadata format is invalid. (metadata isn't a table)"
                .into(),
        ));
    };
    within_metadata_limits(attribute_json(lua, table)?)
}

fn attribute_json(lua: &Lua, table: &Table) -> ApiResult<Json> {
    storage_value::to_json_object(lua, table).map_err(|_| {
        ScriptError("AttributeFormatError: Attribute metadata format is invalid.".into())
    })
}

fn options_dictionary(lua: &Lua, a: &Args) -> ApiResult<Json> {
    match a.get(0) {
        LuaValue::Table(table) => attribute_json(lua, table),
        _ => Err(a.cast_error(0, "Dictionary")),
    }
}

fn within_metadata_limits(json: Json) -> ApiResult<Json> {
    let mut total = 0usize;
    let mut longest = 0usize;
    if let Json::Object(map) = &json {
        for (key, value) in map {
            let key_len = key.chars().count();
            if key_len > 50 {
                return Err(ScriptError(
                    "AttributeFormatError: metadata key exceeds the 50 character limit.".into(),
                ));
            }
            let value_len = match value {
                Json::String(text) => text.chars().count(),
                other => other.to_string().chars().count(),
            };
            longest = longest.max(value_len);
            total += key_len + value_len;
        }
    }
    if total > 300 {
        return Err(ScriptError(
            "511: Metadata attribute size exceeds 300 bytes limit.".into(),
        ));
    }
    if longest > 250 {
        return Err(ScriptError(
            "AttributeSizeTooLarge: Metadata attribute size exceeds limit.".into(),
        ));
    }
    Ok(json)
}

fn user_ids_from_lua(lua: &Lua, value: &LuaValue) -> ApiResult<Vec<i64>> {
    if value.is_nil() {
        return Ok(Vec::new());
    }
    let LuaValue::Table(table) = value else {
        return Err(ScriptError(
            "AttributeFormatError: Attribute userId format is invalid.".into(),
        ));
    };
    let len = table.raw_len();
    let mut pairs = 0usize;
    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, _) = pair.map_err(|_| {
            ScriptError("AttributeFormatError: Attribute userId format is invalid.".into())
        })?;
        let valid = match key {
            LuaValue::Integer(i) => i >= 1 && (i as usize) <= len,
            LuaValue::Number(n) => n >= 1.0 && (n as usize) <= len && n == n.trunc(),
            _ => false,
        };
        if !valid {
            return Err(ScriptError(
                "AttributeFormatError: Attribute userId format is invalid.".into(),
            ));
        }
        pairs += 1;
    }
    if pairs != len {
        return Err(ScriptError(
            "AttributeFormatError: Attribute userId format is invalid.".into(),
        ));
    }
    let mut ids = Vec::with_capacity(len);
    let _ = lua;
    for index in 1..=len {
        let value: LuaValue = table.raw_get(index).map_err(|_| {
            ScriptError("AttributeFormatError: Attribute userId format is invalid.".into())
        })?;
        let id = match value {
            // Luau integers are 32-bit on wasm32 and 64-bit on native hosts.
            #[allow(clippy::useless_conversion)]
            LuaValue::Integer(id) => i64::from(id),
            LuaValue::Number(n)
                if n.is_finite() && n.fract() == 0.0 && n >= 0.0 && n <= i64::MAX as f64 =>
            {
                n as i64
            }
            _ => {
                return Err(ScriptError(
                    "AttributeFormatError: Attribute userId format is invalid.".into(),
                ));
            }
        };
        if id < 0 {
            return Err(ScriptError(
                "AttributeFormatError: Attribute userId format is invalid.".into(),
            ));
        }
        ids.push(id);
    }
    Ok(ids)
}

fn user_ids_to_lua(lua: &Lua, ids: &[i64]) -> ApiResult<LuaValue> {
    let table = lua.create_table()?;
    for (index, id) in ids.iter().enumerate() {
        table.raw_set(index + 1, *id)?;
    }
    Ok(LuaValue::Table(table))
}

fn metadata_table(lua: &Lua, metadata: &Json) -> ApiResult<LuaValue> {
    storage_value::json_to_lua(lua, metadata)
}

pub(super) fn empty_metadata() -> Json {
    Json::Object(Map::new())
}

fn allocate_version(lua: &Lua, handle: &StateHandle) -> (String, i64) {
    let elapsed = with_world(lua, |world| world.scheduler.now());
    let mut state = handle.0.borrow_mut();
    state.next_version += 1;
    let raw = state.base_epoch_ms + (elapsed * 1000.0) as i64;
    let timestamp = raw.max(state.last_timestamp_ms + 1);
    state.last_timestamp_ms = timestamp;
    (format!("{:016x}", state.next_version), timestamp)
}

fn raw_now_ms(lua: &Lua, handle: &StateHandle) -> i64 {
    let elapsed = with_world(lua, |world| world.scheduler.now());
    let base = handle.0.borrow().base_epoch_ms;
    base + (elapsed * 1000.0) as i64
}

fn prune_versions(history: &mut KeyHistory, now_ms: i64) {
    if history.versions.len() <= 1 {
        return;
    }
    let cutoff = now_ms.saturating_sub(VERSION_RETENTION_MS);
    let latest = history.versions.len() - 1;
    let mut keep = Vec::with_capacity(history.versions.len());
    for (index, version) in history.versions.drain(..).enumerate() {
        if index == latest || version.created_at_ms >= cutoff {
            keep.push(version);
        }
    }
    history.versions = keep;
}

pub(super) fn record_version(store: &mut DataStoreStore, full_key: &str, version: Version) -> i64 {
    let timestamp = version.created_at_ms;
    let ordered = store.kind == StoreKind::Ordered;
    let (created_at, revision) = {
        let history = store
            .keys
            .entry(full_key.to_owned())
            .or_insert_with(|| KeyHistory {
                created_at_ms: timestamp,
                versions: Vec::new(),
                revision: 0,
            });
        if ordered {
            history.versions.clear();
        }
        history.versions.push(version);
        history.revision += 1;
        prune_versions(history, timestamp);
        (history.created_at_ms, history.revision)
    };
    let _ = revision;
    store.created_at_ms.get_or_insert(timestamp);
    store.updated_at_ms = timestamp;
    created_at
}

fn replaced_by(store: &DataStoreStore, full_key: &str, version: &Version) -> Option<String> {
    if store.kind == StoreKind::Ordered || version.is_deleted {
        return None;
    }
    let last = store.keys.get(full_key)?.versions.last()?;
    (last.created_at_ms / BACKUP_PERIOD_MS == version.created_at_ms / BACKUP_PERIOD_MS)
        .then(|| last.id.clone())
}

fn commit(store: &mut DataStoreStore, full_key: &str, version: Version) -> ApiResult<i64> {
    let replaced = replaced_by(store, full_key, &version);
    if store.file.is_some() {
        let mut record = data_store_files::version_record(full_key, &version);
        if let Some(replaced) = &replaced {
            record["replaces"] = replaced.as_str().into();
        }
        store.write(&record)?;
    }
    let created = record_version(store, full_key, version);
    if let Some(replaced) = &replaced {
        forget_version(store, full_key, replaced);
    }
    Ok(created)
}

pub(super) fn forget_version(store: &mut DataStoreStore, full_key: &str, version: &str) {
    let Some(history) = store.keys.get_mut(full_key) else {
        return;
    };
    let before = history.versions.len();
    history.versions.retain(|entry| entry.id != version);
    if history.versions.len() != before {
        history.revision += 1;
    }
    if history.versions.is_empty() {
        store.keys.remove(full_key);
    }
}

fn insert_key_info(
    lua: &Lua,
    handle: &StateHandle,
    created_at: i64,
    version: &Version,
) -> ApiResult<AnyUserData> {
    let id = create_instance(lua, "DataStoreKeyInfo", "DataStoreKeyInfo")?;
    with_world(lua, |world| {
        world
            .dom
            .set_property_by_name(id, "CreatedTime", Value::Int64(created_at))?;
        world
            .dom
            .set_property_by_name(id, "UpdatedTime", Value::Int64(version.created_at_ms))?;
        world
            .dom
            .set_property_by_name(id, "Version", Value::String(version.id.clone()))
    })
    .map_err(ScriptError::from)?;
    handle.0.borrow_mut().key_infos.insert(
        id,
        KeyInfoData {
            metadata: version.metadata.clone(),
            user_ids: version.user_ids.clone(),
        },
    );
    Ok(crate::api::instance::push_instance(lua, id)?)
}

fn value_info_outcome(
    lua: &Lua,
    value: Option<&Json>,
    info: Option<AnyUserData>,
) -> ApiResult<Outcome> {
    let value = match value {
        Some(value) => storage_value::json_to_lua(lua, value)?,
        None => return nothing(lua),
    };
    match info {
        Some(info) => Outcome::ret(lua, (value, info)),
        None => Outcome::ret(lua, value),
    }
}

fn nothing(lua: &Lua) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}

fn startup_budget(request_type: u32) -> f32 {
    match request_type {
        0 | 1 | 2 | 9 | 10 | 12 | 13 => 580.0,
        4 | 14 | 16 => 110.0,
        3 | 6 | 7 | 8 | 11 | 15 => 34.0,
        5 => 17.0,
        _ => 0.0,
    }
}

fn settle(state: &mut DataStores, request_type: u32, players: i64, now: f64) -> &mut Usage {
    let (base, per_player) = state
        .rate_limits
        .get(&request_type)
        .copied()
        .unwrap_or_else(|| default_limit(request_type));
    let rate = base + per_player * players;
    let since = now - *state.budget_clock.get_or_insert(now);
    let ticks = (since + 1e-6).floor() as u64;
    let usage = state.usage.entry(request_type).or_insert(Usage {
        level: startup_budget(request_type),
        ticks: 0,
    });
    for _ in usage.ticks..ticks {
        if request_type == 5 {
            break;
        }
        usage.level = if rate == 0 {
            0.0
        } else {
            usage.level + rate as f32 / 60.0
        };
    }
    usage.ticks = ticks;
    usage
}

fn consume_budget(lua: &Lua, handle: &StateHandle, types: &[u32]) {
    let players = player_count(lua);
    let now = with_world(lua, |world| world.scheduler.now());
    let mut state = handle.0.borrow_mut();
    for &request_type in types {
        let usage = settle(&mut state, request_type, players, now);
        usage.level = (usage.level - 1.0).max(0.0);
    }
}

fn fire_updates(
    lua: &Lua,
    handle: &StateHandle,
    view: &DataStoreView,
    full_key: &str,
    value: &Json,
) {
    let underlying = view.underlying_key();
    let subscriptions: Vec<(Function, Rc<Cell<bool>>)> = {
        let mut state = handle.0.borrow_mut();
        state
            .updates
            .retain(|subscription| subscription.active.get());
        state
            .updates
            .iter()
            .filter(|subscription| {
                subscription.active.get()
                    && subscription.underlying == underlying
                    && subscription.full_key == full_key
            })
            .map(|subscription| (subscription.callback.clone(), subscription.active.clone()))
            .collect()
    };
    for (callback, active) in subscriptions {
        if !active.get() {
            continue;
        }
        let argument = match storage_value::json_to_lua(lua, value) {
            Ok(value) => value,
            Err(error) => {
                with_world(lua, |world| world.push_log(MessageType::Error, error.0));
                continue;
            }
        };
        if let Err(error) = spawn(lua, callback, argument) {
            with_world(lua, |world| {
                world.push_log(MessageType::Error, lua_error_message(&error))
            });
        }
    }
}

fn get_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    if let Some(options) = a.opt_instance(1)? {
        let is_get_options =
            with_world(lua, |world| world.dom.is_a(options, "DataStoreGetOptions"));
        if !is_get_options {
            return Err(ScriptError(
                "InvalidRequest: options must be a DataStoreGetOptions instance.".into(),
            ));
        }
    }
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let ordered = view.store.borrow().kind == StoreKind::Ordered;
    consume_budget(lua, &handle, if ordered { &[13] } else { &[9, 0] });
    let snapshot = {
        let store = view.store.borrow();
        let Some(history) = store.keys.get(&full_key) else {
            return nothing(lua);
        };
        let Some(version) = history.current() else {
            return nothing(lua);
        };
        Some((history.created_at_ms, version.clone()))
    };
    let Some((created_at, version)) = snapshot else {
        return nothing(lua);
    };
    if ordered {
        return value_info_outcome(lua, Some(&version.value), None);
    }
    let info = insert_key_info(lua, &handle, created_at, &version)?;
    value_info_outcome(lua, Some(&version.value), Some(info))
}

fn set_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    if a.len() < 2 {
        return Err(a.missing(1));
    }
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let ordered = view.store.borrow().kind == StoreKind::Ordered;
    let value = data_value(lua, a.get(1))?;
    let value = if ordered {
        ordered_value(value)?
    } else {
        value
    };
    let user_ids = user_ids_from_lua(lua, a.get(2))?;
    let metadata = if let Some(options) = a.opt_instance(3)? {
        let is_set_options =
            with_world(lua, |world| world.dom.is_a(options, "DataStoreSetOptions"));
        if !is_set_options {
            return Err(ScriptError(
                "InvalidRequest: options must be a DataStoreSetOptions instance.".into(),
            ));
        }
        if ordered {
            empty_metadata()
        } else {
            let metadata = handle.0.borrow().set_metadata.get(&options).cloned();
            within_metadata_limits(metadata.unwrap_or_else(empty_metadata))?
        }
    } else {
        empty_metadata()
    };
    let (version_id, timestamp) = allocate_version(lua, &handle);
    let version = Version {
        id: version_id.clone(),
        created_at_ms: timestamp,
        value: value.clone(),
        user_ids: if ordered { Vec::new() } else { user_ids },
        metadata: if ordered { empty_metadata() } else { metadata },
        is_deleted: false,
    };
    {
        let mut store = view.store.borrow_mut();
        commit(&mut store, &full_key, version)?;
    }
    fire_updates(lua, &handle, &view, &full_key, &value);
    consume_budget(lua, &handle, if ordered { &[14, 4] } else { &[10, 1] });
    if ordered {
        nothing(lua)
    } else {
        Outcome::ret(lua, version_id)
    }
}

fn increment_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let delta = opt_int_arg(a, 1, 1)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let ordered = view.store.borrow().kind == StoreKind::Ordered;
    let user_ids = user_ids_from_lua(lua, a.get(2))?;
    let metadata = if let Some(options) = a.opt_instance(3)? {
        let is_options = with_world(lua, |world| {
            world.dom.is_a(options, "DataStoreIncrementOptions")
        });
        if !is_options {
            return Err(ScriptError(
                "InvalidRequest: options must be a DataStoreIncrementOptions instance.".into(),
            ));
        }
        if ordered {
            empty_metadata()
        } else {
            let metadata = handle.0.borrow().increment_metadata.get(&options).cloned();
            within_metadata_limits(metadata.unwrap_or_else(empty_metadata))?
        }
    } else {
        empty_metadata()
    };
    let old_value = {
        let store = view.store.borrow();
        store
            .keys
            .get(&full_key)
            .and_then(|history| history.current())
            .map(|version| version.value.clone())
    };
    let current = match old_value {
        Some(value) => json_integer(&value)
            .ok_or_else(|| ScriptError("InvalidRequest: Existing value is not a number.".into()))?,
        None => 0,
    };
    let Some(new_value) = current.checked_add(delta) else {
        return Err(ScriptError("InvalidRequest: Increment overflow.".into()));
    };
    let json_value = Json::Number(Number::from(new_value));
    let (version_id, timestamp) = allocate_version(lua, &handle);
    let version = Version {
        id: version_id,
        created_at_ms: timestamp,
        value: json_value.clone(),
        user_ids: if ordered { Vec::new() } else { user_ids },
        metadata: if ordered { empty_metadata() } else { metadata },
        is_deleted: false,
    };
    let key_created = {
        let mut store = view.store.borrow_mut();
        commit(&mut store, &full_key, version.clone())?
    };
    fire_updates(lua, &handle, &view, &full_key, &json_value);
    consume_budget(lua, &handle, if ordered { &[14, 4] } else { &[10, 1] });
    if ordered {
        return Outcome::ret(lua, new_value);
    }
    let info = insert_key_info(lua, &handle, key_created, &version)?;
    Outcome::ret(lua, (new_value, info))
}

fn remove_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let ordered = view.store.borrow().kind == StoreKind::Ordered;
    let previous = {
        let store = view.store.borrow();
        store.keys.get(&full_key).and_then(|history| {
            history
                .current()
                .map(|version| (history.created_at_ms, version.clone()))
        })
    };
    let Some((created_at, previous)) = previous else {
        return nothing(lua);
    };
    let (version_id, timestamp) = allocate_version(lua, &handle);
    let tombstone = Version {
        id: version_id,
        created_at_ms: timestamp,
        value: Json::Null,
        user_ids: Vec::new(),
        metadata: empty_metadata(),
        is_deleted: true,
    };
    {
        let mut store = view.store.borrow_mut();
        commit(&mut store, &full_key, tombstone)?;
    }
    fire_updates(lua, &handle, &view, &full_key, &Json::Null);
    consume_budget(lua, &handle, if ordered { &[16, 4] } else { &[12, 1] });
    if ordered {
        value_info_outcome(lua, Some(&previous.value), None)
    } else {
        let info = insert_key_info(lua, &handle, created_at, &previous)?;
        value_info_outcome(lua, Some(&previous.value), Some(info))
    }
}

fn update_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let transform = a.function(1)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let ordered = view.store.borrow().kind == StoreKind::Ordered;
    for attempt in 1..=MAX_UPDATE_ATTEMPTS {
        let (revision, created_at, current) = {
            let store = view.store.borrow();
            let (revision, created_at, current) = match store.keys.get(&full_key) {
                Some(history) => (
                    history.revision,
                    Some(history.created_at_ms),
                    history.current().cloned(),
                ),
                None => (0, None, None),
            };
            (revision, created_at, current)
        };
        let old_lua = match &current {
            Some(version) => storage_value::json_to_lua(lua, &version.value)?,
            None => LuaValue::Nil,
        };
        let old_info = match (&current, created_at, ordered) {
            (Some(version), Some(created_at), false) => {
                Some(insert_key_info(lua, &handle, created_at, version)?)
            }
            _ => None,
        };
        let old_info_lua = old_info.map_or(LuaValue::Nil, LuaValue::UserData);
        let returned = match transform.call::<MultiValue>((old_lua, old_info_lua)) {
            Ok(returned) => returned,
            Err(error) => {
                with_world(lua, |world| {
                    world.push_log(MessageType::Error, lua_error_message(&error))
                });
                return nothing(lua);
            }
        };
        let returned: Vec<LuaValue> = returned.into_iter().collect();
        let first = returned.first().cloned().unwrap_or(LuaValue::Nil);
        if first.is_nil() {
            return Outcome::ret(lua, LuaValue::Nil);
        }
        let value = data_value(lua, &first)?;
        let value = if ordered {
            ordered_value(value)?
        } else {
            value
        };
        let user_ids = match returned.get(1) {
            Some(value) if !value.is_nil() => user_ids_from_lua(lua, value)?,
            _ => Vec::new(),
        };
        let metadata = match returned.get(2) {
            Some(value) if !value.is_nil() && !ordered => metadata_from_lua(lua, value)?,
            _ => empty_metadata(),
        };
        let unchanged = {
            let store = view.store.borrow();
            store
                .keys
                .get(&full_key)
                .map_or(0, |history| history.revision)
                == revision
        };
        if !unchanged {
            if attempt == MAX_UPDATE_ATTEMPTS {
                return Err(ScriptError(
                    "UpdateConflict: Exceeded max number of retries.".into(),
                ));
            }
            continue;
        }
        let (version_id, timestamp) = allocate_version(lua, &handle);
        let version = Version {
            id: version_id,
            created_at_ms: timestamp,
            value: value.clone(),
            user_ids: if ordered { Vec::new() } else { user_ids },
            metadata: if ordered { empty_metadata() } else { metadata },
            is_deleted: false,
        };
        let key_created = {
            let mut store = view.store.borrow_mut();
            commit(&mut store, &full_key, version.clone())?
        };
        fire_updates(lua, &handle, &view, &full_key, &value);
        consume_budget(
            lua,
            &handle,
            if ordered {
                &[13, 14, 4]
            } else {
                &[9, 0, 10, 1]
            },
        );
        if ordered {
            return value_info_outcome(lua, Some(&value), None);
        }
        let info = insert_key_info(lua, &handle, key_created, &version)?;
        return value_info_outcome(lua, Some(&value), Some(info));
    }
    Err(ScriptError(
        "UpdateConflict: Exceeded max number of retries.".into(),
    ))
}

fn get_version_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let version = version_arg(a, 1)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    consume_budget(lua, &handle, &[9, 7]);
    let snapshot = {
        let store = view.store.borrow();
        let Some(history) = store.keys.get(&full_key) else {
            return nothing(lua);
        };
        history
            .versions
            .iter()
            .find(|entry| entry.id == version && !entry.is_deleted)
            .map(|entry| (history.created_at_ms, entry.clone()))
    };
    match snapshot {
        Some((created_at, entry)) => {
            let info = insert_key_info(lua, &handle, created_at, &entry)?;
            value_info_outcome(lua, Some(&entry.value), Some(info))
        }
        None => nothing(lua),
    }
}

fn get_version_at_time_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let timestamp = int_arg(a, 1)?;
    let handle = state(lua)?;
    let now = raw_now_ms(lua, &handle);
    if timestamp <= 0 || timestamp > now + 600_000 {
        return Err(ScriptError(
            "InvalidTimestamp: Timestamp must be positive and not more than ten minutes in the future."
                .into(),
        ));
    }
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    consume_budget(lua, &handle, &[9]);
    let snapshot = {
        let store = view.store.borrow();
        let Some(history) = store.keys.get(&full_key) else {
            return nothing(lua);
        };
        history
            .versions
            .iter()
            .rev()
            .find(|entry| entry.created_at_ms <= timestamp)
            .filter(|entry| !entry.is_deleted)
            .map(|entry| (history.created_at_ms, entry.clone()))
    };
    match snapshot {
        Some((created_at, entry)) => {
            let info = insert_key_info(lua, &handle, created_at, &entry)?;
            value_info_outcome(lua, Some(&entry.value), Some(info))
        }
        None => nothing(lua),
    }
}

fn list_keys_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let prefix = a.opt_string(0)?.unwrap_or_default();
    let page_size = opt_int_arg(a, 1, 0)?;
    let page_size = if page_size <= 0 {
        50
    } else {
        page_size as usize
    };
    let cursor = a.opt_string(2)?.unwrap_or_default();
    let exclude_deleted = a.bool_or(3, false)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    consume_budget(lua, &handle, &[11, 6]);
    let mut keys: Vec<String> = {
        let store = view.store.borrow();
        store
            .keys
            .iter()
            .filter_map(|(full_key, history)| {
                if exclude_deleted && history.current().is_none() {
                    return None;
                }
                let visible = view.visible_key(full_key)?;
                if visible.starts_with(&prefix) {
                    Some(visible)
                } else {
                    None
                }
            })
            .collect()
    };
    keys.sort();
    if !cursor.is_empty() {
        keys.retain(|key| key.as_str() > cursor.as_str());
    }
    let listing = pages::create_keys(lua, "DataStoreKeyPages", keys, page_size)?;
    Outcome::ret(lua, listing)
}

fn list_versions_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let ascending = if a.get(1).is_nil() {
        true
    } else {
        a.enum_value(lua, 1, "SortDirection")? == 0
    };
    let min_date = opt_int_arg(a, 2, 0)?;
    let max_date = opt_int_arg(a, 3, 0)?;
    let page_size = opt_int_arg(a, 4, 0)?;
    let page_size = if page_size <= 0 {
        1024
    } else {
        page_size as usize
    };
    if min_date < 0 || max_date < 0 {
        return Err(ScriptError(
            "InvalidRequest: minDate and maxDate must be non-negative.".into(),
        ));
    }
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    consume_budget(lua, &handle, &[11, 6]);
    let mut entries: Vec<(String, i64, bool, usize)> = {
        let store = view.store.borrow();
        store
            .keys
            .get(&full_key)
            .map(|history| {
                history
                    .versions
                    .iter()
                    .enumerate()
                    .filter(|(_, version)| {
                        (min_date == 0 || version.created_at_ms >= min_date)
                            && (max_date == 0 || version.created_at_ms <= max_date)
                    })
                    .map(|(index, version)| {
                        (
                            version.id.clone(),
                            version.created_at_ms,
                            version.is_deleted,
                            index,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    entries.sort_by_key(|a| (a.1, a.3));
    if !ascending {
        entries.reverse();
    }
    let entries: Vec<(String, i64, bool)> = entries
        .into_iter()
        .map(|(version, created, deleted, _)| (version, created, deleted))
        .collect();
    let listing = pages::create_versions(lua, "DataStoreVersionPages", entries, page_size)?;
    Outcome::ret(lua, listing)
}

fn remove_version_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let version = version_arg(a, 1)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    consume_budget(lua, &handle, &[8]);
    let mut store = view.store.borrow_mut();
    let there = (store.keys.get(&full_key))
        .is_some_and(|history| history.versions.iter().any(|v| v.id == version));
    if there {
        store.write(&data_store_files::removal_record(&full_key, &version))?;
        forget_version(&mut store, &full_key, &version);
    }
    drop(store);
    Outcome::ret(lua, ())
}

fn list_data_stores_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let prefix = a.opt_string(0)?.unwrap_or_default();
    let page_size = opt_int_arg(a, 1, 0)?;
    let page_size = if page_size <= 0 {
        32
    } else {
        page_size as usize
    };
    let cursor = a.opt_string(2)?.unwrap_or_default();
    let handle = state(lua)?;
    consume_budget(lua, &handle, &[11, 6]);
    let mut infos: FxHashMap<String, (i64, i64)> = FxHashMap::default();
    {
        let stores = handle.0.borrow();
        for (underlying, store) in &stores.stores {
            if underlying.kind != StoreKind::Data {
                continue;
            }
            let store = store.borrow();
            let Some(created) = store.created_at_ms else {
                continue;
            };
            if store.keys.is_empty() {
                continue;
            }
            if !store.name.starts_with(&prefix) {
                continue;
            }
            infos
                .entry(store.name.clone())
                .and_modify(|(old_created, old_updated)| {
                    *old_created = (*old_created).min(created);
                    *old_updated = (*old_updated).max(store.updated_at_ms);
                })
                .or_insert((created, store.updated_at_ms));
        }
    }
    let mut entries: Vec<(String, i64, i64)> = infos
        .into_iter()
        .map(|(name, (created, updated))| (name, created, updated))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if !cursor.is_empty() {
        entries.retain(|entry| entry.0.as_str() > cursor.as_str());
    }
    let listing = pages::create_store_infos(lua, "DataStoreListingPages", entries, page_size)?;
    Outcome::ret(lua, listing)
}

fn batch_get_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let view = view_for(lua, this)?;
    if view.store.borrow().kind != StoreKind::Ordered {
        return Err(ScriptError(BATCH_GET_UNSUPPORTED.into()));
    }
    let LuaValue::Table(keys_table) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let len = keys_table.raw_len();
    let mut pairs = 0usize;
    for pair in keys_table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, _) = pair.map_err(|_| ScriptError("keys must be an array of strings".into()))?;
        let valid = match key {
            LuaValue::Integer(i) => i >= 1 && (i as usize) <= len,
            LuaValue::Number(n) => n >= 1.0 && (n as usize) <= len && n == n.trunc(),
            _ => false,
        };
        if !valid {
            return Err(ScriptError("keys must be an array of strings".into()));
        }
        pairs += 1;
    }
    if pairs != len {
        return Err(ScriptError("keys must be an array of strings".into()));
    }
    if len == 0 {
        return Err(ScriptError(
            "OrderedDataStore BatchGetAsync keys array cannot be empty.".into(),
        ));
    }
    if len > 100 {
        return Err(ScriptError(
            "OrderedDataStore BatchGetAsync exceeded the 100 key limit.".into(),
        ));
    }
    let mut keys = Vec::with_capacity(len);
    for index in 1..=len {
        let raw: LuaValue = keys_table
            .raw_get(index)
            .map_err(|_| ScriptError("keys must be an array of strings".into()))?;
        let raw_args = Args::new(MultiValue::from_vec(vec![raw]), "BatchGetAsync");
        let key = key_arg(&raw_args, 0)?;
        let full_key = view.full_key(&key)?;
        keys.push((key, full_key));
    }
    let handle = state(lua)?;
    consume_budget(lua, &handle, &[13]);
    let results = {
        let store = view.store.borrow();
        keys.into_iter()
            .filter_map(|(key, full_key)| {
                let value = store
                    .keys
                    .get(&full_key)
                    .and_then(|history| history.current())
                    .map(|version| version.value.clone())
                    .filter(|value| !value.is_null());
                value.map(|value| (key, value))
            })
            .collect::<Vec<_>>()
    };
    let result = lua.create_table()?;
    for (key, value) in results {
        let entry = lua.create_table()?;
        entry.set("value", storage_value::json_to_lua(lua, &value)?)?;
        result.set(key.as_str(), entry)?;
    }
    Outcome::ret(lua, result)
}

fn on_update(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let key = key_arg(a, 0)?;
    let callback = a.function(1)?;
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    let full_key = view.full_key(&key)?;
    let underlying = view.underlying_key();
    consume_budget(lua, &handle, &[5]);
    let active = Rc::new(Cell::new(true));
    let id = {
        let mut state = handle.0.borrow_mut();
        state
            .updates
            .retain(|subscription| subscription.active.get());
        state.next_subscription += 1;
        let id = state.next_subscription;
        state.updates.push(UpdateSubscription {
            id,
            underlying,
            full_key,
            callback,
            active: active.clone(),
        });
        id
    };
    let weak = Rc::downgrade(&handle.0);
    let active_holder = active.clone();
    let disconnect = Rc::new(move || {
        active_holder.set(false);
        if let Some(state) = weak.upgrade() {
            state
                .borrow_mut()
                .updates
                .retain(|subscription| subscription.id != id);
        }
    });
    let connection = SignalConnection::new(active, disconnect);
    let userdata = lua.create_userdata(connection)?;
    Outcome::ret(lua, userdata)
}

fn default_limit(request_type: u32) -> (i64, i64) {
    match request_type {
        0 | 1 | 2 | 9 | 10 | 12 | 13 => (60, 40),
        3 | 6 | 7 | 8 | 11 | 15 => (5, 2),
        4 | 14 | 16 => (30, 5),
        _ => (0, 0),
    }
}

fn player_count(lua: &Lua) -> i64 {
    with_world(lua, |world| {
        world
            .dom
            .find_service("Players")
            .map(|players| {
                world
                    .dom
                    .children(players)
                    .iter()
                    .filter(|&&child| world.dom.is_a(child, "Player"))
                    .count() as i64
            })
            .unwrap_or(0)
    })
}

fn max_base_limit(request_type: u32) -> Option<(i64, i64)> {
    match request_type {
        0 | 1 => Some((60, 40)),
        3 | 6 | 7 | 8 => Some((5, 2)),
        4 => Some((30, 5)),
        9..=16 => Some((10000, 200)),
        _ => None,
    }
}

fn request_budget(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let request_type = a.enum_value(lua, 0, "DataStoreRequestType")?;
    let handle = state(lua)?;
    let players = player_count(lua);
    let now = with_world(lua, |world| world.scheduler.now());
    let types = match request_type {
        2 => vec![0, 1],
        other => vec![other],
    };
    let mut state = handle.0.borrow_mut();
    let level = types
        .into_iter()
        .map(|kind| settle(&mut state, kind, players, now).level)
        .fold(f32::MAX, f32::min);
    drop(state);
    Outcome::ret(lua, level.floor() as i64)
}

fn set_rate_limit(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let request_type = a.enum_value(lua, 0, "DataStoreRequestType")?;
    let base_limit = int_arg(a, 1)?;
    let per_player_limit = int_arg(a, 2)?;
    let type_name =
        crate::types::enums::item_name(lua, a.get(0), "DataStoreRequestType").unwrap_or_default();
    if matches!(request_type, 2 | 5) {
        return Err(ScriptError(format!(
            "SetRateLimitForRequestType: Does not apply to DataStoreRequestType.{type_name}."
        )));
    }
    let Some((max_base, max_per_player)) = max_base_limit(request_type) else {
        return Err(ScriptError(
            "InvalidRequest: Unknown DataStoreRequestType.".into(),
        ));
    };
    if !(0..=max_base).contains(&base_limit) {
        return Err(ScriptError(format!(
            "SetRateLimitForRequestType: proposed base limit {base_limit} for DataStoreRequestType.{type_name} is out of range [0, {max_base}]."
        )));
    }
    if !(0..=max_per_player).contains(&per_player_limit) {
        return Err(ScriptError(format!(
            "InvalidRequest: perPlayerLimit must be 0..{max_per_player}."
        )));
    }
    let handle = state(lua)?;
    let players = player_count(lua);
    let now = with_world(lua, |world| world.scheduler.now());
    let mut state = handle.0.borrow_mut();
    settle(&mut state, request_type, players, now);
    state
        .rate_limits
        .insert(request_type, (base_limit, per_player_limit));
    drop(state);
    Outcome::ret(lua, ())
}

fn options_metadata_get(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let handle = state(lua)?;
    let cls = with_world(lua, |world| world.dom.class_name(this).to_owned());
    let metadata = {
        let state = handle.0.borrow();
        let map = if cls == "DataStoreIncrementOptions" {
            &state.increment_metadata
        } else {
            &state.set_metadata
        };
        map.get(&this).cloned().unwrap_or_else(empty_metadata)
    };
    Outcome::ret(lua, metadata_table(lua, &metadata)?)
}

fn options_metadata_set(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let metadata = options_dictionary(lua, a)?;
    let handle = state(lua)?;
    let cls = with_world(lua, |world| world.dom.class_name(this).to_owned());
    let mut state = handle.0.borrow_mut();
    if cls == "DataStoreIncrementOptions" {
        state.increment_metadata.insert(this, metadata);
    } else {
        state.set_metadata.insert(this, metadata);
    }
    drop(state);
    Outcome::ret(lua, ())
}

fn set_experimental_features(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let json = options_dictionary(lua, a)?;
    let handle = state(lua)?;
    handle.0.borrow_mut().experimental.insert(this, json);
    Outcome::ret(lua, ())
}

fn key_info_metadata(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let handle = state(lua)?;
    let metadata = handle
        .0
        .borrow()
        .key_infos
        .get(&this)
        .map(|data| data.metadata.clone())
        .unwrap_or_else(empty_metadata);
    Outcome::ret(lua, metadata_table(lua, &metadata)?)
}

fn key_info_user_ids(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let handle = state(lua)?;
    let ids = handle
        .0
        .borrow()
        .key_infos
        .get(&this)
        .map(|data| data.user_ids.clone())
        .unwrap_or_default();
    Outcome::ret(lua, user_ids_to_lua(lua, &ids)?)
}

fn get_sorted_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    ensure_server(lua, CLIENT_DENIED)?;
    let ascending = a.bool_or(0, false)?;
    let page_size = if a.get(1).is_nil() {
        50
    } else {
        int_arg(a, 1)?
    };
    if !(1..=100).contains(&page_size) {
        return Err(ScriptError(
            "Expected an integer page size from 1 to 100".into(),
        ));
    }
    let min_value = if a.get(2).is_nil() {
        None
    } else {
        Some(
            int_arg(a, 2)
                .map_err(|_| ScriptError("MinValueInvalid: MinValue must be an integer.".into()))?,
        )
    };
    let max_value = if a.get(3).is_nil() {
        None
    } else {
        Some(
            int_arg(a, 3)
                .map_err(|_| ScriptError("MaxValueInvalid: MaxValue must be an integer.".into()))?,
        )
    };
    if let (Some(min), Some(max)) = (min_value, max_value)
        && max < min
    {
        return Err(ScriptError(
            "MinMaxOrderInvalid: MaxValue must be greater than or equal to MinValue.".into(),
        ));
    }
    let handle = state(lua)?;
    let view = view_for(lua, this)?;
    consume_budget(lua, &handle, &[15, 3]);
    let entries: Vec<(String, Json)> = {
        let store = view.store.borrow();
        store
            .keys
            .iter()
            .filter_map(|(full_key, history)| {
                let visible = view.visible_key(full_key)?;
                let version = history.current()?;
                let value = json_integer(&version.value)?;
                if min_value.is_some_and(|min| value < min)
                    || max_value.is_some_and(|max| value > max)
                {
                    return None;
                }
                Some((visible, value))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(key, value)| (key, Json::Number(Number::from(value))))
            .collect()
    };
    let mut entries = entries;
    entries.sort_by(|a, b| {
        let av = a.1.as_i64().unwrap_or(0);
        let bv = b.1.as_i64().unwrap_or(0);
        if ascending {
            av.cmp(&bv).then_with(|| a.0.cmp(&b.0))
        } else {
            bv.cmp(&av).then_with(|| a.0.cmp(&b.0))
        }
    });
    let listing = pages::create(lua, "DataStorePages", entries, page_size as usize)?;
    Outcome::ret(lua, listing)
}

/// The stores' methods were previously written in Luau; all behavior now
/// lives in Rust over owned state so versions, metadata and pages share
/// one snapshot model.
pub(super) fn luau_source(_owner: &str, _name: &str) -> Option<&'static str> {
    None
}

/// Shared helpers for the DataStore sources, kept for the global
/// `std.datastore` table installed by `api::globals`.
pub(crate) fn datastore_helpers(lua: &Lua) -> mlua::Result<Table> {
    let ds: Table = lua
        .load(include_str!("../../luau/datastore.luau"))
        .set_name("=[rook] DataStore")
        .call((
            lua.globals().get::<LuaValue>("error")?,
            lua.globals().get::<LuaValue>("type")?,
            lua.globals().get::<LuaValue>("typeof")?,
            lua.globals().get::<LuaValue>("tostring")?,
            lua.globals().get::<LuaValue>("pairs")?,
            lua.globals().get::<LuaValue>("setmetatable")?,
        ))?;
    ds.set("pages", lua.create_function(super::pages::ordered)?)?;
    Ok(ds)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("DataStoreService", "GetDataStore") => get_data_store,
        ("DataStoreService", "GetGlobalDataStore") => get_global_data_store,
        ("DataStoreService", "GetOrderedDataStore") => get_ordered_data_store,
        ("DataStoreService", "GetRequestBudgetForRequestType") => request_budget,
        ("DataStoreService", "SetRateLimitForRequestType") => set_rate_limit,
        ("DataStoreService", "ListDataStoresAsync") => list_data_stores_async,
        ("GlobalDataStore", "GetAsync") => get_async,
        ("GlobalDataStore", "SetAsync") => set_async,
        ("GlobalDataStore", "UpdateAsync") => update_async,
        ("GlobalDataStore", "IncrementAsync") => increment_async,
        ("GlobalDataStore", "RemoveAsync") => remove_async,
        ("GlobalDataStore", "OnUpdate") => on_update,
        ("GlobalDataStore", "BatchGetAsync") => batch_get_async,
        ("OrderedDataStore", "GetSortedAsync") => get_sorted_async,
        ("DataStore", "GetVersionAsync") => get_version_async,
        ("DataStore", "GetVersionAtTimeAsync") => get_version_at_time_async,
        ("DataStore", "ListKeysAsync") => list_keys_async,
        ("DataStore", "ListVersionsAsync") => list_versions_async,
        ("DataStore", "RemoveVersionAsync") => remove_version_async,
        ("DataStoreKeyInfo", "GetMetadata") => key_info_metadata,
        ("DataStoreKeyInfo", "GetUserIds") => key_info_user_ids,
        ("DataStoreSetOptions", "GetMetadata") | ("DataStoreIncrementOptions", "GetMetadata") => {
            options_metadata_get
        }
        ("DataStoreSetOptions", "SetMetadata") | ("DataStoreIncrementOptions", "SetMetadata") => {
            options_metadata_set
        }
        ("DataStoreOptions", "SetExperimentalFeatures") => set_experimental_features,
        _ => return None,
    })
}
