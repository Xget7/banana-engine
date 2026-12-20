//! ProceduralModel generation and GeneratedFolder:SetPrimaryPart
//! (creator-docs snapshot 2026-12-18).
//!
//! Generation runs a ModuleScript's `OnGenerate(parameters, targetContainer)`
//! into a detached GeneratedFolder, then migrates the children into the
//! model's own GeneratedFolder and reports errors through `GenerationError`.
//! Parameter changes mark a model dirty; normal generation happens once per
//! frame in `step`, while `ForceGeneration` runs pending work synchronously
//! and `WaitForGenerationAsync` waits by running it synchronously.

use mlua::{Function, Lua, MultiValue, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::api::methods::instances::attributes::attribute_value;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message, with_world};

const MAX_STEP_ROUNDS: usize = 64;

#[derive(Debug, Default)]
pub(crate) struct ProceduralModels {
    dirty: FxHashSet<InstanceId>,
    order: Vec<InstanceId>,
    /// How many generator callbacks are on the stack; ForceGeneration is
    /// refused while non-zero.
    pub(crate) generating: usize,
    /// A GeneratedFolder's chosen PrimaryPart while it is a generation
    /// target.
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

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.dirty.remove(&id);
        self.order.retain(|&x| x != id);
        self.primary.remove(&id);
        self.primary.retain(|_, &mut part| part != id);
    }

    pub(crate) fn note_change(&mut self, dom: &Dom, change: &Change) {
        match change {
            Change::Property { id, property } => {
                let name = dom.database().property(*property).name;
                if dom.is_a(*id, "ProceduralModel") && matches!(name, "Generator" | "Size") {
                    if name == "Generator" && dom.ref_property(*id, "Generator").is_none() {
                        self.clear_dirty(*id);
                    } else if in_data_model(dom, *id) {
                        self.mark_dirty(*id);
                    }
                } else if dom.is_a(*id, "ModuleScript")
                    && matches!(name, "Source" | "Sandboxed" | "Capabilities")
                {
                    for model in models_with_generator(dom, *id) {
                        if in_data_model(dom, model) {
                            self.mark_dirty(model);
                        }
                    }
                }
            }
            Change::Attribute { id, .. } => {
                if dom.is_a(*id, "ProceduralModel")
                    && dom.ref_property(*id, "Generator").is_some()
                    && in_data_model(dom, *id)
                {
                    self.mark_dirty(*id);
                }
            }
            Change::Reparented { subtree, .. } => {
                for &id in subtree {
                    if !dom.is_a(id, "ProceduralModel") {
                        continue;
                    }
                    if in_data_model(dom, id) && dom.ref_property(id, "Generator").is_some() {
                        self.mark_dirty(id);
                    } else if !in_data_model(dom, id) {
                        self.clear_dirty(id);
                    }
                }
            }
            Change::Destroyed(id) | Change::Collected(id) => self.forget(*id),
            _ => {}
        }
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

fn set_generation_error(w: &mut crate::runtime::world::World, model: InstanceId, message: &str) {
    let was = w.dom.journal().is_enabled();
    w.dom.journal_mut().set_enabled(false);
    let _ = w
        .dom
        .set_property_by_name(model, "GenerationError", Value::String(message.to_owned()));
    w.dom.journal_mut().set_enabled(was);
}

fn clear_generated_contents(w: &mut crate::runtime::world::World, model: InstanceId) {
    let existing = w
        .dom
        .children(model)
        .iter()
        .copied()
        .find(|&child| w.dom.is_a(child, "GeneratedFolder"));
    let folder = match existing {
        Some(folder) => folder,
        None => {
            let Ok(folder) = w.dom.create_by_name("GeneratedFolder") else {
                return;
            };
            w.dom.attach_unchecked(folder, model);
            folder
        }
    };
    if let Some(primary) = w.dom.ref_property(model, "PrimaryPart")
        && w.dom.is_ancestor_of(folder, primary)
    {
        let _ = w
            .dom
            .set_property_by_name(model, "PrimaryPart", Value::Ref(None));
    }
    let old = w.dom.children(folder).to_vec();
    for child in old {
        let _ = w.dom.destroy(child);
    }
}

fn generated_folder(w: &mut crate::runtime::world::World, model: InstanceId) -> Option<InstanceId> {
    let existing = w
        .dom
        .children(model)
        .iter()
        .copied()
        .find(|&child| w.dom.is_a(child, "GeneratedFolder"));
    if let Some(folder) = existing {
        return Some(folder);
    }
    let folder = w.dom.create_by_name("GeneratedFolder").ok()?;
    w.dom.attach_unchecked(folder, model);
    Some(folder)
}

fn apply_default_attributes(
    lua: &Lua,
    model: InstanceId,
    defaults: &mlua::Table,
) -> Result<(), String> {
    let mut values = Vec::new();
    for pair in defaults.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair.map_err(|e| lua_error_message(&e))?;
        let LuaValue::String(name) = key else {
            return Err("Generator Attributes keys must be strings".into());
        };
        let name = name.to_string_lossy();
        if let Some(value) = attribute_value(&value).map_err(|e| e.0)? {
            values.push((name, value))
        }
    }
    let _ = lua;
    with_world(lua, |w| -> Result<(), String> {
        let was = w.dom.journal().is_enabled();
        w.dom.journal_mut().set_enabled(false);
        let mut result = Ok(());
        for (name, value) in values {
            if w.dom.attribute(model, &name).is_none()
                && let Err(error) = w.dom.set_attribute(model, &name, Some(value))
            {
                result = Err(error.to_string());
                break;
            }
        }
        w.dom.journal_mut().set_enabled(was);
        result
    })
}

