//! Roblox globals: output, legacy and `task` scheduling,
//! `getfenv`, `Instance.new`, `game`/`workspace`.
//!
//! The list follows creator-docs "Roblox globals" and the `task` library
//! page.

use crate::runtime::scheduler::{LEGACY_MIN_WAIT, Queue};
use mlua::{Function, Lua, MultiValue, Table, Thread, Value as LuaValue};
use unicode_normalization::UnicodeNormalization;

mod getfenv;
mod instance_new;
mod libraries;
mod new_name;
mod output;
mod scheduling;
mod string_format;

use instance_new::instance_table;
pub(crate) use instance_new::refusal as creation_refusal;
use new_name::new_name;
use output::*;
pub(crate) use output::{deliver_messages, log_uncaught};
use scheduling::*;

use super::instance::push_instance;
use crate::runtime::ctx::args::{Args, display_value, string_text};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, api_ret, with_world};
use crate::runtime::threads::resume;
use crate::runtime::world::{Job, MessageType, WaitKind};

/// `utf8.nfcnormalize` and `utf8.nfdnormalize` (creator-docs utf8).
fn normalized(args: MultiValue, form: fn(&str) -> String) -> ApiResult<String> {
    let text = Args::new(args, "utf8.nfcnormalize").string(0)?;
    Ok(form(&text))
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let g = lua.globals();

    let utf8: Table = g.get("utf8")?;
    utf8.set(
        "nfcnormalize",
        api_ret(lua, |_, args| normalized(args, |s| s.nfc().collect()))?,
    )?;
    utf8.set(
        "nfdnormalize",
        api_ret(lua, |_, args| normalized(args, |s| s.nfd().collect()))?,
    )?;

    // Originals of library functions engine-side Luau code relies on.
    let std = lua.create_table()?;
    for name in ["coroutine", "error", "type", "pcall", "select", "table"] {
        std.set(name, g.get::<LuaValue>(name)?)?;
    }

    g.set(
        "error",
        crate::runtime::threads::raised::error_function(lua)?,
    )?;

    g.set(
        "print",
        api_ret(lua, |lua, args| {
            log(lua, MessageType::Output, &args);
            Ok(())
        })?,
    )?;
    let warn = api_ret(lua, |lua, args| {
        log(lua, MessageType::Warning, &args);
        Ok(())
    })?;
    g.set("warn", warn.clone())?;
    std.set("warn", warn)?;

    let wait_fn = api_fn(lua, wait)?;
    g.set("wait", wait_fn.clone())?;
    g.set("Wait", wait_fn)?;
    let delay_fn = api_fn(lua, delay)?;
    g.set("delay", delay_fn.clone())?;
    g.set("Delay", delay_fn)?;
    let spawn_fn = api_fn(lua, legacy_spawn)?;
    g.set("spawn", spawn_fn.clone())?;
    g.set("Spawn", spawn_fn)?;

    let task = lua.create_table()?;
    task.set("wait", api_fn(lua, task_wait)?)?;
    task.set("spawn", api_fn(lua, task_spawn)?)?;
    task.set("defer", api_fn(lua, task_defer)?)?;
    task.set("delay", api_fn(lua, task_delay)?)?;
    task.set("cancel", api_fn(lua, task_cancel)?)?;
    // One engine thread: the parallel phases have nothing to switch to.
    let noop = lua.create_function(|_, ()| Ok(()))?;
    task.set("synchronize", noop.clone())?;
    task.set("desynchronize", noop)?;
    g.set("task", task.clone())?;
    std.set("task", task)?;
    std.set(
        "get_callback",
        lua.create_function(|lua, (inst, name): (mlua::AnyUserData, String)| {
            let id = super::instance::borrowed_id(&inst)?;
            super::methods::instances::bindables::get_callback(lua, id, &name)
        })?,
    )?;
    std.set(
        "string_argument",
        lua.create_function(|_, v: LuaValue| Ok(string_text(&v)))?,
    )?;
    lua.set_named_registry_value("rook.std", std.clone())?;

    let time_fn = api_ret(lua, |lua, _| Ok(now(lua)))?;
    g.set("time", time_fn.clone())?;
    g.set("elapsedTime", time_fn.clone())?;
    g.set("ElapsedTime", time_fn)?;
    let start_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    // Fixed clocks keep tick() consistent with game time.
    g.set(
        "tick",
        api_ret(lua, move |lua, _| Ok(start_epoch + now(lua)))?,
    )?;
    g.set("getfenv", getfenv::getfenv(lua, std.get("error")?)?)?;
    g.set("setfenv", getfenv::setfenv(lua, std.get("error")?)?)?;
    std.set(
        "datastore",
        super::methods::web::data_stores::datastore_helpers(lua)?,
    )?;
    g.set(
        "version",
        lua.create_function(|_, ()| Ok(rook_reflection::roblox_version()))?,
    )?;
    g.set(
        "Version",
        lua.create_function(|_, ()| Ok(rook_reflection::roblox_version()))?,
    )?;
    g.set(
        "printidentity",
        api_ret(lua, |lua, args| {
            let a = Args::new(args, "printidentity");
            let prefix = a
                .opt_string(0)?
                .unwrap_or_else(|| "Current identity is".into());
            log_text(lua, MessageType::Output, &format!("{prefix} 2"));
            Ok(())
        })?,
    )?;
    // `settings()` and `UserSettings()`: one of each per DataModel, outside
    // its tree.
    for (global, class) in [
        ("settings", "GlobalSettings"),
        ("UserSettings", "UserSettings"),
    ] {
        let key = format!("rook.{class}");
        g.set(
            global,
            lua.create_function(move |lua, ()| {
                if class == "GlobalSettings"
                    && !crate::api::methods::script_context::may_use_capability(lua)
                {
                    return Err(crate::types::err(
                        "The current thread cannot call 'settings' (lacking capability Plugin)",
                    ));
                }
                if let Some(ud) = lua.named_registry_value::<Option<mlua::AnyUserData>>(&key)? {
                    return Ok(ud);
                }
                let id = with_world(lua, |w| -> Result<_, rook_dom::DomError> {
                    // Scripts read `UserSettings().GameSettings` without
                    // asking for the service first: the player's settings,
                    // which the engine fills from their saved file.
                    if class == "UserSettings" {
                        return Ok(crate::user_settings::ensure(w).0);
                    }
                    let id = w.dom.create_by_name(class)?;
                    w.dom.set_name(id, class.to_owned())?;
                    // And `settings().Rendering`.
                    for (child, name) in [
                        ("RenderSettings", "Rendering"),
                        ("NetworkSettings", "Network"),
                        ("PhysicsSettings", "Physics"),
                        ("DebugSettings", "Diagnostics"),
                    ] {
                        let c = w.dom.create_by_name(child)?;
                        w.dom.set_name(c, name.into())?;
                        w.dom.set_parent(c, Some(id))?;
                    }
                    Ok(id)
                })
                .map_err(|e| mlua::Error::RuntimeError(e.to_string()))?;
                let ud = push_instance(lua, id)?;
                lua.set_named_registry_value(&key, &ud)?;
                Ok(ud)
            })?,
        )?;
    }
    g.set(
        "stats",
        lua.create_function(|lua, _: MultiValue| {
            let id = with_world(lua, |w| w.dom.get_service("Stats"))
                .map_err(|e| mlua::Error::RuntimeError(e.to_string()))?;
            push_instance(lua, id)
        })?,
    )?;
    for name in ["PluginManager", "DebuggerManager"] {
        g.set(
            name,
            lua.create_function(move |_, _: MultiValue| {
                Err::<(), _>(crate::types::err(format!(
                    "The current thread cannot call '{name}' (lacking capability Plugin)"
                )))
            })?,
        )?;
    }
    // Roblox's profiler and memory-category marks: no profiler to feed.
    let debug: Table = g.get("debug")?;
    let noop = lua.create_function(|_, _: MultiValue| Ok(()))?;
    for name in ["profilebegin", "profileend"] {
        debug.set(name, noop.clone())?;
    }
    protected_calls(lua)?;
    finalizers(lua, &std)?;
    libraries::install(lua)?;
    g.set("shared", lua.create_table()?)?;
    g.set("Instance", instance_table(lua)?)?;

    let (root, workspace) = with_world(lua, |w| {
        let root = w.dom.root();
        (root, w.dom.get_service("Workspace").ok())
    });
    let game = push_instance(lua, root)?;
    g.set("game", game.clone())?;
    g.set("Game", game)?;
    if let Some(ws) = workspace {
        let ws = push_instance(lua, ws)?;
        g.set("workspace", ws.clone())?;
        g.set("Workspace", ws)?;
    }
    let loadstring: LuaValue = g.get("loadstring")?;
    let loadstring = match loadstring {
        LuaValue::Function(raw) => {
            // Roblox's loadstring returns nil and the message when compiling
            // fails, where Luau's raw function raises (creator-docs
            // LuaGlobals.loadstring).
            let wrapped = lua.create_function(move |lua, args: MultiValue| {
                crate::api::sandbox::check_call(lua, "loadstring", Some("LoadString"))
                    .map_err(|e| crate::types::err(e.0))?;
                match raw.call::<MultiValue>(args) {
                    Ok(result) => {
                        if let Some(LuaValue::Function(chunk)) = result.front() {
                            crate::api::sandbox::adopt(lua, chunk)?;
                        }
                        Ok(result)
                    }
                    Err(error) => Ok(MultiValue::from_vec(vec![
                        LuaValue::Nil,
                        LuaValue::String(
                            lua.create_string(crate::runtime::ctx::lua_error_message(&error))?,
                        ),
                    ])),
                }
            })?;
            let value = LuaValue::Function(wrapped);
            g.set("loadstring", value.clone())?;
            value
        }
        other => other,
    };
    lua.set_named_registry_value("rook.loadstring", loadstring)?;
    install_engine_helpers(lua)?;
    Ok(())
}

