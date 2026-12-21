//! Published models: `require(assetId)` and `InsertService:LoadAsset`.
//!
//! Scripts queue asset ids in the World ([`AssetRequests`]); the engine
//! fetches each through its content loader, reads the file, puts its
//! instances in a Model and hands that back (`Runtime::deliver_asset`), so
//! this crate needs no network or file formats of its own. The calling thread waits meanwhile. What Studio does
//! is in `docs/behavior/content/asset-fetching.md` (Published models).

use rustc_hash::FxHashMap;

use mlua::{Function, Lua, MultiValue, Thread, Value as LuaValue};
use rook_content::FailureKind;
use rook_dom::InstanceId;

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::runtime::ctx::args::{Args, number_of, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, with_world};

/// A Model holding the asset's instances, with no parent and nothing
/// holding it yet, or why the asset didn't load.
pub type AssetModel = Result<InstanceId, FailureKind>;

#[derive(Debug, Default)]
pub struct AssetRequests {
    /// Asset ids to fetch, by request id, since the engine last took them.
    pub(crate) outbox: Vec<(u64, i64)>,
    pub(crate) version_outbox: Vec<(u64, i64)>,
    waiting: FxHashMap<u64, Waiter>,
    /// What `require` found for each asset id: its MainModule, or the
    /// error every later `require` of it raises.
    required: FxHashMap<i64, Result<InstanceId, String>>,
    /// Threads waiting to require each asset id still downloading (one
    /// download serves them all).
    requiring: FxHashMap<i64, Vec<Thread>>,
    next: u64,
}

#[derive(Debug)]
enum Waiter {
    LoadAsset(Thread),
    Require(i64),
    /// An Animator's clip (`crate::animation`): no thread waits.
    Animation(i64),
    /// An asset a character's look wears (`characters::dressing`).
    Look {
        dressing: u64,
        slot: crate::api::methods::characters::Slot,
        asset: i64,
    },
    /// An animation asset `KeyframeSequenceProvider:GetKeyframeSequenceAsync`
    /// waits for.
    KeyframeSequence {
        thread: Thread,
        asset: i64,
    },
    /// An animation asset `AnimationClipProvider:GetAnimationClipAsync`
    /// waits for.
    AnimationClip {
        thread: Thread,
        asset: i64,
    },
}

impl AssetRequests {
    fn queue(&mut self, asset: i64, waiter: Waiter) {
        self.next += 1;
        self.outbox.push((self.next, asset));
        self.waiting.insert(self.next, waiter);
    }

    pub(crate) fn queue_version(&mut self, version: i64, thread: Thread) {
        self.next += 1;
        self.version_outbox.push((self.next, version));
        self.waiting.insert(self.next, Waiter::LoadAsset(thread));
    }

    /// Fetch an animation's asset for `crate::animation::loaded`.
    pub(crate) fn queue_animation(&mut self, asset: i64) {
        self.queue(asset, Waiter::Animation(asset));
    }

    /// Fetch an animation asset `KeyframeSequenceProvider:GetKeyframeSequenceAsync`
    /// waits for.
    pub(crate) fn queue_keyframe_sequence(&mut self, asset: i64, thread: Thread) {
        self.queue(asset, Waiter::KeyframeSequence { thread, asset });
    }

    /// Fetch an animation asset `AnimationClipProvider:GetAnimationClipAsync`
    /// waits for.
    pub(crate) fn queue_animation_clip(&mut self, asset: i64, thread: Thread) {
        self.queue(asset, Waiter::AnimationClip { thread, asset });
    }

    /// Fetch an asset a look wears, for `characters::dressing`.
    pub(crate) fn queue_look(
        &mut self,
        asset: i64,
        dressing: u64,
        slot: crate::api::methods::characters::Slot,
    ) {
        self.queue(
            asset,
            Waiter::Look {
                dressing,
                slot,
                asset,
            },
        );
    }
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("InsertService", "LoadAsset" | "loadAsset") => load_asset,
        _ => return None,
    })
}

/// An asset id from a number, rounded to the nearest as Studio does.
fn asset_id(n: f64) -> i64 {
    n.round() as i64
}

fn load_asset(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = match a.get(0) {
        LuaValue::Nil => return Err(ScriptError("Argument 1 missing or nil".into())),
        v => number_of(v)
            .map(asset_id)
            .ok_or_else(|| ScriptError(format!("Unable to cast {} to int64", type_name(v))))?,
    };
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "InsertService cannot be used to load assets from the client".into(),
        ));
    }
    let helper: Function = lua.named_registry_value("rook.load_asset")?;
    Ok(Outcome::Call(
        helper,
        MultiValue::from_vec(vec![LuaValue::Number(id as f64)]),
    ))
}

