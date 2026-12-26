//! CollectionService's collection members (version 744): the live
//! `Collection` handles created by `CreateCollection`, their query-driven
//! callbacks, and the reverse lookup `GetCollections`. The legacy
//! `GetCollection` returns the five supported classes in the DataModel.
//!
//! Collections live on the DataModel's world, so each game session owns its
//! own set. The matches are re-evaluated against the selector whenever the
//! tree changes, and `GetCollections` answers from them at once. `GetCount`
//! and `ForEach` lose a member at once and gain it on the deferred queue,
//! where every callback runs: `OnRemoved`, `OnAdded`, then the changes and
//! events of members (docs/behavior/scripting/tags.md#collections).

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
use crate::runtime::world::{Job, MessageType};
use crate::styles::query::{Query, parse_query};
use crate::types::err;
use crate::types::members::{Wording, not_a_member};

pub(crate) const LEGACY_CLASSES: [&str; 5] = [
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
    changes: Vec<MemberChange>,
    settling: bool,
}

#[derive(Debug)]
struct MemberChange {
    collection: u64,
    callback: String,
    member: InstanceId,
    args: Vec<LuaValue>,
}

impl Collections {
    pub(crate) fn listens(&self, instance: InstanceId, event: &str) -> bool {
        self.states.values().any(|state| {
            state
                .callbacks
                .keys()
                .any(|key| key.strip_prefix("On") == Some(event))
                && state.members.contains(&instance)
        })
    }

    fn queue(&mut self, key: &str, member: InstanceId, args: &[LuaValue]) -> bool {
        let mut listening: Vec<u64> = (self.states.iter())
            .filter(|(_, s)| s.callbacks.contains_key(key) && s.members.contains(&member))
            .map(|(&id, _)| id)
            .collect();
        listening.sort_unstable();
        let queued = !listening.is_empty();
        self.changes
            .extend(listening.into_iter().map(|collection| MemberChange {
                collection,
                callback: key.to_owned(),
                member,
                args: args.to_vec(),
            }));
        queued
    }
}

#[derive(Debug)]
pub(crate) struct CollectionState {
    query_text: String,
    query: Query,
    root: Option<InstanceId>,
    enabled: bool,
    destroyed: bool,
    root_destroyed: bool,
    members: Vec<InstanceId>,
    selector_members: Vec<FxHashSet<InstanceId>>,
    stale: FxHashSet<InstanceId>,
    blocked: FxHashSet<InstanceId>,
    visible: Vec<InstanceId>,
    announced: FxHashSet<InstanceId>,
    callbacks: FxHashMap<String, Function>,
}

impl CollectionState {
    fn start(&mut self) {
        let left: Vec<InstanceId> = (self.visible.iter().copied())
            .filter(|m| !self.members.contains(m))
            .collect();
        self.visible.clone_from(&self.members);
        self.visible.extend(left);
    }

    fn stop(&mut self) {
        self.enabled = false;
        self.members.clear();
        self.stale.clear();
        self.blocked.clear();
        for set in &mut self.selector_members {
            set.clear();
        }
    }

    fn counted(&self) -> Vec<InstanceId> {
        let members: FxHashSet<InstanceId> = self.members.iter().copied().collect();
        (self.visible.iter().copied())
            .filter(|m| members.contains(m))
            .collect()
    }

    fn finished(&self) -> bool {
        self.destroyed || self.root.is_none()
    }

    fn removals(&self, left: Vec<InstanceId>) -> Vec<(Function, InstanceId)> {
        let Some(callback) = self.callbacks.get("OnRemoved") else {
            return Vec::new();
        };
        let silent = !self.callbacks.contains_key("OnAdded");
        left.into_iter()
            .filter(|member| silent || self.announced.contains(member))
            .map(|member| (callback.clone(), member))
            .collect()
    }

    fn unsettled(&self) -> bool {
        self.visible != self.members
    }