fn finalizers(lua: &Lua, std: &Table) -> mlua::Result<()> {
    let coroutine: Table = lua.globals().get("coroutine")?;
    let close: Function = coroutine.get("close")?;
    std.set("close", close.clone())?;
    let wrapped: Table = lua
        .load(include_str!("luau/finally.luau"))
        .set_name("=[rook] coroutine.finally")
        .call((
            coroutine.get::<Function>("resume")?,
            close,
            coroutine.get::<Function>("status")?,
            lua.globals().get::<Function>("select")?,
            lua.globals().get::<Function>("type")?,
            lua.globals().get::<Function>("typeof")?,
            lua.globals().get::<Function>("pcall")?,
            std.get::<Function>("error")?,
        ))?;
    for name in ["finally", "resume", "close"] {
        coroutine.set(name, wrapped.get::<Function>(name)?)?;
    }
    lua.set_named_registry_value("rook.finalizers", wrapped.get::<Table>("finalizers")?)?;
    lua.set_named_registry_value("rook.finalize", wrapped.get::<Function>("run")?)
}

/// Enable or disable the Luau `loadstring` global, from
/// ServerScriptService.LoadStringEnabled. The original function is kept in
/// the registry because engine startup and scripts can turn it off again.
pub(crate) fn set_loadstring(lua: &Lua, enabled: bool) -> mlua::Result<()> {
    let original: LuaValue = lua.named_registry_value("rook.loadstring")?;
    let value = if enabled {
        original
    } else {
        LuaValue::Function(crate::runtime::ctx::api_fn(lua, |_, _| {
            Err(ScriptError("loadstring() is not available".into()))
        })?)
    };
    lua.globals().raw_set("loadstring", value)
}

