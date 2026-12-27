//! ProceduralModel generation and GeneratedFolder:SetPrimaryPart
//! (creator-docs snapshot 2026-12-18).
//!
//! Generation runs a ModuleScript's `OnGenerate(parameters, targetContainer)`
//! into a detached GeneratedFolder, then migrates the children into the
//! model's own GeneratedFolder and reports errors through `GenerationError`.
//! Parameter changes mark a model dirty; normal generation happens once per
//! frame in `step`.

use glam::{Mat3, Vec3};
use mlua::prelude::LuaThreadStatus as ThreadStatus;
use mlua::{Function, Lua, MultiValue, Thread, Value as LuaValue};
use rook_dom::{Change, Dom, DomError, InstanceId};
use rook_types::{CFrame, Color3, Material, Value, Vector3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{RawMethod, mutate};
use crate::api::instance::push_instance;
use crate::api::methods::instances::attributes::attribute_value;
use crate::api::model_bounds::pivot_of;
use crate::api::scripts::abandon_load;
use crate::runtime::ctx::args::{Args, display_value};
use crate::runtime::ctx::convert::to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, api_ret, with_world};
use crate::runtime::removal;
use crate::runtime::threads::{cancel, next_epoch, resume};
use crate::runtime::world::{Job, WaitKind, World};
use crate::space_area::SPACE;

const MAX_STEP_ROUNDS: usize = 64;

#[derive(Debug)]
struct Run {
    token: u64,
    thread: Thread,
    generator: InstanceId,
    target: Option<InstanceId>,
    yielded: bool,
}

#[derive(Debug)]
struct Waiter {
    thread: Thread,
    epoch: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Started {
    Done(bool),
    Yielded,
    Abandoned,
}

#[derive(Debug, Default)]
pub(crate) struct ProceduralModels {
    dirty: FxHashSet<InstanceId>,
    order: Vec<InstanceId>,
    /// How many generator callbacks are on the stack; ForceGeneration is
    /// refused while non-zero.
    generating: usize,
    next_token: u64,
    settled: Option<(u64, bool)>,
    running: FxHashMap<InstanceId, Run>,
    waiting: FxHashMap<InstanceId, Vec<Waiter>>,
    abandoned_runs: Vec<Run>,
    abandoned_waiters: Vec<Waiter>,
    /// A GeneratedFolder's chosen PrimaryPart while it is a generation
    /// target.
    stale: FxHashSet<InstanceId>,
    primary: FxHashMap<InstanceId, InstanceId>,
}

impl ProceduralModels {
    pub(crate) fn mark_dirty(&mut self, id: InstanceId) {
        if self.dirty.insert(id) {
            self.order.push(id);
        }
    }

    pub(crate) fn clear_dirty(&mut self, id: InstanceId) {
        self.dirty.remove(&id);
    }

    pub(crate) fn is_dirty(&self, id: InstanceId) -> bool {
        self.dirty.contains(&id)
    }

    fn abandon(&mut self, id: InstanceId) {
        self.clear_dirty(id);
        self.abandoned_runs.extend(self.running.remove(&id));
        self.abandoned_waiters
            .extend(self.waiting.remove(&id).into_iter().flatten());
    }

    fn run_of(&self, token: u64) -> Option<InstanceId> {
        self.running
            .iter()
            .find_map(|(&model, run)| (run.token == token).then_some(model))
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.abandon(id);
        self.order.retain(|&x| x != id);
        self.primary.remove(&id);
        self.primary.retain(|_, &mut part| part != id);
    }

    pub(crate) fn note_change(&mut self, dom: &Dom, change: &Change) {
        if let Change::Property { id, property } = change
            && matches!(
                dom.database().property(*property).name,
                "Source" | "Sandboxed" | "Capabilities"
            )
            && dom.is_a(*id, "ModuleScript")
        {
            self.stale.insert(*id);
        }
        match change {
            Change::Property { id, property }
                if dom.database().property(*property).name == "Generator"
                    && dom.is_a(*id, "ProceduralModel")
                    && dom.ref_property(*id, "Generator").is_none() =>
            {
                self.abandon(*id);
                if in_data_model(dom, *id) {
                    self.mark_dirty(*id);
                }
            }
            Change::Reparented { subtree, .. } => {
                for &id in subtree {
                    if dom.is_a(id, "ProceduralModel") && !in_data_model(dom, id) {
                        self.abandon(id);
                    }
                }
            }
            Change::Destroyed(id) | Change::Collected(id) => self.forget(*id),
            _ => {}
        }
        for model in regenerated_by(dom, change) {
            self.mark_dirty(model);
        }
    }