    fn order_visible(&mut self) {
        let visible: FxHashSet<InstanceId> = self.visible.drain(..).collect();
        let members = self.members.iter().copied();
        self.visible.extend(members.filter(|m| visible.contains(m)));
    }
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
    lua.set_named_registry_value("rook.collection.methods", methods)?;
    let settle = lua.create_function(|lua, ()| settle(lua).map_err(script_err))?;
    lua.set_named_registry_value("rook.collection.settle", settle)
}

impl UserData for LCollection {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "CollectionHandle");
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

/// Re-evaluate the matches of every live collection against the DataModel.
/// Runs after mutations and before reads. No callback runs here: what
/// changed is announced when the collections settle.
pub(crate) fn reconcile(lua: &Lua) -> ApiResult<()> {
    for id in collection_ids(lua) {
        let live = with_world(lua, |w| {
            let state = w.collections.states.get_mut(&id)?;
            let root = state.root?;
            if w.dom.is_destroyed(root) {
                state.stop();
                state.visible.clear();
                state.announced.clear();
                state.root = None;
                state.root_destroyed = true;
                return None;
            }
            state.enabled.then(|| (root, state.query.clone()))
        });
        if let Some((root, query)) = live {
            reconcile_matches(lua, id, root, &query);
        }
    }
    let unsettled = with_world(lua, |w| {
        w.collections
            .states
            .values()
            .any(|state| state.unsettled() || (state.root_destroyed && !state.destroyed))
    });
    if unsettled {
        schedule_settle(lua)?;
    }
    Ok(())
}

fn reconcile_matches(lua: &Lua, id: u64, root: InstanceId, query: &Query) {
    let descendants: FxHashMap<InstanceId, usize> = with_world(lua, |w| w.dom.descendants(root))
        .into_iter()
        .enumerate()
        .map(|(place, id)| (id, place))
        .collect();
    let matched = query.matching_descendants(lua, root);
    let matched_set: FxHashSet<InstanceId> = matched.iter().copied().collect();
    let selector_members = selector_matches(lua, query, root);
    with_world(lua, |w| {
        let Some(state) = w.collections.states.get_mut(&id) else {
            return;
        };
        state.selector_members = selector_members;
        state.stale.retain(|m| descendants.contains_key(m));
        state.blocked.retain(|m| descendants.contains_key(m));
        let stale = &state.stale;
        state
            .members
            .retain(|m| matched_set.contains(m) || stale.contains(m));
        let current: FxHashSet<InstanceId> = state.members.iter().copied().collect();
        for member in matched {
            if !current.contains(&member) && !state.blocked.contains(&member) {
                state.members.push(member);
                state.stale.remove(&member);
            }
        }
        state.members.sort_by_key(|m| descendants.get(m).copied());
    });
}

fn selector_matches(lua: &Lua, query: &Query, root: InstanceId) -> Vec<FxHashSet<InstanceId>> {
    query
        .selectors
        .iter()
        .map(|selector| {
            Query {
                selectors: vec![selector.clone()],
            }
            .matching_descendants(lua, root)
            .into_iter()
            .collect()
        })
        .collect()
}

fn schedule_settle(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |w| {
        std::mem::replace(&mut w.collections.settling, true)
    }) {
        return Ok(());
    }
    let func: Function = lua
        .named_registry_value("rook.collection.settle")
        .map_err(ScriptError::from)?;
    with_world(lua, |w| {
        w.scheduler.defer(Job::Call {
            func,
            args: Vec::new(),
            legacy_since: None,
        });
    });
    Ok(())
}

