//! CollectionService's collection members (version 744): the live
//! `Collection` handles created by `CreateCollection`, their query-driven
//! callbacks, and the reverse lookup `GetCollections`. The legacy
//! `GetCollection` returns the five supported classes in the DataModel.
//!
//! Collections live on the DataModel's world, so each game session owns its
//! own set. Membership is re-evaluated against the selector whenever the
//! tree or a callback changes; additions call `OnAdded` before becoming
//! visible and removals call `OnRemoved` after leaving.

use mlua::{
    AnyUserData, Function, Lua, MetaMethod, MultiValue, Table, UserData, UserDataFields,
    UserDataMethods, UserDataRef, Value as LuaValue,
};
use rook_dom::{Change, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::instance::push_instance;
use crate::api::methods::{RawMethod, mutate, ret_instances};
use crate::runtime::ctx::args::{Args, cast_name, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, lua_error_message, with_world};
use crate::runtime::world::MessageType;
use crate::styles::query::{Query, parse_query};
use crate::types::err;
use crate::types::members::{Wording, not_a_member};

const LEGACY_CLASSES: [&str; 5] = [
    "Configuration",
    "CustomEvent",
    "CustomEventReceiver",
    "Dialog",
    "VehicleSeat",
];

const RUN_CALLBACKS: [&str; 5] = [
    "OnHeartbeat",
    "OnPreRender",
    "OnPreAnimation",
    "OnPreSimulation",
    "OnPostSimulation",
];

#[derive(Debug, Default)]
pub(crate) struct Collections {
    next_id: u64,
    pub(crate) states: FxHashMap<u64, CollectionState>,
    reconciling: bool,
}

#[derive(Debug)]
pub(crate) struct CollectionState {
    query_text: String,
    query: Query,
    root: Option<InstanceId>,
    enabled: bool,
    destroyed: bool,
    members: Vec<InstanceId>,
    callbacks: FxHashMap<String, Function>,
}

/// A `Collection` datatype value. The state it names lives on the World, so
/// handles compare equal and a collection keeps tracking with no script
/// variable left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LCollection(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LCallbackNamespace {
    collection: u64,
    kind: CallbackKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallbackKind {
    Property,
    Attribute,
}

impl CallbackKind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Property => "OnPropertyChanged.",
            Self::Attribute => "OnAttributeChanged.",
        }
    }

    fn owner(self) -> &'static str {
        match self {
            Self::Property => "OnPropertyChanged",
            Self::Attribute => "OnAttributeChanged",
        }
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let methods = lua.create_table()?;
    methods.set("Destroy", api_fn(lua, collection_destroy)?)?;
    methods.set("ForEach", api_fn(lua, collection_for_each)?)?;
    methods.set("GetCount", api_fn(lua, collection_get_count)?)?;
    methods.set_readonly(true);
    lua.set_named_registry_value("rook.collection.methods", methods)
}