fn attributes_table(lua: &Lua, model: InstanceId) -> Result<mlua::Table, String> {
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
    let table = lua.create_table().map_err(|e| e.to_string())?;
    for (name, value) in attrs {
        let converted = to_lua(lua, &value, None).map_err(|e| e.to_string())?;
        table.raw_set(name, converted).map_err(|e| e.to_string())?;
    }
    Ok(table)
}

fn migrate_target(lua: &Lua, model: InstanceId, target: InstanceId) -> Result<(), String> {
    with_world(lua, |w| -> Result<(), String> {
        let was = w.dom.journal().is_enabled();
        w.dom.journal_mut().set_enabled(false);
        let result = (|| -> Result<(), String> {
            let new_children = w.dom.children(target).to_vec();
            let folder = generated_folder(w, model)
                .ok_or_else(|| "Unable to create generated folder".to_owned())?;
            let old_primary = w.dom.ref_property(model, "PrimaryPart");
            if old_primary.is_some_and(|part| w.dom.is_ancestor_of(folder, part)) {
                let _ = w
                    .dom
                    .set_property_by_name(model, "PrimaryPart", Value::Ref(None));
            }
            let old_children = w.dom.children(folder).to_vec();
            for child in old_children {
                let _ = w.dom.destroy(child);
            }
            for child in new_children {
                w.dom
                    .set_parent(child, Some(folder))
                    .map_err(|error| error.to_string())?;
            }
            let primary = w.procedural_models.primary.remove(&target);
            if let Some(part) = primary
                && w.dom.get(part).is_some()
                && !w.dom.is_destroyed(part)
                && w.dom.is_ancestor_of(folder, part)
            {
                let _ = w.dom.set_property_by_name(
                    model,
                    "PrimaryPart",
                    Value::Ref(Some(part.to_ref())),
                );
            }
            let _ = w.dom.destroy(target);
            Ok(())
        })();
        w.dom.journal_mut().set_enabled(was);
        result
    })
}

fn fail_generation(lua: &Lua, model: InstanceId, target: Option<InstanceId>, message: String) {
    with_world(lua, |w| {
        let was = w.dom.journal().is_enabled();
        w.dom.journal_mut().set_enabled(false);
        if let Some(target) = target {
            w.procedural_models.primary.remove(&target);
            if w.dom.get(target).is_some() {
                let _ = w.dom.destroy(target);
            }
        }
        clear_generated_contents(w, model);
        let _ = w
            .dom
            .set_property_by_name(model, "GenerationError", Value::String(message));
        w.dom.journal_mut().set_enabled(was);
    });
}

fn generate(lua: &Lua, model: InstanceId) -> Result<(), String> {
    let generator = with_world(lua, |w| {
        if w.dom.get(model).is_none() || w.dom.is_destroyed(model) {
            return Err("ProceduralModel no longer exists".to_owned());
        }
        w.dom
            .ref_property(model, "Generator")
            .ok_or_else(|| "no generator".to_owned())
    });
    let generator = match generator {
        Ok(generator) => generator,
        Err(reason) if reason == "no generator" => return Ok(()),
        Err(reason) => return Err(reason),
    };
    let valid_module = with_world(lua, |w| {
        w.dom.get(generator).is_some()
            && !w.dom.is_destroyed(generator)
            && w.dom.is_a(generator, "ModuleScript")
    });
    if !valid_module {
        return Err("Generator must be a ModuleScript".into());
    }

    // Reload the generator module so its current Source is used.
    with_world(lua, |w| {
        if let Some(key) = w.modules.results.remove(&generator) {
            drop(key);
        }
    });
    let require: Function = lua
        .globals()
        .get("require")
        .map_err(|e| lua_error_message(&e))?;
    let (log_len, history_len, errors) =
        with_world(lua, |w| (w.log.len(), w.history.len(), w.errors));
    let loaded = require.call(push_instance(lua, generator).map_err(|e| e.to_string())?);
    if loaded.is_err() {
        with_world(lua, |w| {
            w.log.truncate(log_len);
            while w.history.len() > history_len {
                w.history.pop_back();
            }
            w.errors = errors;
        });
    }
    let module_value: LuaValue = loaded.map_err(|e| lua_error_message(&e))?;
    let LuaValue::Table(module) = module_value else {
        return Err("Generator module must return a table".into());
    };
    let on_generate: Function = match module.raw_get::<LuaValue>("OnGenerate") {
        Ok(LuaValue::Function(function)) => function,
        _ => {
            return Err("Generator module must return a table with an OnGenerate function".into());
        }
    };
    if let Ok(LuaValue::Table(defaults)) = module.raw_get::<LuaValue>("Attributes") {
        apply_default_attributes(lua, model, &defaults)?;
    }

    let attributes = attributes_table(lua, model)?;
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
    let params = lua.create_table().map_err(|e| e.to_string())?;
    params
        .set("Attributes", attributes)
        .map_err(|e| e.to_string())?;
    params
        .set("Size", LuaValue::Vector(size))
        .map_err(|e| e.to_string())?;
    let pause = lua
        .create_function(|_, _: MultiValue| Ok(()))
        .map_err(|e| e.to_string())?;
    params.set("Pause", pause).map_err(|e| e.to_string())?;

    let target = with_world(lua, |w| -> Result<InstanceId, String> {
        let was = w.dom.journal().is_enabled();
        w.dom.journal_mut().set_enabled(false);
        let result = w
            .dom
            .create_by_name("GeneratedFolder")
            .map_err(|error| error.to_string());
        w.dom.journal_mut().set_enabled(was);
        result
    })?;
    let target_ud = push_instance(lua, target).map_err(|e| e.to_string())?;

    with_world(lua, |w| w.procedural_models.generating += 1);
    let called = on_generate.call::<MultiValue>((params, target_ud));
    with_world(lua, |w| {
        w.procedural_models.generating = w.procedural_models.generating.saturating_sub(1);
    });
    if let Err(error) = called {
        let message = lua_error_message(&error);
        fail_generation(lua, model, Some(target), message.clone());
        return Err(message);
    }
    if let Err(error) = migrate_target(lua, model, target) {
        fail_generation(lua, model, Some(target), error.clone());
        return Err(error);
    }
    Ok(())
}