fn settle(lua: &Lua) -> ApiResult<()> {
    let changes = with_world(lua, |w| {
        for state in w.collections.states.values_mut() {
            if state.root_destroyed {
                state.destroyed = true;
                state.callbacks.clear();
            }
        }
        w.collections.settling = false;
        std::mem::take(&mut w.collections.changes)
    });
    for id in collection_ids(lua) {
        settle_members(lua, id)?;
    }
    for change in changes {
        let callback = with_world(lua, |w| {
            let state = w.collections.states.get(&change.collection)?;
            let member =
                state.visible.contains(&change.member) && state.members.contains(&change.member);
            member
                .then(|| state.callbacks.get(&change.callback).cloned())
                .flatten()
        });
        if let Some(callback) = callback {
            fire_callback(lua, callback, change.member, &change.args)?;
        }
    }
    Ok(())
}

fn settle_members(lua: &Lua, id: u64) -> ApiResult<()> {
    let (removals, waiting, entering) = with_world(lua, |w| {
        let Some(state) = w.collections.states.get_mut(&id) else {
            return Default::default();
        };
        let members: FxHashSet<InstanceId> = state.members.iter().copied().collect();
        let (visible, left): (Vec<_>, Vec<_>) = std::mem::take(&mut state.visible)
            .into_iter()
            .partition(|m| members.contains(m));
        state.visible = visible;
        let removals = state.removals(left);
        state.announced.retain(|m| members.contains(m));
        let waiting: Vec<InstanceId> = state
            .visible
            .iter()
            .copied()
            .filter(|m| !state.announced.contains(m))
            .collect();
        let visible: FxHashSet<InstanceId> = state.visible.iter().copied().collect();
        let entering: Vec<InstanceId> = state
            .members
            .iter()
            .copied()
            .filter(|m| !visible.contains(m))
            .collect();
        (removals, waiting, entering)
    });
    for (callback, member) in removals {
        fire_callback(lua, callback, member, &[])?;
    }
    for member in waiting.into_iter().chain(entering) {
        let callback = with_world(lua, |w| {
            let state = w.collections.states.get_mut(&id)?;
            if !state.members.contains(&member) {
                return None;
            }
            if !state.visible.contains(&member) {
                state.visible.push(member);
            }
            if !state.announced.insert(member) {
                return None;
            }
            state.callbacks.get("OnAdded").cloned()
        });
        if let Some(callback) = callback {
            fire_callback(lua, callback, member, &[])?;
        }
    }
    with_world(lua, |w| {
        if let Some(state) = w.collections.states.get_mut(&id) {
            state.order_visible();
            if state.finished() {
                state.callbacks.clear();
            }
        }
    });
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
    let query = parse_query(&query_text)?;
    let root = match a.opt_instance(1)? {
        Some(root) => root,
        None => mutate(lua, |w| w.dom.get_service("Workspace"))?,
    };
    let selector_count = query.selectors.len();
    let id = with_world(lua, |w| {
        let (members, selector_members, stale, blocked) = w
            .collections
            .states
            .iter()
            .filter(|(_, s)| s.enabled && s.root == Some(root) && s.query_text == query_text)
            .min_by_key(|(id, _)| **id)
            .map(|(_, s)| {
                (
                    s.members.clone(),
                    s.selector_members.clone(),
                    s.stale.clone(),
                    s.blocked.clone(),
                )
            })
            .unwrap_or_else(|| {
                (
                    Vec::new(),
                    vec![FxHashSet::default(); selector_count],
                    FxHashSet::default(),
                    FxHashSet::default(),
                )
            });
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
                root_destroyed: false,
                members,
                selector_members,
                stale,
                blocked,
                visible: Vec::new(),
                announced: FxHashSet::default(),
                callbacks: FxHashMap::default(),
            },
        );
        id
    });
    start(lua, id)?;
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
            .filter(|(_, s)| s.enabled && s.members.contains(&instance))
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

fn start(lua: &Lua, id: u64) -> ApiResult<()> {
    reconcile(lua)?;
    let unannounced = with_world(lua, |w| {
        w.collections.states.get_mut(&id).is_some_and(|state| {
            state.start();
            !state.visible.is_empty()
        })
    });
    if unannounced {
        schedule_settle(lua)?;
    }
    Ok(())
}