impl UserData for LCollection {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Collection");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, a: &Self, b: UserDataRef<Self>| {
            Ok(a.0 == b.0)
        });
        m.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Collection"));
        m.add_meta_method(MetaMethod::Index, |lua, t, key: LuaValue| {
            let LuaValue::String(name) = &key else {
                return Err(not_a_member(&key, "Collection", Wording::Plain));
            };
            let name = name.to_str()?;
            match &*name {
                "Enabled" => Ok(LuaValue::Boolean(with_world(lua, |w| {
                    w.collections.states.get(&t.0).is_some_and(|s| s.enabled)
                }))),
                "Query" => {
                    let text = with_world(lua, |w| {
                        w.collections.states.get(&t.0).map(|s| s.query_text.clone())
                    });
                    Ok(match text {
                        Some(text) => LuaValue::String(lua.create_string(&text)?),
                        None => LuaValue::Nil,
                    })
                }
                "Root" => {
                    let root = with_world(lua, |w| {
                        w.collections
                            .states
                            .get(&t.0)
                            .and_then(|s| s.root)
                            .filter(|&root| w.dom.get(root).is_some())
                    });
                    Ok(match root {
                        Some(id) => LuaValue::UserData(push_instance(lua, id)?),
                        None => LuaValue::Nil,
                    })
                }
                "OnPropertyChanged" => Ok(LuaValue::UserData(lua.create_userdata(
                    LCallbackNamespace {
                        collection: t.0,
                        kind: CallbackKind::Property,
                    },
                )?)),
                "OnAttributeChanged" => Ok(LuaValue::UserData(lua.create_userdata(
                    LCallbackNamespace {
                        collection: t.0,
                        kind: CallbackKind::Attribute,
                    },
                )?)),
                "Destroy" | "ForEach" | "GetCount" => {
                    let methods: Table = lua.named_registry_value("rook.collection.methods")?;
                    methods.raw_get::<LuaValue>(&*name)
                }
                other if other.starts_with("On") => Ok(callback_value(lua, t.0, other)),
                _ => Err(not_a_member(&key, "Collection", Wording::Plain)),
            }
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |lua, t, (key, value): (LuaValue, LuaValue)| {
                let LuaValue::String(name) = &key else {
                    return Err(not_a_member(&key, "Collection", Wording::Plain));
                };
                let name = name.to_str()?.to_string();
                match name.as_str() {
                    "Enabled" => set_enabled(lua, t.0, &value).map_err(script_err),
                    "Query" | "Root" => Err(err(format!(
                        "{name} member of Collection is read-only and cannot be assigned to"
                    ))),
                    "OnPropertyChanged" | "OnAttributeChanged" => Err(err(format!(
                        "{name} is assigned a named callback, such as {name}.Color"
                    ))),
                    other if other.starts_with("On") => {
                        assign_callback(lua, t.0, other, value).map_err(script_err)
                    }
                    _ => Err(not_a_member(&key, "Collection", Wording::Plain)),
                }
            },
        );
    }
}

impl UserData for LCallbackNamespace {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, a: &Self, b: UserDataRef<Self>| {
            Ok(a.collection == b.collection && a.kind == b.kind)
        });
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            Ok(format!("{} of Collection", t.kind.owner()))
        });
        m.add_meta_method(MetaMethod::Index, |lua, t, key: LuaValue| {
            let LuaValue::String(name) = &key else {
                return Err(not_a_member(&key, t.kind.owner(), Wording::Plain));
            };
            let name = name.to_str()?;
            Ok(callback_value(lua, t.collection, &callback_key(t, &name)))
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |lua, t, (key, value): (LuaValue, LuaValue)| {
                let LuaValue::String(name) = &key else {
                    return Err(not_a_member(&key, t.kind.owner(), Wording::Plain));
                };
                let key = callback_key(t, &name.to_str()?);
                assign_callback(lua, t.collection, &key, value).map_err(script_err)
            },
        );
    }
}

fn callback_key(namespace: &LCallbackNamespace, name: &str) -> String {
    format!("{}{name}", namespace.kind.prefix())
}

fn callback_value(lua: &Lua, id: u64, key: &str) -> LuaValue {
    let f = with_world(lua, |w| {
        w.collections
            .states
            .get(&id)
            .and_then(|s| s.callbacks.get(key).cloned())
    });
    match f {
        Some(f) => LuaValue::Function(f),
        None => LuaValue::Nil,
    }
}

fn script_err(e: ScriptError) -> mlua::Error {
    err(e.0)
}

fn push_collection(lua: &Lua, id: u64) -> mlua::Result<AnyUserData> {
    let handles: Table =
        match lua.named_registry_value::<Option<Table>>("rook.collection.handles")? {
            Some(t) => t,
            None => {
                let t = lua.create_table()?;
                lua.set_named_registry_value("rook.collection.handles", &t)?;
                t
            }
        };
    if let LuaValue::UserData(ud) = handles.raw_get::<LuaValue>(id)? {
        return Ok(ud);
    }
    let ud = lua.create_userdata(LCollection(id))?;
    handles.raw_set(id, &ud)?;
    Ok(ud)
}

fn table_ret(lua: &Lua, table: Table) -> ApiResult<Outcome> {
    Outcome::ret(lua, table)
}