/// `require` with a number: the asset's MainModule, loaded once per id.
pub(crate) fn require_asset(lua: &Lua, n: f64) -> ApiResult<Outcome> {
    let id = asset_id(n);
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(format!(
            "require(assetId) cannot be called from a client.  assetId = {id}"
        )));
    }
    let helper: Function = lua.named_registry_value("rook.require_asset")?;
    Ok(Outcome::Call(
        helper,
        MultiValue::from_vec(vec![LuaValue::Number(id as f64)]),
    ))
}

/// Wait for an asset: `(id, true)` for require's MainModule (answered at
/// once if the id loaded before), `(id, false)` for a LoadAsset Model.
/// Resumes with the instance, or nil and the error.
fn wait_asset(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "require");
    let id = asset_id(a.number(0)?);
    let for_require = a.truthy(1);
    let thread = lua.current_thread();
    let known = with_world(lua, |w| {
        let r = &mut w.assets;
        if !for_require {
            r.queue(id, Waiter::LoadAsset(thread));
            return None;
        }
        if let Some(found) = r.required.get(&id) {
            return Some(found.clone());
        }
        let first = !r.requiring.contains_key(&id);
        r.requiring.entry(id).or_default().push(thread);
        if first {
            r.queue(id, Waiter::Require(id));
        }
        None
    });
    match known {
        Some(Ok(module)) => Outcome::ret(lua, push_instance(lua, module)?),
        Some(Err(msg)) => Outcome::ret(lua, (LuaValue::Nil, msg)),
        None => Ok(Outcome::Yield),
    }
}

/// Wait for an animation asset: the KeyframeSequence it holds, or nil and
/// the error.
fn wait_keyframe_sequence(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "GetKeyframeSequenceAsync");
    let id = asset_id(a.number(0)?);
    let thread = lua.current_thread();
    with_world(lua, |w| w.assets.queue_keyframe_sequence(id, thread));
    Ok(Outcome::Yield)
}

/// Wait for an animation asset: the AnimationClip it holds, or nil and
/// the error.
fn wait_animation_clip(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "GetAnimationClipAsync");
    let id = asset_id(a.number(0)?);
    let thread = lua.current_thread();
    with_world(lua, |w| w.assets.queue_animation_clip(id, thread));
    Ok(Outcome::Yield)
}

fn download_failed(id: i64) -> String {
    format!(
        "Downloading asset failed for asset id {id}.  Is the asset id correct and is the asset type \"Model\"?"
    )
}

/// A Model with no parent holding the asset's instances.
fn name_model(lua: &Lua, model: InstanceId, name: String) {
    // It has no parent, so renaming it can't fail.
    with_world(lua, |w| _ = w.dom.set_name(model, name));
}