/// Run generation for `model`; failures are stored in GenerationError and
/// can be re-queued for ForceGeneration.
fn run_generation(lua: &Lua, model: InstanceId, requeue_on_failure: bool) -> bool {
    match generate(lua, model) {
        Ok(()) => {
            with_world(lua, |w| {
                w.procedural_models.clear_dirty(model);
                set_generation_error(w, model, "");
            });
            true
        }
        Err(message) => {
            fail_generation(lua, model, None, message);
            with_world(lua, |w| {
                if requeue_on_failure
                    && in_data_model(&w.dom, model)
                    && w.dom.ref_property(model, "Generator").is_some()
                {
                    w.procedural_models.mark_dirty(model);
                } else {
                    w.procedural_models.clear_dirty(model);
                }
            });
            false
        }
    }
}

/// Run pending scheduled generations once per frame.
pub(crate) fn step(lua: &Lua) {
    for _ in 0..MAX_STEP_ROUNDS {
        let due = with_world(lua, |w| {
            let order = std::mem::take(&mut w.procedural_models.order);
            let mut due = Vec::new();
            for id in order {
                if !w.procedural_models.dirty.remove(&id) {
                    continue;
                }
                if !in_data_model(&w.dom, id)
                    || w.dom.get(id).is_none()
                    || w.dom.is_destroyed(id)
                    || w.dom.ref_property(id, "Generator").is_none()
                {
                    continue;
                }
                due.push(id);
            }
            due
        });
        if due.is_empty() {
            break;
        }
        for id in due {
            run_generation(lua, id, false);
        }
    }
}

fn force_generation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.procedural_models.generating > 0) {
        return Err(ScriptError(
            "ForceGeneration cannot be called from inside OnGenerate".into(),
        ));
    }
    if !with_world(lua, |w| w.procedural_models.is_dirty(this)) {
        return Outcome::ret(lua, true);
    }
    let ok = run_generation(lua, this, true);
    Outcome::ret(lua, ok)
}

fn wait_for_generation(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| in_data_model(&w.dom, this)) {
        return Err(ScriptError(
            "ProceduralModel is not in the DataModel".into(),
        ));
    }
    let dirty = with_world(lua, |w| w.procedural_models.is_dirty(this));
    let ok = if dirty {
        run_generation(lua, this, false)
    } else {
        with_world(lua, |w| {
            w.dom
                .string_property(this, "GenerationError")
                .unwrap_or_default()
                .is_empty()
        })
    };
    let still = with_world(lua, |w| in_data_model(&w.dom, this));
    Outcome::ret(lua, ok && still)
}

fn set_primary_part(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = a.instance(0)?;
    let valid = with_world(lua, |w| w.dom.is_a(part, "BasePart"));
    if !valid {
        return Err(ScriptError(
            "Parameter 1 must be BasePart in SetPrimaryPart.".into(),
        ));
    }
    let inside = with_world(lua, |w| w.dom.is_ancestor_of(this, part));
    if !inside {
        return Err(ScriptError(
            "Parameter 1 must be a BasePart inside this GeneratedFolder.".into(),
        ));
    }
    with_world(lua, |w| {
        w.procedural_models.primary.insert(this, part);
    });
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ProceduralModel", "ForceGeneration") => force_generation,
        ("ProceduralModel", "WaitForGenerationAsync") => wait_for_generation,
        ("GeneratedFolder", "SetPrimaryPart") => set_primary_part,
        _ => return None,
    })
}