fn collection_ids(lua: &Lua) -> Vec<u64> {
    with_world(lua, |w| {
        let mut ids: Vec<u64> = w.collections.states.keys().copied().collect();
        ids.sort_unstable();
        ids
    })
}

/// Re-evaluate every live collection against the DataModel. Runs after
/// mutations and before reads, so membership and callbacks stay in step
/// without a separate engine tick. A mutation from a callback leaves the
/// guard set; the outer pass picks the new state up on its next round.
pub(crate) fn reconcile(lua: &Lua) -> ApiResult<()> {
    let run = with_world(lua, |w| {
        if w.collections.states.is_empty() || w.collections.reconciling {
            return false;
        }
        w.collections.reconciling = true;
        true
    });
    if !run {
        return Ok(());
    }
    let result = reconcile_passes(lua);
    with_world(lua, |w| {
        w.collections.reconciling = false;
    });
    result
}

fn reconcile_passes(lua: &Lua) -> ApiResult<()> {
    for _ in 0..10_000 {
        let mut changed = false;
        for id in collection_ids(lua) {
            let (exists, root) = with_world(lua, |w| match w.collections.states.get(&id) {
                Some(s) => (true, s.root),
                None => (false, None),
            });
            if !exists {
                continue;
            }
            let dead_root = with_world(lua, |w| root.is_some_and(|root| w.dom.is_destroyed(root)));
            if dead_root {
                let (members, callback, was_destroyed) = with_world(lua, |w| {
                    let Some(state) = w.collections.states.get_mut(&id) else {
                        return (Vec::new(), None, true);
                    };
                    let was_destroyed = state.destroyed;
                    let members = std::mem::take(&mut state.members);
                    let callback = state.callbacks.remove("OnRemoved");
                    if !was_destroyed {
                        state.destroyed = true;
                        state.enabled = false;
                        state.callbacks.clear();
                    }
                    state.root = None;
                    (members, callback, was_destroyed)
                });
                let had_members = !members.is_empty();
                if let Some(callback) = callback {
                    for member in members {
                        fire_callback(lua, callback.clone(), member, &[])?;
                    }
                }
                if was_destroyed || had_members {
                    changed = true;
                }
                continue;
            }
            let snapshot = with_world(lua, |w| {
                w.collections.states.get(&id).map(|s| {
                    (
                        s.destroyed,
                        s.enabled,
                        s.root,
                        s.query.clone(),
                        s.members.clone(),
                    )
                })
            });
            let Some((destroyed, enabled, root, query, stored)) = snapshot else {
                continue;
            };
            if destroyed || !enabled {
                if !stored.is_empty() {
                    let callback = with_world(lua, |w| {
                        let s = w.collections.states.get_mut(&id);
                        s.map(|s| {
                            s.members.clear();
                            s.callbacks.get("OnRemoved").cloned()
                        })
                    })
                    .flatten();
                    if let Some(callback) = callback {
                        for member in stored {
                            fire_callback(lua, callback.clone(), member, &[])?;
                        }
                    }
                    changed = true;
                }
                continue;
            }
            let Some(root) = root else {
                continue;
            };
            let matched = query.matching_descendants(lua, root);
            let matched_set: FxHashSet<InstanceId> = matched.iter().copied().collect();

            let stale: Vec<InstanceId> = stored
                .iter()
                .copied()
                .filter(|id| !matched_set.contains(id))
                .collect();
            if !stale.is_empty() {
                let callback = with_world(lua, |w| {
                    let state = w.collections.states.get_mut(&id)?;
                    state.members.retain(|m| matched_set.contains(m));
                    let active = !state.destroyed && state.enabled;
                    if active {
                        state.callbacks.get("OnRemoved").cloned()
                    } else {
                        None
                    }
                });
                if let Some(callback) = callback {
                    for member in stale {
                        fire_callback(lua, callback.clone(), member, &[])?;
                    }
                }
                changed = true;
            }

            let mut current: FxHashSet<InstanceId> = with_world(lua, |w| {
                w.collections
                    .states
                    .get(&id)
                    .map(|s| s.members.iter().copied().collect())
                    .unwrap_or_default()
            });
            for member in matched {
                if current.contains(&member) {
                    continue;
                }
                let callback = with_world(lua, |w| {
                    let state = w.collections.states.get(&id)?;
                    if state.destroyed || !state.enabled || state.members.contains(&member) {
                        return None;
                    }
                    Some(state.callbacks.get("OnAdded").cloned())
                });
                let Some(callback) = callback else {
                    continue;
                };
                if let Some(f) = callback {
                    fire_callback(lua, f, member, &[])?;
                }
                let inserted = with_world(lua, |w| {
                    let Some(state) = w.collections.states.get_mut(&id) else {
                        return false;
                    };
                    if state.destroyed || !state.enabled || state.members.contains(&member) {
                        return false;
                    }
                    state.members.push(member);
                    true
                });
                if inserted {
                    current.insert(member);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    Ok(())
}

fn fire_callback(
    lua: &Lua,
    func: Function,
    instance: InstanceId,
    extra: &[LuaValue],
) -> ApiResult<()> {
    let mut args = Vec::with_capacity(1 + extra.len());
    let ud = push_instance(lua, instance).map_err(ScriptError::from)?;
    args.push(LuaValue::UserData(ud));
    args.extend(extra.iter().cloned());
    if let Err(e) = crate::runtime::threads::spawn(lua, func, MultiValue::from_vec(args)) {
        with_world(lua, |w| {
            w.push_log(MessageType::Error, lua_error_message(&e))
        });
    }
    Ok(())
}

pub(super) fn create_collection(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let query_text = a.string(0)?;
    let query =
        parse_query(&query_text).map_err(|e| ScriptError(format!("Invalid selector: {e}")))?;
    let root = match a.opt_instance(1)? {
        Some(root) => root,
        None => mutate(lua, |w| w.dom.get_service("Workspace"))?,
    };
    let id = with_world(lua, |w| {
        let id = w.collections.next_id + 1;
        w.collections.next_id = id;
        w.collections.states.insert(
            id,
            CollectionState {
                query_text,
                query,
                root: Some(root),
                enabled: true,
                destroyed: false,
                members: Vec::new(),
                callbacks: FxHashMap::default(),
            },
        );
        id
    });
    reconcile(lua)?;
    let ud = push_collection(lua, id).map_err(ScriptError::from)?;
    Outcome::ret(lua, ud)
}

pub(super) fn get_collections(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(instance) = a.object(0)? else {
        return Outcome::ret(lua, lua.create_table()?);
    };
    reconcile(lua)?;
    let ids = with_world(lua, |w| {
        let mut ids: Vec<u64> = w
            .collections
            .states
            .iter()
            .filter(|(_, s)| !s.destroyed && s.enabled && s.members.contains(&instance))
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids
    });
    let values = ids
        .into_iter()
        .map(|id| push_collection(lua, id).map(LuaValue::UserData))
        .collect::<mlua::Result<Vec<_>>>()?;
    let table = lua.create_sequence_from(values)?;
    table_ret(lua, table)
}

pub(super) fn get_collection(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    let found = with_world(lua, |w| {
        if !LEGACY_CLASSES.contains(&class.as_str()) {
            return Vec::new();
        }
        let mut ids = w.dom.descendants(w.dom.root());
        ids.retain(|&id| w.dom.class_name(id) == class);
        ids
    });
    ret_instances(lua, &found)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("CollectionService", "CreateCollection") => create_collection,
        ("CollectionService", "GetCollections") => get_collections,
        ("CollectionService", "GetCollection") => get_collection,
        _ => return None,
    })
}

fn self_id(args: &mut Vec<LuaValue>, name: &str) -> ApiResult<u64> {
    let id = match args.first() {
        Some(LuaValue::UserData(ud)) => ud.borrow::<LCollection>().ok().map(|c| c.0),
        _ => None,
    };
    let Some(id) = id else {
        return Err(ScriptError(format!(
            "Expected ':' not '.' calling member function {name}"
        )));
    };
    args.remove(0);
    Ok(id)
}

fn collection_destroy(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "Destroy")?;
    let (members, callback) = with_world(lua, |w| {
        let Some(state) = w.collections.states.get_mut(&id) else {
            return (Vec::new(), None);
        };
        if state.destroyed {
            return (Vec::new(), None);
        }
        state.destroyed = true;
        state.enabled = false;
        let members = std::mem::take(&mut state.members);
        let callback = state.callbacks.remove("OnRemoved");
        state.callbacks.clear();
        (members, callback)
    });
    if let Some(callback) = callback {
        for member in members {
            fire_callback(lua, callback.clone(), member, &[])?;
        }
    }
    Outcome::ret(lua, ())
}

fn collection_get_count(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "GetCount")?;
    reconcile(lua)?;
    let count = with_world(lua, |w| {
        w.collections.states.get(&id).map_or(0, |s| s.members.len())
    });
    Outcome::ret(lua, count as i64)
}