/// A failed datatype method raises an mlua error object. Scripts see every
/// error of an engine function as a string (observed in Studio 0.746), so
/// what hands an error to a script hands it over as its message.
fn protected_calls(lua: &Lua) -> mlua::Result<()> {
    let text = lua.create_function(|lua, e: LuaValue| match e {
        LuaValue::Error(e) => lua
            .create_string(crate::runtime::ctx::lua_error_message(&e))
            .map(LuaValue::String),
        other => Ok(other),
    })?;
    let g = lua.globals();
    let coroutine: Table = g.get("coroutine")?;
    let wrapped: Table = lua
        .load(
            r#"
            local text, type, select, pcall, xpcall, resume = ...
            local function settled(ok, ...)
                if ok or type((...)) ~= "userdata" then
                    return ok, ...
                end
                return ok, text((...)), select(2, ...)
            end
            return {
                pcall = function(...)
                    return settled(pcall(...))
                end,
                xpcall = function(f, handler, ...)
                    return xpcall(f, function(e)
                        return handler(text(e))
                    end, ...)
                end,
                resume = function(...)
                    return settled(resume(...))
                end,
            }
            "#,
        )
        .set_name("=[rook] protected calls")
        .call((
            text,
            g.get::<Function>("type")?,
            g.get::<Function>("select")?,
            g.get::<Function>("pcall")?,
            g.get::<Function>("xpcall")?,
            coroutine.get::<Function>("resume")?,
        ))?;
    let pcall = wrapped.get::<Function>("pcall")?;
    g.set("pcall", pcall.clone())?;
    g.set("ypcall", pcall)?;
    g.set("xpcall", wrapped.get::<Function>("xpcall")?)?;
    coroutine.set("resume", wrapped.get::<Function>("resume")?)
}

