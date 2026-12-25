//! ContentProvider: `PreloadAsync` and `RequestQueueSize`.
//!
//! Scripts queue requests in the World ([`ContentRequests`]); the engine
//! resolves them off its thread and hands the results back at a fixed
//! point in the frame (`Runtime::deliver_content`), where callbacks run and
//! the waiting thread resumes. What Studio does is in
//! `docs/behavior/content/asset-fetching.md` (PreloadAsync).

use std::collections::BTreeMap;

use rustc_hash::{FxHashMap, FxHashSet};

use mlua::{Function, Lua, Thread, Value as LuaValue};
use rbx_types::VariantType;
use rook_content::{ContentRef, Want};
use rook_dom::InstanceId;
use rook_reflection::{PropertyType, database};

use super::RawMethod;
use crate::api::properties::content_view;
use crate::runtime::ctx::args::{Args, cast_name, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::{SignalKey, SignalKind};
use crate::runtime::threads::fire;
use crate::runtime::world::World;
use crate::types::enums::named_item;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FetchStatus {
    #[default]
    None,
    Loading,
    Success,
    Failure,
}

impl FetchStatus {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Loading => "Loading",
            Self::Success => "Success",
            Self::Failure => "Failure",
        }
    }
}

#[derive(Debug)]
struct Pending {
    preload: Option<u64>,
    text: String,
    load: Load,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Load {
    Checked,
    Sound,
    Unreported,
}

#[derive(Debug, Default)]
pub struct ContentRequests {
    pub(crate) fonts: FxHashMap<String, Vec<crate::api::methods::gui::text::Waiting>>,
    /// References to fetch, by request id, since the engine last took them.
    pub(crate) outbox: Vec<(u64, ContentRef, Want)>,
    /// Requests answered without fetching, delivered with the next results.
    pub(crate) answered: Vec<(u64, bool)>,
    /// Requests not delivered yet.
    pending: FxHashMap<u64, Pending>,
    preloads: FxHashMap<u64, Preload>,
    /// Each content string's fetch status, once it left `None`.
    statuses: FxHashMap<String, FetchStatus>,
    /// Requests for each content string that haven't been delivered yet.
    fetching: FxHashMap<String, usize>,
    failed: FxHashSet<String>,
    sounds: FxHashSet<String>,
    /// Encryption keys by asset id (`RegisterEncryptedAsset`).
    pub(crate) encrypted: BTreeMap<String, String>,
    /// The fallback key (`RegisterDefaultEncryptionKey`).
    pub(crate) default_key: Option<String>,
    meshes: FxHashMap<u64, String>,
    lost_meshes: FxHashSet<String>,
    mesh_waiting: Vec<(Thread, Vec<String>)>,
    next: u64,
}

#[derive(Debug)]
struct Preload {
    thread: Thread,
    callback: Option<Function>,
    remaining: usize,
}

impl ContentRequests {
    /// `ContentProvider.RequestQueueSize`: requests not finished yet
    /// (Approximation: Studio's count didn't track a single call's entries
    /// exactly).
    pub fn queue_size(&self) -> usize {
        self.pending.len()
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    pub(crate) fn lost_mesh(&self, uri: &str) -> bool {
        self.lost_meshes.contains(uri)
    }

    pub(crate) fn wait_for_meshes(&mut self, thread: Thread, missing: Vec<(String, ContentRef)>) {
        let mut uris = Vec::new();
        for (uri, r) in missing {
            if !self.meshes.values().any(|asked| *asked == uri) {
                let request = self.id();
                self.outbox.push((request, r, Want::Mesh));
                self.meshes.insert(request, uri.clone());
            }
            uris.push(uri);
        }
        self.mesh_waiting.push((thread, uris));
    }

    pub(crate) fn mesh_request(&self, request: u64) -> Option<&str> {
        self.meshes.get(&request).map(String::as_str)
    }

    pub(crate) fn mesh_arrived(&mut self, request: u64, kept: bool) -> Vec<Thread> {
        let Some(uri) = self.meshes.remove(&request) else {
            return Vec::new();
        };
        if !kept {
            self.lost_meshes.insert(uri);
        }
        let asked = &self.meshes;
        let (ready, waiting) = std::mem::take(&mut self.mesh_waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|(_, uris)| {
                !uris.iter().any(|uri| asked.values().any(|a| a == uri))
            });
        self.mesh_waiting = waiting;
        ready.into_iter().map(|(thread, _)| thread).collect()
    }

    pub(crate) fn status(&self, text: &str) -> FetchStatus {
        if text.is_empty() {
            return FetchStatus::Failure;
        }
        self.statuses.get(text).copied().unwrap_or_default()
    }

    fn started(&mut self, text: &str) -> Option<FetchStatus> {
        *self.fetching.entry(text.to_owned()).or_default() += 1;
        if self.statuses.contains_key(text) {
            return None;
        }
        self.statuses.insert(text.to_owned(), FetchStatus::Loading);
        Some(FetchStatus::Loading)
    }

    fn finished(&mut self, text: &str, ok: bool) -> Option<FetchStatus> {
        if let Some(count) = self.fetching.get_mut(text) {
            *count -= 1;
            if *count == 0 {
                self.fetching.remove(text);
            }
        }
        if self.fetching.contains_key(text) {
            return None;
        }
        let status = if ok {
            FetchStatus::Success
        } else {
            FetchStatus::Failure
        };
        (self.statuses.insert(text.to_owned(), status) != Some(status)).then_some(status)
    }

    fn outcome(&mut self, text: &str, load: Load, loaded: bool) -> bool {
        if load == Load::Sound {
            if self.sounds.insert(text.to_owned()) {
                self.failed.remove(text);
            }
            return !self.failed.contains(text);
        }
        if loaded {
            self.failed.remove(text);
        } else {
            self.failed.insert(text.to_owned());
        }
        loaded
    }

    pub(crate) fn preload(&mut self, text: String) -> Option<FetchStatus> {
        let mut change = self.started(&text);
        match ContentRef::parse(&text) {
            Some(r) => {
                let request = self.id();
                self.outbox.push((request, r, Want::Image));
                self.pending.insert(
                    request,
                    Pending {
                        preload: None,
                        text,
                        load: Load::Checked,
                    },
                );
            }
            None => {
                if let Some(status) = self.finished(&text, false) {
                    change = Some(status);
                }
            }
        }
        change
    }
}

pub(crate) fn status_changed(lua: &Lua, text: &str, status: FetchStatus) {
    let Some(provider) = with_world(lua, |w| w.dom.find_service("ContentProvider")) else {
        return;
    };
    let Ok(item) = named_item(lua, "AssetFetchStatus", status.name()) else {
        return;
    };
    let key = SignalKey {
        instance: provider,
        kind: SignalKind::ContentFetchStatus(text.to_owned()),
    };
    fire(lua, &key, &[item]);
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ContentProvider", "PreloadAsync") => preload_async,
        _ => return None,
    })
}