fn collection_for_each(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "ForEach")?;
    let rest = Args::new(MultiValue::from_vec(v), "ForEach");
    let callback = rest.function(0)?;
    reconcile(lua)?;
    let (destroyed, members) = with_world(lua, |w| {
        w.collections
            .states
            .get(&id)
            .map_or((true, Vec::new()), |s| (s.destroyed, s.members.clone()))
    });
    if destroyed {
        return Err(ScriptError(
            "Cannot call ForEach on a destroyed Collection".into(),
        ));
    }
    for member in members {
        let ud = push_instance(lua, member).map_err(ScriptError::from)?;
        callback.call::<()>(ud).map_err(ScriptError::from)?;
    }
    Outcome::ret(lua, ())
}

fn set_enabled(lua: &Lua, id: u64, value: &LuaValue) -> ApiResult<()> {
    let LuaValue::Boolean(enabled) = value else {
        return Err(ScriptError(format!(
            "Unable to cast {} to bool",
            cast_name(value)
        )));
    };
    let previous = with_world(lua, |w| w.collections.states.get(&id).map(|s| s.enabled));
    let Some(previous) = previous else {
        return Ok(());
    };
    if previous == *enabled {
        return Ok(());
    }
    if !*enabled {
        let (members, callback) = with_world(lua, |w| {
            let Some(state) = w.collections.states.get_mut(&id) else {
                return (Vec::new(), None);
            };
            state.enabled = false;
            let members = std::mem::take(&mut state.members);
            let callback = state.callbacks.get("OnRemoved").cloned();
            (members, callback)
        });
        if let Some(callback) = callback {
            for member in members {
                fire_callback(lua, callback.clone(), member, &[])?;
            }
        }
        return Ok(());
    }
    with_world(lua, |w| {
        if let Some(state) = w.collections.states.get_mut(&id) {
            state.enabled = true;
        }
    });
    reconcile(lua)?;
    Ok(())
}