    pub(crate) fn pending(&self) -> FxHashSet<InstanceId> {
        self.dirty.clone()
    }

    pub(crate) fn settle_replicated(
        &mut self,
        dom: &Dom,
        entries: std::ops::Range<u64>,
        pending: &FxHashSet<InstanceId>,
    ) {
        if self.dirty.is_subset(pending) {
            return;
        }
        for change in entries.filter_map(|at| dom.journal().get(at)) {
            for model in regenerated_by(dom, change) {
                if !pending.contains(&model) {
                    self.clear_dirty(model);
                }
            }
        }
    }
}

fn regenerated_by(dom: &Dom, change: &Change) -> Vec<InstanceId> {
    let generates = |id: InstanceId| {
        dom.is_a(id, "ProceduralModel")
            && in_data_model(dom, id)
            && dom.ref_property(id, "Generator").is_some()
    };
    match change {
        Change::Property { id, property } => match dom.database().property(*property).name {
            "Generator" | "Size" if generates(*id) => vec![*id],
            "Source" | "Sandboxed" | "Capabilities" if dom.is_a(*id, "ModuleScript") => {
                let mut models = models_with_generator(dom, *id);
                models.retain(|&model| generates(model));
                models
            }
            _ => Vec::new(),
        },
        Change::Attribute { id, .. } if generates(*id) => vec![*id],
        Change::Reparented { subtree, .. } => subtree
            .iter()
            .copied()
            .filter(|&id| generates(id))
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn tracked(dom: &mut Dom) -> ProceduralModels {
    let mut state = ProceduralModels::default();
    let Some(class) = rook_reflection::database().class_by_name("ProceduralModel") else {
        return state;
    };
    dom.track_class(class.id);
    if let Some(ids) = dom.instances_of(class.id) {
        for id in ids {
            if in_data_model(dom, id) && dom.ref_property(id, "Generator").is_some() {
                state.mark_dirty(id);
            }
        }
    }
    state
}

fn in_data_model(dom: &Dom, id: InstanceId) -> bool {
    id != dom.root() && dom.is_ancestor_of(dom.root(), id)
}

fn models_with_generator(dom: &Dom, generator: InstanceId) -> Vec<InstanceId> {
    let Some(class) = rook_reflection::database().class_by_name("ProceduralModel") else {
        return Vec::new();
    };
    let Some(ids) = dom.instances_of(class.id) else {
        return Vec::new();
    };
    ids.into_iter()
        .filter(|&id| {
            dom.get(id).is_some()
                && !dom.is_destroyed(id)
                && dom.ref_property(id, "Generator") == Some(generator)
        })
        .collect()
}

fn is_live(w: &World, id: InstanceId) -> bool {
    w.dom.get(id).is_some() && !w.dom.is_destroyed(id)
}

fn set_ref(lua: &Lua, model: InstanceId, part: Option<InstanceId>) -> ApiResult<()> {
    mutate(lua, |w| {
        w.dom.set_property_by_name(
            model,
            "PrimaryPart",
            Value::Ref(part.map(InstanceId::to_ref)),
        )
    })?;
    Ok(())
}

fn set_generation_error(lua: &Lua, model: InstanceId, message: String) -> ApiResult<()> {
    mutate(lua, |w| {
        if is_live(w, model) {
            w.dom
                .set_property_by_name(model, "GenerationError", Value::String(message))?;
        }
        Ok(())
    })
}

fn emptied_folder(lua: &Lua, model: InstanceId) -> ApiResult<InstanceId> {
    let existing = with_world(lua, |w| {
        let children = w.dom.children(model);
        children
            .iter()
            .copied()
            .find(|&child| w.dom.is_a(child, "GeneratedFolder"))
    });
    let Some(folder) = existing else {
        let folder = with_world(lua, |w| {
            let folder = w.dom.create_by_name("GeneratedFolder")?;
            w.dom.set_name(folder, "Generated".into())?;
            Ok::<_, DomError>(folder)
        })?;
        removal::set_parent(lua, folder, Some(model))?;
        return Ok(folder);
    };
    let holds_primary = with_world(lua, |w| {
        w.dom
            .ref_property(model, "PrimaryPart")
            .is_some_and(|part| w.dom.is_ancestor_of(folder, part))
    });
    if holds_primary {
        set_ref(lua, model, None)?;
    }
    for child in with_world(lua, |w| w.dom.children(folder).to_vec()) {
        if with_world(lua, |w| is_live(w, child)) {
            removal::destroy(lua, child)?;
        }
    }
    Ok(folder)
}

const LETTER_WIDTH: f32 = 0.951_849_8;
const LETTER_DEPTH: f32 = 0.063_668_884;
const LETTER_HEIGHT: f32 = 0.299_880_42;
const LETTER_MESH: Vec3 = Vec3::new(1.495, 0.1, 0.471);

struct StandIn {
    class: &'static str,
    size: Vec3,
    offset: CFrame,
    transparency: f32,
}

fn letter_rotation() -> Mat3 {
    let (sin, cos) = (-std::f32::consts::FRAC_PI_2).sin_cos();
    Mat3::from_cols(
        Vec3::X,
        Vec3::new(-0.0, cos, sin),
        Vec3::new(0.0, -sin, cos),
    )
}

fn stand_ins(size: Vec3) -> Vec<StandIn> {
    let bar = (size.min_element() / 4.0).min(1.0);
    let edge = (size - Vec3::splat(bar)) * 0.5;
    let part = |size: Vec3, at: Vec3, transparency: f32| StandIn {
        class: "Part",
        size,
        offset: CFrame {
            position: at,
            ..CFrame::IDENTITY
        },
        transparency,
    };
    let signs = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
    let mut parts = vec![part(size - Vec3::splat(bar), Vec3::ZERO, 0.8)];
    parts.extend(signs.map(|(x, z)| {
        part(
            Vec3::new(bar, size.y, bar),
            Vec3::new(x * edge.x, 0.0, z * edge.z),
            0.0,
        )
    }));
    parts.extend(signs.map(|(y, z)| {
        part(
            Vec3::new(size.x - 2.0 * bar, bar, bar),
            Vec3::new(0.0, y * edge.y, z * edge.z),
            0.0,
        )
    }));
    parts.extend(signs.map(|(x, y)| {
        part(
            Vec3::new(bar, bar, size.z - 2.0 * bar),
            Vec3::new(x * edge.x, y * edge.y, 0.0),
            0.0,
        )
    }));
    let scale = (size.x - 2.0 * LETTER_WIDTH)
        .min(size.y - 2.0 * LETTER_HEIGHT)
        .max(0.01);
    let depth = (scale.min(size.z) - 1.0) * LETTER_DEPTH;
    parts.push(StandIn {
        class: "MeshPart",
        size: Vec3::new(
            scale * LETTER_WIDTH,
            depth.max(0.001),
            scale * LETTER_HEIGHT,
        ),
        offset: CFrame {
            rotation: letter_rotation(),
            ..CFrame::IDENTITY
        },
        transparency: 0.0,
    });
    parts
}

fn place_stand_in(lua: &Lua, model: InstanceId) -> ApiResult<()> {
    let (pivot, size) = with_world(lua, |w| {
        (pivot_of(w, model), w.dom.vector3_property(model, "Size"))
    });
    let folder = emptied_folder(lua, model)?;
    let Some(size) = size else {
        return Ok(());
    };
    for stand_in in stand_ins(size) {
        let part = with_world(lua, |w| {
            let part = w.dom.create_by_name(stand_in.class)?;
            let mut values = vec![
                ("Size", Value::Vector3(Vector3(stand_in.size))),
                ("CFrame", Value::CFrame(pivot * stand_in.offset)),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                ("Color", Value::Color3(Color3::from_rgb(229, 0, 0))),
                ("Material", Value::Enum(Material::SmoothPlastic as u32)),
                ("Transparency", Value::Float32(stand_in.transparency)),
            ];
            if stand_in.class == "MeshPart" {
                w.dom.set_name(part, "OOF!".into())?;
                values.push(("InitialSize", Value::Vector3(Vector3(LETTER_MESH))));
            }
            for (name, value) in values {
                w.dom.set_property_by_name(part, name, value)?;
            }
            Ok::<_, DomError>(part)
        })?;
        removal::set_parent(lua, part, Some(folder))?;
    }
    Ok(())
}

fn apply_default_attributes(lua: &Lua, model: InstanceId, defaults: &mlua::Table) -> ApiResult<()> {
    let pending = with_world(lua, |w| w.area[SPACE].procedural_models.is_dirty(model));
    for pair in defaults.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair?;
        let LuaValue::String(name) = key else {
            return Err("Generator Attributes keys must be strings".into());
        };
        let name = name.to_string_lossy();
        let Some(value) = attribute_value(&value)? else {
            continue;
        };
        mutate(lua, |w| {
            if w.dom.attribute(model, &name).is_none() {
                w.dom.set_attribute(model, &name, Some(value))?;
            }
            Ok(())
        })?;
    }
    if !pending {
        with_world(lua, |w| w.area[SPACE].procedural_models.clear_dirty(model));
    }
    Ok(())
}

fn attributes_table(lua: &Lua, model: InstanceId) -> ApiResult<mlua::Table> {
    let attrs: Vec<(String, Value)> = with_world(lua, |w| {
        w.dom
            .get(model)
            .map(|instance| {
                instance
                    .attributes
                    .iter()
                    .map(|(name, value)| (name.to_owned(), value.clone()))
                    .collect()
            })
            .unwrap_or_default()
    });
    let table = lua.create_table()?;
    for (name, value) in attrs {
        table.raw_set(name, to_lua(lua, &value, None)?)?;
    }
    Ok(table)
}

fn parameters(lua: &Lua, model: InstanceId) -> ApiResult<mlua::Table> {
    let size = with_world(lua, |w| {
        let scale = w.dom.float_property(model, "Scale").unwrap_or(1.0);
        let size = w
            .dom
            .vector3_property(model, "Size")
            .unwrap_or(glam::Vec3::splat(12.0));
        let inverse = if scale.is_finite() && scale > 0.0 {
            1.0 / scale
        } else {
            1.0
        };
        let size = size * inverse;
        mlua::Vector::new(size.x, size.y, size.z)
    });
    let params = lua.create_table()?;
    params.set("Attributes", attributes_table(lua, model)?)?;
    params.set("Size", LuaValue::Vector(size))?;
    params.set("Pause", lua.create_function(|_, _: MultiValue| Ok(()))?)?;
    Ok(params)
}

fn prepare(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "prepare");
    let token = a.number(0)? as u64;
    let Some((model, generator)) = with_world(lua, |w| {
        let model = w.area[SPACE].procedural_models.run_of(token)?;
        let generator = w.area[SPACE]
            .procedural_models
            .running
            .get(&model)?
            .generator;
        w.modules.quiet.remove(&generator);
        Some((model, generator))
    }) else {
        return Err("Generation was cancelled".into());
    };
    let LuaValue::Table(module) = a.get(1) else {
        return Err("Generator module must return a table".into());
    };
    let LuaValue::Function(on_generate) = module.raw_get::<LuaValue>("OnGenerate")? else {
        return Err("Generator module must return a table with an OnGenerate function".into());
    };
    if let LuaValue::Table(defaults) = module.raw_get::<LuaValue>("Attributes")? {
        apply_default_attributes(lua, model, &defaults)?;
    }
    let params = parameters(lua, model)?;
    let target = with_world(lua, |w| -> ApiResult<InstanceId> {
        let target = w.dom.create_by_name("GeneratedFolder")?;
        match w.area[SPACE].procedural_models.running.get_mut(&model) {
            Some(run) if run.token == token && run.generator == generator => {
                run.target = Some(target);
                Ok(target)
            }
            _ => {
                w.dom.destroy(target)?;
                Err("Generation was cancelled".into())
            }
        }
    })?;
    Outcome::ret(lua, (on_generate, params, push_instance(lua, target)?))
}

fn finished(lua: &Lua, args: MultiValue) -> ApiResult<()> {
    let a = Args::new(args, "finished");
    let token = a.number(0)? as u64;
    let result = if a.truthy(1) {
        Ok(())
    } else {
        Err(display_value(lua, a.get(2)))
    };
    settle(lua, token, result);
    Ok(())
}

fn settle(lua: &Lua, token: u64, result: Result<(), String>) {
    let Some((model, run, outdated)) = with_world(lua, |w| {
        let model = w.area[SPACE].procedural_models.run_of(token)?;
        let run = w.area[SPACE].procedural_models.running.remove(&model)?;
        w.modules.quiet.remove(&run.generator);
        let outdated = run.yielded && w.area[SPACE].procedural_models.is_dirty(model);
        if !outdated {
            w.area[SPACE].procedural_models.clear_dirty(model);
        }
        Some((model, run, outdated))
    }) else {
        return;
    };
    if outdated {
        discard(lua, run.target);
        return;
    }
    let result = match (result, run.target) {
        (Ok(()), Some(target)) => migrate_target(lua, model, target).map_err(|e| e.0),
        (result, _) => result,
    };
    discard(lua, run.target);
    complete(lua, model, token, result);
}

fn complete(lua: &Lua, model: InstanceId, token: u64, result: Result<(), String>) {
    let ok = result.is_ok();
    let reported = match result {
        Ok(()) => set_generation_error(lua, model, String::new()),
        Err(message) => {
            let emptied = if with_world(lua, |w| is_live(w, model)) {
                place_stand_in(lua, model)
            } else {
                Ok(())
            };
            emptied.and_then(|()| set_generation_error(lua, model, message))
        }
    };
    if let Err(error) = reported {
        tracing::warn!("reporting a generation failed: {}", error.0);
    }
    with_world(lua, |w| {
        let waiters = w.area[SPACE].procedural_models.waiting.remove(&model);
        release(w, waiters.into_iter().flatten(), ok);
        w.area[SPACE].procedural_models.settled = Some((token, ok));
    });
}

fn release(w: &mut World, waiters: impl IntoIterator<Item = Waiter>, ok: bool) {
    for Waiter { thread, epoch } in waiters {
        w.scheduler.defer(Job::Resume {
            thread,
            args: vec![LuaValue::Boolean(ok)],
            wait: WaitKind::None,
            epoch,
        });
    }
}

fn migrate_target(lua: &Lua, model: InstanceId, target: InstanceId) -> ApiResult<()> {
    let folder = emptied_folder(lua, model)?;
    let children = with_world(lua, |w| {
        if is_live(w, target) {
            w.dom.children(target).to_vec()
        } else {
            Vec::new()
        }
    });
    for child in children {
        if with_world(lua, |w| {
            is_live(w, child) && w.dom.parent(child) == Some(target)
        }) {
            removal::set_parent(lua, child, Some(folder))?;
        }
    }
    let primary = with_world(lua, |w| {
        let part = w.area[SPACE].procedural_models.primary.remove(&target)?;
        (is_live(w, part) && w.dom.is_ancestor_of(folder, part)).then_some(part)
    });
    if primary.is_some() {
        set_ref(lua, model, primary)?;
    }
    Ok(())
}

fn discard(lua: &Lua, target: Option<InstanceId>) {
    let Some(target) = target else {
        return;
    };
    let live = with_world(lua, |w| {
        w.area[SPACE].procedural_models.primary.remove(&target);
        is_live(w, target)
    });
    if live && let Err(error) = removal::destroy(lua, target) {
        tracing::warn!("discarding a generation target failed: {error}");
    }
}

fn stop(lua: &Lua, run: &Run) {
    if run.thread.status() == ThreadStatus::Resumable
        && let Err(error) = cancel(lua, &run.thread)
    {
        tracing::warn!("cancelling a generation failed: {}", error.0);
    }
    with_world(lua, |w| w.modules.quiet.remove(&run.generator));
    abandon_load(lua, run.generator, &run.thread);
    discard(lua, run.target);
}

fn stop_running(lua: &Lua, model: InstanceId) {
    if let Some(run) = with_world(lua, |w| {
        w.area[SPACE].procedural_models.running.remove(&model)
    }) {
        stop(lua, &run);
    }
}

fn generation_thread(lua: &Lua) -> mlua::Result<Thread> {
    const KEY: &str = "rook.procedural_generation";
    let run = match lua.named_registry_value::<Option<Function>>(KEY)? {
        Some(run) => run,
        None => {
            let run: Function = lua
                .load(
                    r#"
                    local prepare, finished, pcall, require, error = ...
                    local function generate(token, generator)
                        local loaded, module = pcall(require, generator)
                        if not loaded then
                            error("Error loading Generator module", 0)
                        end
                        local onGenerate, parameters, target = prepare(token, module)
                        onGenerate(parameters, target)
                    end
                    return function(token, generator)
                        finished(token, pcall(generate, token, generator))
                    end
                    "#,
                )
                .set_name("=[rook] generation")
                .call((
                    api_fn(lua, prepare)?,
                    api_ret(lua, finished)?,
                    lua.globals().get::<Function>("pcall")?,
                    lua.globals().get::<Function>("require")?,
                    lua.globals().get::<Function>("error")?,
                ))?;
            lua.set_named_registry_value(KEY, &run)?;
            run
        }
    };
    lua.create_thread(run)
}

fn start(lua: &Lua, model: InstanceId) -> ApiResult<Started> {
    stop_running(lua, model);
    let (token, generator, valid) = with_world(lua, |w| {
        let state = &mut w.area[SPACE].procedural_models;
        state.clear_dirty(model);
        state.next_token += 1;
        let token = state.next_token;
        let generator = w.dom.ref_property(model, "Generator");
        let valid = generator.is_some_and(|g| is_live(w, g) && w.dom.is_a(g, "ModuleScript"));
        (token, generator, valid)
    });
    let Some(generator) = generator else {
        return Ok(Started::Abandoned);
    };
    if !valid {
        let message = "Generator must be a ModuleScript".to_owned();
        complete(lua, model, token, Err(message));
        return Ok(Started::Done(false));
    }
    let thread = generation_thread(lua)?;
    let module = push_instance(lua, generator)?;
    with_world(lua, |w| {
        if w.area[SPACE].procedural_models.stale.remove(&generator) {
            w.modules.results.remove(&generator);
            w.modules.failed.remove(&generator);
        }
        w.modules.quiet.insert(generator);
        let run = Run {
            token,
            thread: thread.clone(),
            generator,
            target: None,
            yielded: false,
        };
        w.area[SPACE].procedural_models.running.insert(model, run);
        w.area[SPACE].procedural_models.generating += 1;
    });
    resume(lua, &thread, (token as f64, module));
    let yielded = with_world(lua, |w| {
        let state = &mut w.area[SPACE].procedural_models;
        state.generating -= 1;
        let run = state.running.get_mut(&model)?;
        (run.token == token).then(|| {
            run.yielded = thread.status() == ThreadStatus::Resumable;
            run.yielded
        })
    });
    match yielded {
        Some(true) => {
            with_world(lua, |w| w.area[SPACE].procedural_models.clear_dirty(model));
            return Ok(Started::Yielded);
        }
        Some(false) => settle(lua, token, Err("OnGenerate did not finish".to_owned())),
        None => {}
    }
    Ok(with_world(lua, |w| {
        match w.area[SPACE].procedural_models.settled.take() {
            Some((settled, ok)) if settled == token => Started::Done(ok),
            _ => Started::Abandoned,
        }
    }))
}

fn reap(lua: &Lua) {
    let (runs, ended) = with_world(lua, |w| {
        let state = &mut w.area[SPACE].procedural_models;
        let waiters = std::mem::take(&mut state.abandoned_waiters);
        let runs = std::mem::take(&mut state.abandoned_runs);
        let mut ended: Vec<u64> = (state.running.values())
            .filter(|run| run.yielded && run.thread.status() != ThreadStatus::Resumable)
            .map(|run| run.token)
            .collect();
        ended.sort_unstable();
        release(w, waiters, false);
        (runs, ended)
    });
    for run in runs {
        stop(lua, &run);
    }
    for token in ended {
        settle(lua, token, Err("OnGenerate did not finish".to_owned()));
    }
}

/// Run pending scheduled generations once per frame.
pub(crate) fn step(lua: &Lua) {
    reap(lua);
    let mut ran = FxHashSet::default();
    for _ in 0..MAX_STEP_ROUNDS {
        let due = with_world(lua, |w| {
            let order = std::mem::take(&mut w.area[SPACE].procedural_models.order);
            let mut due = Vec::new();
            for id in order {
                if !w.area[SPACE].procedural_models.is_dirty(id) {
                    continue;
                }
                if ran.contains(&id) {
                    w.area[SPACE].procedural_models.order.push(id);
                    continue;
                }
                w.area[SPACE].procedural_models.clear_dirty(id);
                if is_live(w, id) && in_data_model(&w.dom, id) {
                    due.push(id);
                }
            }
            due
        });
        if due.is_empty() {
            break;
        }
        for id in due {
            ran.insert(id);
            if with_world(lua, |w| !is_live(w, id)) {
                continue;
            }
            if with_world(lua, |w| w.dom.ref_property(id, "Generator").is_none()) {
                clear_error(lua, id);
            } else if let Err(error) = start(lua, id) {
                tracing::warn!("starting a generation failed: {}", error.0);
            }
        }
    }
}

fn clear_error(lua: &Lua, model: InstanceId) {
    if let Err(error) = set_generation_error(lua, model, String::new()) {
        tracing::warn!("clearing a generation error failed: {}", error.0);
    }
    with_world(lua, |w| {
        let waiters = w.area[SPACE].procedural_models.waiting.remove(&model);
        release(w, waiters.into_iter().flatten(), true);
    });
}

fn force_generation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let caller = lua.current_thread();
    let (inside, pending) = with_world(lua, |w| {
        let state = &w.area[SPACE].procedural_models;
        let inside = state.generating > 0 || state.running.values().any(|r| r.thread == caller);
        let pending = state.is_dirty(this) || state.running.contains_key(&this);
        (inside, pending)
    });
    if inside {
        return Err(ScriptError(
            "ForceGeneration cannot be called inside a generator".into(),
        ));
    }
    if !pending {
        return Outcome::ret(lua, true);
    }
    if with_world(lua, |w| w.dom.ref_property(this, "Generator").is_none()) {
        with_world(lua, |w| w.area[SPACE].procedural_models.clear_dirty(this));
        clear_error(lua, this);
        return Outcome::ret(lua, true);
    }
    let started = start(lua, this)?;
    if started == Started::Yielded {
        stop_running(lua, this);
    }
    let ok = started == Started::Done(true);
    if !ok {
        with_world(lua, |w| {
            if is_live(w, this)
                && in_data_model(&w.dom, this)
                && w.dom.ref_property(this, "Generator").is_some()
            {
                w.area[SPACE].procedural_models.mark_dirty(this);
            }
        });
    }
    Outcome::ret(lua, ok)
}