/// Deliver a finished asset: resume the LoadAsset or the requires waiting
/// for it.
pub(crate) fn deliver(lua: &Lua, request: u64, result: AssetModel) {
    let Some(waiter) = with_world(lua, |w| w.assets.waiting.remove(&request)) else {
        if let Ok(model) = result {
            with_world(lua, |w| _ = w.dom.destroy(model));
        }
        return;
    };
    match waiter {
        Waiter::Animation(id) => with_world(lua, |w| {
            crate::animation::loaded(&mut w.dom, &mut w.animation, id, result.ok())
        }),
        Waiter::KeyframeSequence { thread, asset } => match result {
            Ok(model) => {
                let found = with_world(lua, |w| {
                    let sequence = (w.dom.descendants(model).into_iter())
                        .find(|&d| w.dom.is_a(d, "KeyframeSequence"))
                        .map(|s| w.dom.copy_instance(s));
                    _ = w.dom.destroy(model);
                    sequence
                });
                match found.and_then(|s| push_instance(lua, s).ok()) {
                    Some(sequence) => crate::runtime::threads::resume(lua, &thread, sequence),
                    None => crate::runtime::threads::resume(
                        lua,
                        &thread,
                        (
                            LuaValue::Nil,
                            format!("Asset {asset} held no KeyframeSequence"),
                        ),
                    ),
                }
            }
            Err(kind) => {
                let msg = match kind {
                    FailureKind::Forbidden => "User is not authorized to access Asset.",
                    _ => "Request asset was not found",
                };
                crate::runtime::threads::resume(lua, &thread, (LuaValue::Nil, msg));
            }
        },
        Waiter::AnimationClip { thread, asset } => match result {
            Ok(model) => {
                let found = with_world(lua, |w| {
                    let clip = (w.dom.descendants(model).into_iter())
                        .find(|&d| w.dom.is_a(d, "AnimationClip"))
                        .map(|c| w.dom.copy_instance(c));
                    _ = w.dom.destroy(model);
                    clip
                });
                match found.and_then(|c| push_instance(lua, c).ok()) {
                    Some(clip) => crate::runtime::threads::resume(lua, &thread, clip),
                    None => crate::runtime::threads::resume(
                        lua,
                        &thread,
                        (
                            LuaValue::Nil,
                            format!("Asset {asset} held no AnimationClip"),
                        ),
                    ),
                }
            }
            Err(kind) => {
                let msg = match kind {
                    FailureKind::Forbidden => "User is not authorized to access Asset.",
                    _ => "Request asset was not found",
                };
                crate::runtime::threads::resume(lua, &thread, (LuaValue::Nil, msg));
            }
        },
        Waiter::Look {
            dressing,
            slot,
            asset,
        } => crate::api::methods::characters::look_arrived(lua, dressing, slot, asset, result),
        Waiter::LoadAsset(thread) => match result {
            Ok(model) => {
                name_model(lua, model, "Model".into());
                if let Ok(m) = push_instance(lua, model) {
                    crate::runtime::threads::resume(lua, &thread, m);
                }
            }
            Err(kind) => {
                let msg = match kind {
                    FailureKind::Forbidden => "User is not authorized to access Asset.",
                    _ => "Request asset was not found",
                };
                crate::runtime::threads::resume(lua, &thread, (LuaValue::Nil, msg));
            }
        },
        Waiter::Require(id) => {
            let found = match result {
                Ok(model) => {
                    name_model(lua, model, format!("required_asset_{id}"));
                    with_world(lua, |w| {
                        w.dom
                            .children(model)
                            .iter()
                            .copied()
                            .find(|&c| {
                                w.dom.name(c) == "MainModule"
                                    && w.dom.is_a(c, "ModuleScript")
                            })
                    })
                    .ok_or_else(|| {
                        format!(
                            "Unable to find module for asset id {id}.  Does the asset have a ModuleScript named \"MainModule\"?"
                        )
                    })
                }
                Err(_) => Err(download_failed(id)),
            };
            let threads = with_world(lua, |w| {
                w.assets.required.insert(id, found.clone());
                w.assets.requiring.remove(&id).unwrap_or_default()
            });
            for thread in threads {
                match &found {
                    Ok(module) => {
                        if let Ok(m) = push_instance(lua, *module) {
                            crate::runtime::threads::resume(lua, &thread, m);
                        }
                    }
                    Err(msg) => {
                        crate::runtime::threads::resume(lua, &thread, (LuaValue::Nil, msg.clone()))
                    }
                }
            }
        }
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let wait = api_fn(lua, wait_asset)?;
    let wait_sequence = api_fn(lua, wait_keyframe_sequence)?;
    let wait_clip = api_fn(lua, wait_animation_clip)?;
    let helpers: (Function, Function, Function, Function) = lua
        .load(
            r##"
            local wait, wait_sequence, wait_clip, require, error = ...
            local function load_asset(id)
                local model, err = wait(id, false)
                if not model then
                    error(err, 0)
                end
                return model
            end
            local function require_asset(id)
                local module, err = wait(id, true)
                if not module then
                    error(err, 0)
                end
                return require(module)
            end
            local function get_keyframe_sequence(id)
                local sequence, err = wait_sequence(id)
                if not sequence then
                    error(err, 0)
                end
                return sequence
            end
            local function get_animation_clip(id)
                local clip, err = wait_clip(id)
                if not clip then
                    error(err, 0)
                end
                return clip
            end
            return load_asset, require_asset, get_keyframe_sequence, get_animation_clip
            "##,
        )
        .set_name("=[rook] assets")
        .call((
            wait,
            wait_sequence,
            wait_clip,
            lua.globals().get::<Function>("require")?,
            lua.globals().get::<Function>("error")?,
        ))?;
    lua.set_named_registry_value("rook.load_asset", helpers.0)?;
    lua.set_named_registry_value("rook.require_asset", helpers.1)?;
    lua.set_named_registry_value("rook.get_keyframe_sequence", helpers.2)?;
    lua.set_named_registry_value("rook.get_animation_clip", helpers.3)?;
    Ok(())
}