/// What a content property must load as (`Want::for_property`).
fn wants(w: &World, id: InstanceId, property: &str) -> Want {
    let mesh_owner = w.dom.is_a(id, "DataModelMesh")
        || w.dom.is_a(id, "MeshPart")
        || w.dom.is_a(id, "PartOperation");
    Want::for_property(property, mesh_owner)
}

fn instance_content(w: &World, root: InstanceId, out: &mut Vec<(String, Want)>) {
    let db = database();
    for id in std::iter::once(root).chain(w.dom.descendants(root)) {
        let Some(class) = w.dom.get(id).map(|i| i.class) else {
            continue;
        };
        if w.dom.is_a(id, "AudioPlayer") {
            continue;
        }
        for &pid in &db.class(class).all_properties {
            let p = db.property(pid);
            let is_content = matches!(
                p.ty,
                PropertyType::Value(VariantType::Content | VariantType::ContentId)
            );
            // A legacy view (`MeshId`) is read through its `Content` one.
            if !is_content || content_view(pid).is_some() {
                continue;
            }
            if let Some(url) = w
                .dom
                .property(id, pid)
                .and_then(|v| v.content_url().filter(|u| !u.is_empty()).map(str::to_owned))
            {
                out.push((url, wants(w, id, p.name)));
            }
        }
    }
}