fn stop(lua: &Lua, id: u64) -> ApiResult<()> {
    let announce = with_world(lua, |w| {
        w.collections.states.get_mut(&id).is_some_and(|state| {
            state.stop();
            state.unsettled()
        })
    });
    if announce {
        schedule_settle(lua)?;
    }
    Ok(())
}

fn collection_destroy(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "Destroy")?;
    reconcile(lua)?;
    if with_world(lua, |w| {
        w.collections
            .states
            .get(&id)
            .is_some_and(|state| state.root_destroyed && state.destroyed)
    }) {
        return Err(ScriptError("Collection does not exist".into()));
    }
    stop(lua, id)?;
    with_world(lua, |w| {
        if let Some(state) = w.collections.states.get_mut(&id) {
            state.destroyed = true;
        }
    });
    Outcome::ret(lua, ())
}

fn settled_members(lua: &Lua, id: u64) -> ApiResult<Vec<InstanceId>> {
    reconcile(lua)?;
    with_world(lua, |w| {
        w.collections
            .states
            .get(&id)
            .filter(|state| !state.destroyed)
            .map(CollectionState::counted)
    })
    .ok_or_else(|| ScriptError("Collection does not exist".into()))
}

fn collection_get_count(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "GetCount")?;
    let count = settled_members(lua, id)?.len();
    Outcome::ret(lua, count as i64)
}

fn collection_for_each(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let mut v = args.into_vec();
    let id = self_id(&mut v, "ForEach")?;
    let rest = Args::new(MultiValue::from_vec(v), "ForEach");
    let callback = rest.function(0)?;
    let members = settled_members(lua, id)?;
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
        return stop(lua, id);
    }
    with_world(lua, |w| {
        if let Some(state) = w.collections.states.get_mut(&id) {
            state.enabled = !state.destroyed && state.root.is_some();
        }
    });
    start(lua, id)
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
    let announce = with_world(lua, |w| {
        let Some(state) = w.collections.states.get_mut(&id) else {
            return false;
        };
        state.callbacks.insert(key.to_owned(), func);
        if key == "OnAdded" {
            state.announced.clear();
        }
        key == "OnAdded" && !state.visible.is_empty()
    });
    if announce {
        schedule_settle(lua)?;
    }
    Ok(())
}

fn note_reparent(
    lua: &Lua,
    old_parent: Option<InstanceId>,
    new_parent: Option<InstanceId>,
    old_ancestors: &[InstanceId],
    new_ancestors: &[InstanceId],
    subtree: &[InstanceId],
) {
    let active = with_world(lua, |w| {
        if w.collections.states.is_empty() {
            return Vec::new();
        }
        w.collections
            .states
            .iter()
            .filter(|(_, state)| state.enabled && state.root.is_some())
            .map(|(id, state)| {
                (
                    *id,
                    state.root.unwrap(),
                    state.query.clone(),
                    state.selector_members.clone(),
                )
            })
            .collect()
    });
    if active.is_empty() {
        return;
    }
    let subtree_set: FxHashSet<InstanceId> = subtree.iter().copied().collect();
    for (id, root, query, previous_selectors) in active {
        let was_inside = old_parent == Some(root) || old_ancestors.contains(&root);
        let now_inside = new_parent == Some(root) || new_ancestors.contains(&root);
        if was_inside && now_inside {
            let current_selectors = selector_matches(lua, &query, root);
            with_world(lua, |w| {
                let Some(state) = w.collections.states.get_mut(&id) else {
                    return;
                };
                for &instance in subtree {
                    let member = state.members.contains(&instance);
                    let stopped =
                        previous_selectors
                            .iter()
                            .zip(&current_selectors)
                            .any(|(before, after)| {
                                before.contains(&instance) && !after.contains(&instance)
                            });
                    let started =
                        previous_selectors
                            .iter()
                            .zip(&current_selectors)
                            .any(|(before, after)| {
                                !before.contains(&instance) && after.contains(&instance)
                            });
                    if member {
                        if stopped {
                            state.stale.insert(instance);
                        }
                        state.blocked.remove(&instance);
                    } else if started {
                        state.blocked.insert(instance);
                        state.stale.remove(&instance);
                    }
                }
            });
        } else if was_inside || now_inside {
            with_world(lua, |w| {
                let Some(state) = w.collections.states.get_mut(&id) else {
                    return;
                };
                state.stale.retain(|m| !subtree_set.contains(m));
                state.blocked.retain(|m| !subtree_set.contains(m));
            });
        }
    }
}