fn property_exists(name: &str) -> bool {
    let db = rook_reflection::database();
    db.classes()
        .iter()
        .any(|class| db.find_property(class.id, name).is_some())
}

fn event_exists(name: &str) -> bool {
    rook_reflection::members().classes.values().any(|class| {
        class
            .events
            .iter()
            .any(|event| event.name == name && event.security.is_none())
    })
}

fn assign_callback(lua: &Lua, id: u64, key: &str, value: LuaValue) -> ApiResult<()> {
    let LuaValue::Function(func) = value else {
        return Err(ScriptError(format!(
            "Unable to cast {} to function",
            type_name(&value)
        )));
    };
    if key == "OnPropertyChanged" || key == "OnAttributeChanged" {
        return Err(ScriptError(format!(
            "{key} is assigned a named callback, such as {key}.Color"
        )));
    }
    if let Some(suffix) = key.strip_prefix("OnPropertyChanged.") {
        if suffix.is_empty() || !property_exists(suffix) {
            return Err(ScriptError(format!(
                "{key} is not a valid property callback on Collection"
            )));
        }
    } else if let Some(suffix) = key.strip_prefix("OnAttributeChanged.") {
        if suffix.is_empty() {
            return Err(ScriptError(format!(
                "{key} is not a valid attribute callback on Collection"
            )));
        }
    } else if key != "OnAdded" && key != "OnRemoved" && !RUN_CALLBACKS.contains(&key) {
        let Some(event) = key.strip_prefix("On") else {
            return Err(ScriptError(format!(
                "{key} is not a valid member of Collection"
            )));
        };
        if !event_exists(event) {
            return Err(ScriptError(format!(
                "{key} is not a valid callback name on Collection"
            )));
        }
    }

    if key == "OnAdded" {
        // Existing members are already in the collection; make sure that is
        // current before the first assignment announces them.
        reconcile(lua)?;
    }
    let (exists, destroyed, duplicate) = with_world(lua, |w| match w.collections.states.get(&id) {
        Some(state) => (true, state.destroyed, state.callbacks.contains_key(key)),
        None => (false, false, false),
    });
    if !exists || destroyed {
        return Err(ScriptError(
            "Cannot assign a callback on a destroyed Collection".into(),
        ));
    }
    if duplicate {
        return Err(ScriptError(format!("Callback {key} is already assigned")));
    }
    with_world(lua, |w| {
        if let Some(state) = w.collections.states.get_mut(&id) {
            state.callbacks.insert(key.to_owned(), func.clone());
        }
    });
    if key == "OnAdded" {
        let members = with_world(lua, |w| {
            w.collections
                .states
                .get(&id)
                .map(|s| s.members.clone())
                .unwrap_or_default()
        });
        for member in members {
            fire_callback(lua, func.clone(), member, &[])?;
        }
    }
    Ok(())
}