fn preload_async(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(ScriptError(match a.get(0) {
            LuaValue::Nil => "Argument 1 missing or nil".into(),
            v => format!("Unable to cast {} to Array", cast_name(v)),
        }));
    };
    let callback = match a.get(1) {
        LuaValue::Nil => None,
        LuaValue::Function(f) => Some(f.clone()),
        v => {
            return Err(ScriptError(format!(
                "Unable to cast {} to Function",
                cast_name(v)
            )));
        }
    };
    // (content string, whether it came as a string, what it loads as).
    let mut entries: Vec<(String, bool, Want)> = Vec::new();
    for value in list.sequence_values::<LuaValue>() {
        match value? {
            LuaValue::String(s) => {
                let s = s.to_string_lossy();
                if !s.is_empty() {
                    entries.push((s, true, Want::Image));
                }
            }
            LuaValue::UserData(ud) => {
                let Some(id) = crate::api::instance::instance_id(&ud) else {
                    return Err(ScriptError(format!(
                        "Unable to cast {} to ContentId",
                        type_name(&LuaValue::UserData(ud))
                    )));
                };
                let mut urls = Vec::new();
                with_world(lua, |w| instance_content(w, id, &mut urls));
                entries.extend(urls.into_iter().map(|(u, want)| (u, false, want)));
            }
            v => {
                return Err(ScriptError(format!(
                    "Unable to cast {} to ContentId",
                    cast_name(&v)
                )));
            }
        }
    }
    if entries.is_empty() {
        return Outcome::ret(lua, ());
    }
    let thread = lua.current_thread();
    let mut changes: Vec<(String, FetchStatus)> = Vec::new();
    with_world(lua, |w| {
        let is_client = w.is_client;
        let answers = |want: Want| is_client || matches!(want, Want::Audio | Want::Mesh);
        let c = &mut w.content;
        let preload = entries.iter().any(|&(_, _, want)| answers(want)).then(|| {
            let preload = c.id();
            c.preloads.insert(
                preload,
                Preload {
                    thread,
                    callback,
                    remaining: entries.len(),
                },
            );
            preload
        });
        for (text, as_string, want) in entries {
            let answers = answers(want);
            if !answers && !as_string {
                continue;
            }
            if answers && let Some(status) = c.started(&text) {
                changes.push((text.clone(), status));
            }
            let request = c.id();
            // Strings load only `rbxasset://` files (as images).
            let target =
                ContentRef::parse(&text).filter(|r| !as_string || matches!(r, ContentRef::File(_)));
            let load = match (&target, want) {
                _ if !answers => Load::Unreported,
                (Some(_), Want::Audio) => Load::Sound,
                _ => Load::Checked,
            };
            match target {
                Some(r) => c.outbox.push((request, r, want)),
                None => c.answered.push((request, false)),
            }
            c.pending.insert(
                request,
                Pending {
                    preload,
                    text,
                    load,
                },
            );
        }
    });
    for (text, status) in changes {
        status_changed(lua, &text, status);
    }
    Ok(Outcome::Yield)
}

/// Deliver finished requests: run each one's callback, and resume a
/// PreloadAsync when its last entry is done.
pub(crate) fn deliver(lua: &Lua, results: &[(u64, bool)]) {
    let status = |ok: bool| {
        let name = if ok { "Success" } else { "Failure" };
        crate::types::enums::named_item(lua, "AssetFetchStatus", name).unwrap_or(LuaValue::Nil)
    };
    for &(request, ok) in results {
        let found = with_world(lua, |w| {
            let c = &mut w.content;
            let Pending {
                preload,
                text,
                load,
            } = c.pending.remove(&request)?;
            let ok = c.outcome(&text, load, ok);
            if load == Load::Unreported {
                return None;
            }
            let changed = c.finished(&text, ok);
            let (callback, done) = match preload {
                Some(preload) => {
                    let p = c.preloads.get_mut(&preload)?;
                    p.remaining -= 1;
                    let callback = p.callback.clone();
                    let done = (p.remaining == 0)
                        .then(|| c.preloads.remove(&preload))
                        .flatten()
                        .map(|p| p.thread);
                    (callback, done)
                }
                None => (None, None),
            };
            Some((callback, text, done, changed, ok))
        });
        let Some((callback, text, done, changed, ok)) = found else {
            continue;
        };
        if let Some(status) = changed {
            status_changed(lua, &text, status);
        }
        if let Some(f) = callback {
            // The callback's thread reports its own errors.
            let _ = crate::runtime::threads::spawn(lua, f, (text, status(ok)));
        }
        if let Some(thread) = done {
            crate::runtime::threads::resume(lua, &thread, ());
        }
    }
}