/// Helpers for engine features written in Luau (tweens, UIPageLayout).
/// They bypass the rules game scripts follow, so they live only in the
/// registry.
fn install_engine_helpers(lua: &Lua) -> mlua::Result<()> {
    use mlua::AnyUserData;
    let std: Table = lua.named_registry_value("rook.std")?;
    let g = lua.globals();
    for name in [
        "typeof",
        "pairs",
        "ipairs",
        "next",
        "setmetatable",
        "math",
        "string",
        "tostring",
        "tonumber",
        "game",
    ] {
        std.set(name, g.get::<LuaValue>(name)?)?;
    }
    std.set(
        "set_internal",
        lua.create_function(
            |lua, (inst, name, value): (AnyUserData, String, LuaValue)| {
                let id = super::instance::borrowed_id(&inst)?;
                if crate::api::sandbox::check_write(lua, &name).is_err() {
                    return Ok(());
                }
                let known = with_world(lua, |w| w.dom.property_id(id, &name).is_some());
                // Not a stored property, or a value Rook can't store (a
                // DateTime): keep it as a runtime value, which reads first.
                if !known
                    || !matches!(
                        super::instance::write_property(lua, id, &name, &value),
                        Ok(Ok(()))
                    )
                {
                    return super::instance::set_runtime_property(lua, id, &name, value);
                }
                Ok(())
            },
        )?,
    )?;
    std.set(
        "fire",
        lua.create_function(
            |lua, (inst, name, args): (AnyUserData, String, mlua::Variadic<LuaValue>)| {
                let id = super::instance::borrowed_id(&inst)?;
                // Only engine events raised from Luau are listed here.
                let event: &'static str = match name.as_str() {
                    "Completed" => "Completed",
                    "Stopped" => "Stopped",
                    "MessageOut" => "MessageOut",
                    "MessageReceived" => "MessageReceived",
                    "SendingMessage" => "SendingMessage",
                    "Chatted" => "Chatted",
                    "Triggered" => "Triggered",
                    _ => {
                        return Err(mlua::Error::RuntimeError(format!(
                            "unknown engine event {name}"
                        )));
                    }
                };
                crate::runtime::threads::fire(
                    lua,
                    &crate::runtime::signal::SignalKey::event(id, event),
                    &args.into_iter().collect::<Vec<_>>(),
                );
                Ok(())
            },
        )?,
    )?;
    std.set(
        "new_instance",
        lua.create_function(|lua, class: String| {
            let id = with_world(lua, |w| w.dom.create_by_name(&class))
                .map_err(|e| mlua::Error::RuntimeError(e.to_string()))?;
            push_instance(lua, id)
        })?,
    )?;
    std.set(
        "describe_property",
        lua.create_function(|lua, (inst, name): (AnyUserData, String)| {
            let id = super::instance::borrowed_id(&inst)?;
            Ok(super::instance::describe_property(lua, id, &name).unzip())
        })?,
    )?;
    std.set(
        "pages",
        lua.create_function(|lua, inst: AnyUserData| {
            let id = super::instance::borrowed_id(&inst)?;
            super::methods::gui::layouts::refresh(lua, None, false);
            let pages = with_world(lua, |w| w.gui.pages(&mut w.dom, id));
            (pages.into_iter())
                .map(|p| push_instance(lua, p))
                .collect::<mlua::Result<Vec<_>>>()
        })?,
    )?;
    std.set(
        "turn_pages",
        lua.create_function(|lua, (inst, at): (AnyUserData, Option<f32>)| {
            let id = super::instance::borrowed_id(&inst)?;
            with_world(lua, |w| w.gui.turn_pages(id, at));
            Ok(())
        })?,
    )?;
    let run_service = with_world(lua, |w| w.dom.get_service("RunService").ok());
    if let Some(rs) = run_service {
        let heartbeat = super::instance::get_member(lua, rs, "Heartbeat")
            .map_err(|e| mlua::Error::RuntimeError(e.0))?
            .0;
        std.set("heartbeat", heartbeat)?;
        std.set(
            "frame_delta",
            lua.create_function(|lua, ()| Ok(with_world(lua, |w| w.scheduler.delta())))?,
        )?;
        let tween: Table = lua
            .load(include_str!("luau/tween.luau"))
            .set_name("=[rook] Tween")
            .call(std.clone())?;
        lua.set_named_registry_value("rook.tween_step", tween.get::<Function>("step")?)?;
        std.set("tween", tween)?;
        let pages: Table = lua
            .load(include_str!("luau/page_layout.luau"))
            .set_name("=[rook] UIPageLayout")
            .call(std.clone())?;
        std.set("page_layout", pages)?;
    }
    let render: Table = lua
        .load(include_str!("luau/render_step.luau"))
        .set_name("=[rook] RenderStep")
        .call(std.clone())?;
    lua.set_named_registry_value("rook.render_step", render.get::<Function>("step")?)?;
    std.set("render_step", render)?;
    let actions: Table = lua
        .load(include_str!("luau/context_action.luau"))
        .set_name("=[rook] ContextActionService")
        .call(std.clone())?;
    lua.set_named_registry_value("rook.context_action", actions.get::<Function>("input")?)?;
    std.set("context_action", actions)?;
    let mem_storage: Table = lua
        .load(include_str!("luau/mem_storage.luau"))
        .set_name("=[rook] MemStorageService")
        .call(std.clone())?;
    std.set("mem_storage", mem_storage)?;
    output::install_logging(lua, &std)?;
    Ok(())
}