fn clear_blocked(lua: &Lua, instance: InstanceId) {
    with_world(lua, |w| {
        for state in w.collections.states.values_mut() {
            state.blocked.remove(&instance);
        }
    });
}

/// Note a property or attribute changed while an instance is a member,
/// called from the journal dispatcher for each change. The callback runs
/// when the collections settle, unless the instance stopped matching first.
pub(crate) fn on_change(lua: &Lua, change: &Change) {
    match change {
        Change::Reparented {
            old_parent,
            new_parent,
            old_ancestors,
            new_ancestors,
            subtree,
            ..
        } => {
            if !with_world(lua, |w| w.collections.states.is_empty()) {
                note_reparent(
                    lua,
                    *old_parent,
                    *new_parent,
                    old_ancestors,
                    new_ancestors,
                    subtree,
                );
            }
            return;
        }
        Change::TagAdded { id, .. }
        | Change::TagRemoved { id, .. }
        | Change::TagPresence { id, .. } => {
            clear_blocked(lua, *id);
            return;
        }
        _ => {}
    }
    let (key, instance) = match change {
        Change::Property { id, property } => {
            let (name, parent_property) = with_world(lua, |w| {
                let stored = w.dom.database().property(*property).name;
                let name = crate::api::properties::changed_name(w, *id, stored).to_owned();
                (name, stored == "Parent")
            });
            if !parent_property {
                clear_blocked(lua, *id);
            }
            (format!("OnPropertyChanged.{name}"), *id)
        }
        Change::Attribute { id, name } => {
            clear_blocked(lua, *id);
            (format!("OnAttributeChanged.{name}"), *id)
        }
        _ => return,
    };
    if with_world(lua, |w| w.collections.states.is_empty()) {
        return;
    }
    queue_change(lua, &key, instance, &[]);
}

fn queue_change(lua: &Lua, key: &str, member: InstanceId, args: &[LuaValue]) {
    let queued = with_world(lua, |w| w.collections.queue(key, member, args));
    if queued && let Err(e) = schedule_settle(lua) {
        with_world(lua, |w| w.push_log(MessageType::Error, e.0));
    }
}

pub(crate) fn note_event(lua: &Lua, instance: InstanceId, event: &str, args: &[LuaValue]) {
    if with_world(lua, |w| w.collections.states.is_empty()) {
        return;
    }
    let key = format!("On{event}");
    let run_event = with_world(lua, |w| {
        w.dom.is_a(instance, "RunService") && RUN_CALLBACKS.contains(&key.as_str())
    });
    if !run_event {
        queue_change(lua, &key, instance, args);
        return;
    }
    for id in collection_ids(lua) {
        let (func, members) = with_world(lua, |w| {
            (w.collections.states.get(&id))
                .and_then(|state| Some((state.callbacks.get(&key)?.clone(), state.counted())))
        })
        .unzip();
        let (Some(func), Some(members)) = (func, members) else {
            continue;
        };
        for member in members {
            if let Err(e) = fire_callback(lua, func.clone(), member, args) {
                with_world(lua, |w| w.push_log(MessageType::Error, e.0));
            }
        }
    }
}