/// Callbacks for a property or attribute changed while an instance is a
/// member, called from the journal dispatcher for each change.
pub(crate) fn on_change(lua: &Lua, change: &Change) {
    let (key, instance) = match change {
        Change::Property { id, property } => {
            let name = with_world(lua, |w| {
                let stored = w.dom.database().property(*property).name;
                crate::api::properties::changed_name(w, *id, stored).to_owned()
            });
            (format!("OnPropertyChanged.{name}"), *id)
        }
        Change::Attribute { id, name } => (format!("OnAttributeChanged.{name}"), *id),
        _ => return,
    };
    if with_world(lua, |w| w.collections.states.is_empty()) {
        return;
    }
    // Membership after the change decides whether the callback still
    // applies: an instance that stopped matching is skipped.
    if let Err(e) = reconcile(lua) {
        with_world(lua, |w| w.push_log(MessageType::Error, e.0));
    }
    let funcs = with_world(lua, |w| {
        let mut out = Vec::new();
        for state in w.collections.states.values() {
            if state.destroyed || !state.enabled || !state.members.contains(&instance) {
                continue;
            }
            if let Some(f) = state.callbacks.get(&key) {
                out.push(f.clone());
            }
        }
        out
    });
    for func in funcs {
        if let Err(e) = fire_callback(lua, func, instance, &[]) {
            with_world(lua, |w| w.push_log(MessageType::Error, e.0));
        }
    }
}

/// Event callbacks (`OnTouched`) for a signal firing on a member instance.
pub(crate) fn fire_event_callbacks(
    lua: &Lua,
    instance: InstanceId,
    event: &str,
    args: &[LuaValue],
) {
    if with_world(lua, |w| w.collections.states.is_empty()) {
        return;
    }
    let key = format!("On{event}");
    let run_event = with_world(lua, |w| {
        w.dom.is_a(instance, "RunService") && RUN_CALLBACKS.contains(&key.as_str())
    });
    let calls = with_world(lua, |w| {
        let mut out = Vec::new();
        for state in w.collections.states.values() {
            if state.destroyed || !state.enabled {
                continue;
            }
            let Some(f) = state.callbacks.get(&key) else {
                continue;
            };
            if run_event {
                for &member in &state.members {
                    out.push((f.clone(), member));
                }
            } else if state.members.contains(&instance) {
                out.push((f.clone(), instance));
            }
        }
        out
    });
    for (func, member) in calls {
        if let Err(e) = fire_callback(lua, func, member, args) {
            with_world(lua, |w| w.push_log(MessageType::Error, e.0));
        }
    }
}