fn wait_for_generation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| in_data_model(&w.dom, this)) {
        return Err(ScriptError(
            "ProceduralModel outside the DataModel will not generate, can't wait for generation."
                .into(),
        ));
    }
    let pending = with_world(lua, |w| {
        let state = &w.area[SPACE].procedural_models;
        state.is_dirty(this) || state.running.contains_key(&this)
    });
    if pending {
        let thread = lua.current_thread();
        let epoch = next_epoch(lua, &thread);
        with_world(lua, |w| {
            let waiters = w.area[SPACE]
                .procedural_models
                .waiting
                .entry(this)
                .or_default();
            waiters.push(Waiter { thread, epoch });
        });
        return Ok(Outcome::Yield);
    }
    Outcome::ret(lua, true)
}

fn set_primary_part(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if let Some(part) = a.object_of(lua, 0, "BasePart")? {
        with_world(lua, |w| {
            if w.dom.is_ancestor_of(this, part) {
                w.area[SPACE].procedural_models.primary.insert(this, part);
            }
        });
    }
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ProceduralModel", "ForceGeneration") => force_generation,
        ("ProceduralModel", "WaitForGenerationAsync") => wait_for_generation,
        ("GeneratedFolder", "SetPrimaryPart") => set_primary_part,
        _ => return None,
    })
}
