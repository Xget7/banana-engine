use mlua::{Function, Lua, MultiValue, Table, Thread, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_types::RunContext;

use super::instance::{LuaInstance, push_instance};
use super::sandbox;
use crate::runtime::bytecode;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, api_fn, api_ret, with_world};
use crate::runtime::threads::spawn;
use crate::runtime::world::{Job, MessageType, WaitKind, World};

fn source_of(lua: &Lua, id: InstanceId) -> String {
    with_world(lua, |w| {
        w.dom.string_property(id, "Source").unwrap_or_default()
    })
}

/// A fresh environment whose globals fall back to the shared ones, with
/// `script` set. Global assignments stay in the script's own environment.
fn environment(lua: &Lua, script: InstanceId) -> mlua::Result<Table> {
    let env = fresh_environment(lua)?;
    env.raw_set("script", push_instance(lua, script)?)?;
    sandbox::script(lua, &env, script)?;
    lua.named_registry_value::<Table>("rook.env_scripts")?
        .raw_set(env.clone(), push_instance(lua, script)?)?;
    Ok(env)
}

pub fn script_of_env(lua: &Lua, env: &Table) -> Option<InstanceId> {
    let owned = lua
        .named_registry_value::<Table>("rook.env_scripts")
        .and_then(|t| t.raw_get::<LuaValue>(env))
        .ok()?;
    let script = match owned {
        LuaValue::Nil => env.get::<LuaValue>("script").ok()?,
        script => script,
    };
    match script {
        LuaValue::UserData(u) => u.borrow::<LuaInstance>().ok().map(|i| i.0),
        _ => None,
    }
}

/// Compile a script's source to run in `env` (once per source, see
/// [`bytecode`](crate::runtime::bytecode)), or load its bytecode if it came
/// compiled. Chunk names are full names, so errors read
/// `Workspace.Script:3: ...` as on Roblox.
fn compile(lua: &Lua, id: InstanceId, env: Table) -> mlua::Result<Function> {
    let (name, came_compiled) =
        with_world(lua, |w| (w.dom.full_name(id), w.bytecode.get(&id).cloned()));
    if came_compiled.as_ref().is_some_and(|c| c.core) {
        core_envs(lua)?.raw_set(env.clone(), true)?;
        sandbox::ordinary(lua, &env)?;
    }
    let covered = with_world(lua, |w| w.coverage.covers(&w.dom, id));
    let source = came_compiled.is_none().then(|| source_of(lua, id));
    let code = match (&came_compiled, &source) {
        (Some(compiled), _) => Some(compiled.code.clone()),
        (None, Some(source)) => {
            if covered {
                bytecode::of_covered(source, 1)
            } else {
                bytecode::of(source)
            }
        }
        (None, None) => None,
    };
    let name = format!("={name}");
    let func = match &code {
        Some(code) => bytecode::load(lua, code, &name, env),
        // It doesn't compile: the text reports why.
        None => {
            let mut compiler = bytecode::compiler();
            if covered {
                compiler = compiler.set_optimization_level(0).set_coverage_level(1);
            }
            lua.load(source.unwrap_or_default())
                .set_compiler(compiler)
                .set_name(name)
                .set_environment(env)
                .into_function()
        }
    }?;
    if covered && came_compiled.is_none() {
        with_world(lua, |w| w.coverage.track(id, func.clone()));
    }
    Ok(func)
}

/// The environments of scripts that came compiled: Roblox's own, which
/// run as [`Identity::Core`](super::instance::Identity) (weak keys).
fn core_envs(lua: &Lua) -> mlua::Result<Table> {
    lua.named_registry_value("rook.core_envs")
}

/// Whether the code running now is Roblox's own: the nearest frame of a
/// script's code (not Rook's own Luau, named `[rook] ...`, nor native
/// functions) belongs to a script that came compiled. Only asked when a
/// member needs more than the game identity, so stack walks stay off the
/// common paths.
pub fn caller_is_core(lua: &Lua) -> bool {
    let Ok(core) = core_envs(lua) else {
        return false;
    };
    for level in 0.. {
        let frame = lua.inspect_stack(level, |d| {
            let rook = d
                .source()
                .source
                .is_some_and(|s| s.trim_start_matches('=').starts_with("[rook]"));
            (!rook).then(|| d.function().environment()).flatten()
        });
        match frame {
            None => return false,
            Some(Some(env)) => return core.raw_get::<bool>(env).unwrap_or(false),
            Some(None) => {}
        }
    }
    false
}

/// Start a Script on a new thread. Compile errors go to the output.
/// Returns false if the script was already started or failed to compile.
pub fn run_script(lua: &Lua, id: InstanceId) -> bool {
    if with_world(lua, |w| w.started.contains_key(&id)) {
        return false;
    }
    let compiled = environment(lua, id).and_then(|env| Ok((compile(lua, id, env.clone())?, env)));
    let (func, env) = match compiled {
        Ok(f) => f,
        Err(e) => {
            with_world(lua, |w| {
                w.errors += 1;
                w.push_log(
                    MessageType::Error,
                    crate::runtime::ctx::lua_error_message(&e),
                );
            });
            return false;
        }
    };
    let _ = lua.set_memory_category(&memory_category(id));
    let thread = lua.create_thread(func);
    let _ = lua.set_memory_category("main");
    match thread {
        Ok(thread) => {
            with_world(lua, |w| {
                w.started.insert(id, env);
                w.ran.insert(id);
            });
            crate::runtime::threads::resume(lua, &thread, ());
            true
        }
        Err(_) => false,
    }
}

pub(crate) fn memory_category(id: InstanceId) -> String {
    let digits: String = format!("{id:?}")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!("script-{digits}")
}

/// Stop a running Script: its threads, delayed calls and connections never
/// run again, though code running right now carries on until it yields
/// (Confirmed, Studio recording 2026-10-17). Threads are matched to the
/// script by the environment its functions share, which also covers ones
/// the script made with `task.spawn` or `coroutine`. Returns false if the
/// script wasn't running.
pub(crate) fn stop_script(lua: &Lua, id: InstanceId) -> bool {
    let Some(env) = with_world(lua, |w| w.started.remove(&id)) else {
        return false;
    };
    let invoked = crate::api::methods::instances::bindables::registers_callback(lua, &env);
    let stopped = lua
        .named_registry_value::<Table>("rook.stopped_envs")
        .and_then(|t| t.raw_set(env, true));
    with_world(lua, |w| {
        w.scripts_stopped += 1;
        w.invoked_stopped |= invoked.unwrap_or(true);
        w.turn_outlives = true;
    });
    stopped.is_ok()
}

/// The running scripts `change` stops: ones it disabled, or moved (or
/// destroyed) out of anywhere they run. They stop at once, so handlers
/// already queued for them never run; a move between two places a script
/// runs keeps it running, and one that leaves and comes back in the same
/// frame starts afresh (Confirmed, Studio 2026-11-11).
pub(crate) fn stopped_by(w: &World, change: &Change) -> Vec<InstanceId> {
    if w.started.is_empty() {
        return Vec::new();
    }
    let running = |id: &&InstanceId| w.started.contains_key(*id);
    match change {
        Change::Reparented { subtree, .. } => subtree
            .iter()
            .filter(running)
            .filter(|id| !runs_here(&w.dom, **id, w.is_client))
            .copied()
            .collect(),
        Change::Property { id, property }
            if w.started.contains_key(id)
                && w.dom.database().property(*property).name == "Disabled"
                && w.dom.bool_property(*id, "Disabled") == Some(true) =>
        {
            vec![*id]
        }
        _ => Vec::new(),
    }
}

/// The scripts `change` makes runnable: ones it enabled, or moved to where
/// they run, children before their parent. One already chosen stays chosen,
/// so a handler that moves it doesn't start it twice (measured; engine test
/// `scripts_start_among_the_signals`).
pub(crate) fn started_by(w: &World, change: &Change) -> Vec<InstanceId> {
    if !w.runs_scripts {
        return Vec::new();
    }
    let runs = |id: InstanceId| {
        runs_here(&w.dom, id, w.is_client)
            && !w.started.contains_key(&id)
            && !w.starting.contains(&id)
    };
    match change {
        Change::Reparented {
            subtree_post_order, ..
        } => subtree_post_order
            .iter()
            .copied()
            .filter(|&id| runs(id))
            .collect(),
        Change::Property { id, property }
            if w.dom.database().property(*property).name == "Disabled" && runs(*id) =>
        {
            vec![*id]
        }
        _ => Vec::new(),
    }
}

/// Run a script [`started_by`] chose, which `World::starting` holds.
pub(crate) fn start_chosen(lua: &Lua, id: InstanceId) {
    if with_world(lua, |w| w.starting.remove(&id)) {
        run_script(lua, id);
    }
}

/// Whether a Script or LocalScript runs where it is now, enabled. It
/// starts the moment it gets somewhere it runs ([`started_by`]) and stops
/// the moment it leaves ([`stopped_by`]).
///
/// Server: legacy-context Scripts under Workspace or
/// ServerScriptService (Confirmed: creator-docs Script); Server-context
/// Scripts anywhere except ServerStorage and the Starter containers
/// (Inference).
///
/// Client: LocalScripts under the player's Backpack, character,
/// PlayerGui or PlayerScripts, or under ReplicatedFirst (Confirmed:
/// creator-docs LocalScript); Client-context Scripts anywhere the client
/// sees except the Starter containers (Inference).
pub(crate) fn runs_here(dom: &Dom, id: InstanceId, is_client: bool) -> bool {
    let class = dom.class_name(id);
    if !matches!(class, "Script" | "LocalScript") {
        return false;
    }
    if dom.bool_property(id, "Disabled") == Some(true) {
        return false;
    }
    let Some(top) = top_level(dom, id) else {
        return false;
    };
    let top_class = dom.class_name(top);
    if is_client {
        return client_runs_here(dom, id, class, top_class);
    }
    if class != "Script" {
        return false;
    }
    match run_context(dom, id) {
        Some(RunContext::Server) => !(is_starter(top_class) || top_class == "ServerStorage"),
        Some(RunContext::Client | RunContext::Plugin) => false,
        // A player's Backpack too: classic gear's server Scripts hear
        // their tool's first `Equipped` there (Inference, from gear
        // like the LinkedSword working on the first equip).
        Some(RunContext::Legacy) | None => {
            matches!(top_class, "Workspace" | "ServerScriptService")
                || dom.ancestors(id).any(|a| {
                    dom.class_name(a) == "Backpack"
                        && dom.parent(a).is_some_and(|p| dom.is_a(p, "Player"))
                })
        }
    }
}

fn client_runs_here(dom: &Dom, id: InstanceId, class: &str, top_class: &str) -> bool {
    if class == "LocalScript" {
        if top_class == "ReplicatedFirst" {
            return true;
        }
        let local_player = dom.local_player();
        let character = local_player.and_then(|p| dom.ref_property(p, "Character"));
        return dom.ancestors(id).any(|a| {
            Some(a) == character
                || (matches!(
                    dom.class_name(a),
                    "Backpack" | "PlayerGui" | "PlayerScripts"
                ) && dom.parent(a) == local_player)
        });
    }
    run_context(dom, id) == Some(RunContext::Client)
        && !(is_starter(top_class) || matches!(top_class, "ServerStorage" | "ServerScriptService"))
}

/// Containers whose contents are templates copied to players, so scripts
/// in them never run in place.
fn is_starter(class: &str) -> bool {
    matches!(class, "StarterGui" | "StarterPack" | "StarterPlayer")
}

/// The child of the DataModel that contains `id`.
fn top_level(dom: &Dom, id: InstanceId) -> Option<InstanceId> {
    let root = dom.root();
    let mut cur = id;
    loop {
        let parent = dom.parent(cur)?;
        if parent == root {
            return Some(cur);
        }
        cur = parent;
    }
}

fn run_context(dom: &Dom, id: InstanceId) -> Option<RunContext> {
    RunContext::from_u32(dom.enum_property(id, "RunContext")?)
}

/// Whether `env` is the environment of a stopped script.
pub(crate) fn is_stopped_env(lua: &Lua, env: Table) -> bool {
    lua.named_registry_value::<Table>("rook.stopped_envs")
        .and_then(|t| t.raw_get::<bool>(env))
        .unwrap_or(false)
}

/// Run a chunk of source as if it were a Script at `id` (used by tests and
/// the conformance runner).
pub fn run_source(
    lua: &Lua,
    chunk_name: &str,
    source: &str,
    script: Option<InstanceId>,
) -> mlua::Result<()> {
    let env = match script {
        Some(id) => environment(lua, id)?,
        None => fresh_environment(lua)?,
    };
    run_in(lua, chunk_name, source, env)
}

/// An environment that reads the shared globals and keeps its own writes.
/// It's marked `safeenv`, as Roblox's script sandbox is, so Luau calls
/// builtins (`math.floor`, `type`, `select`) and runs `pairs` loops on its
/// fast paths. `getfenv` and `setfenv` clear the mark (Luau's own rule),
/// so scripts that change environments get the general paths.
pub(crate) fn fresh_environment(lua: &Lua) -> mlua::Result<Table> {
    let env = lua.create_table()?;
    let mt = lua.create_table()?;
    mt.raw_set("__index", lua.globals())?;
    env.set_metatable(Some(mt))?;
    env.set_safeenv(true);
    sandbox::ordinary(lua, &env)?;
    Ok(env)
}

/// Run `source` in the environment kept under `name` across calls, so
/// globals one call sets the next one sees.
pub fn run_source_in(lua: &Lua, name: &str, chunk_name: &str, source: &str) -> mlua::Result<()> {
    let key = format!("rook.env.{name}");
    let env = match lua.named_registry_value::<Option<Table>>(&key)? {
        Some(env) => env,
        None => {
            let env = fresh_environment(lua)?;
            lua.set_named_registry_value(&key, &env)?;
            env
        }
    };
    run_in(lua, chunk_name, source, env)
}

fn run_in(lua: &Lua, chunk_name: &str, source: &str, env: Table) -> mlua::Result<()> {
    let f = lua
        .load(source)
        .set_name(format!("={chunk_name}"))
        .set_compiler(bytecode::compiler())
        .set_environment(env)
        .into_function()?;
    spawn(lua, f, ())?;
    Ok(())
}

// require

/// The script whose code called into the engine: the `script` global of the
/// nearest frame that isn't Rook's own Luau or a native function.
pub fn calling_script(lua: &Lua) -> Option<InstanceId> {
    for level in 0.. {
        let frame = lua.inspect_stack(level, |d| {
            let rook = d
                .source()
                .source
                .is_some_and(|s| s.trim_start_matches('=').starts_with("[rook]"));
            (!rook).then(|| d.function().environment()).flatten()
        })?;
        if let Some(env) = frame {
            let script = env.raw_get::<LuaValue>("script").ok()?;
            return match script {
                LuaValue::UserData(u) => u.borrow::<LuaInstance>().ok().map(|i| i.0),
                _ => None,
            };
        }
    }
    None
}

/// Resolve a require-by-string path against the calling script, by Luau's
/// rules as Roblox applies them to instances (measured in Studio 0.748):
/// `@self` starts at the script itself, `./` at its parent (its siblings)
/// and `../` at its grandparent; after the prefix, `..` goes one parent up,
/// empty and `.` components are skipped, and every other component names a
/// child.
/// Each failure is `error requiring "<path>": <why>`, with Studio's reasons.
fn require_path(lua: &Lua, path: &str) -> ApiResult<InstanceId> {
    let fail = |why: &str| ScriptError(format!("error requiring \"{path}\": {why}"));
    let script = calling_script(lua)
        .ok_or_else(|| ScriptError(format!("require(\"{path}\") must be called from a script")))?;
    let parent = |id: InstanceId| with_world(lua, |w| w.dom.parent(id));
    let context = || fail("could not get parent of requiring context");
    let (mut at, rest) = if let Some(rest) = path.strip_prefix("./") {
        (parent(script).ok_or_else(context)?, rest)
    } else if let Some(rest) = path.strip_prefix("../") {
        (parent(script).and_then(parent).ok_or_else(context)?, rest)
    } else if let Some(alias) = path.strip_prefix('@') {
        let (name, rest) = alias.split_once('/').unwrap_or((alias, ""));
        if name != "self" {
            return Err(fail(&format!("@{name} is not a valid alias")));
        }
        (script, rest)
    } else {
        return Err(fail(
            "require path must start with a valid prefix: ./, ../, or @",
        ));
    };
    for part in rest.split('/').filter(|p| !p.is_empty() && *p != ".") {
        at = if part == ".." {
            parent(at).ok_or_else(|| fail("could not get parent of component \"..\""))?
        } else {
            with_world(lua, |w| w.dom.find_first_child(at, part, false))
                .ok_or_else(|| fail(&format!("could not resolve child component \"{part}\"")))?
        };
    }
    Ok(at)
}

fn require(lua: &Lua, args: MultiValue) -> ApiResult<Outcome> {
    let a = Args::new(args, "require");
    let module = match a.get(0) {
        LuaValue::UserData(u) => u.borrow::<LuaInstance>().ok().map(|i| i.0),
        LuaValue::Integer(n) => {
            sandbox::check_call(lua, "require", Some("LoadUnownedAsset"))?;
            return super::methods::content::assets::require_asset(lua, *n as f64);
        }
        LuaValue::Number(n) => {
            sandbox::check_call(lua, "require", Some("LoadUnownedAsset"))?;
            return super::methods::content::assets::require_asset(lua, *n);
        }
        LuaValue::String(path) => {
            let path = path.to_string_lossy();
            let found = require_path(lua, &path)?;
            // Measured: `require("./")` reaches the script's parent Folder.
            if !with_world(lua, |w| w.dom.is_a(found, "ModuleScript")) {
                return Err(ScriptError(format!(
                    "Unable to require module from given path '{path}'"
                )));
            }
            Some(found)
        }
        _ => None,
    }
    .ok_or_else(|| ScriptError("Attempted to call require with invalid argument(s).".into()))?;
    if !with_world(lua, |w| w.dom.is_a(module, "ModuleScript")) {
        return Err(ScriptError(
            "Attempted to call require with invalid argument(s).".into(),
        ));
    }

    let cached = with_world(lua, |w| {
        w.modules
            .results
            .get(&module)
            .map(|k| lua.registry_value::<LuaValue>(k))
    });
    if let Some(v) = cached {
        return Outcome::ret(lua, v?);
    }
    if let Some(message) = with_world(lua, |w| w.modules.failed.get(&module).copied()) {
        return Err(ScriptError(message.into()));
    }
    // Another thread loading the module: wait for it (observed in Studio
    // 0.742: a second require while the body yielded got the same value).
    let thread = lua.current_thread();
    let loader = with_world(lua, |w| w.modules.loading.get(&module).cloned());
    if let Some(loader) = loader {
        if loader == thread {
            return Err(ScriptError(
                "Requested module was required recursively".into(),
            ));
        }
        with_world(lua, |w| {
            w.modules.waiting.entry(module).or_default().push(thread)
        });
        let wait: Function = lua.named_registry_value("rook.module_wait")?;
        return Ok(Outcome::Call(wait, MultiValue::new()));
    }
    let func = compile(lua, module, environment(lua, module)?).map_err(|e| {
        report_load_error(lua, module, crate::runtime::ctx::lua_error_message(&e));
        ScriptError(LOAD_FAILED.into())
    })?;
    with_world(lua, |w| {
        w.modules.loading.insert(module, thread);
        w.ran.insert(module);
    });
    let runner: Function = lua.named_registry_value("rook.module_runner")?;
    Ok(Outcome::Call(
        runner,
        MultiValue::from_vec(vec![
            LuaValue::UserData(push_instance(lua, module)?),
            LuaValue::Function(func),
        ]),
    ))
}

fn report_load_error(lua: &Lua, module: InstanceId, message: String) {
    with_world(lua, |w| {
        if !w.modules.quiet.contains(&module) {
            w.errors += 1;
            w.push_log(MessageType::Error, message);
        }
    });
}

fn release_waiting(w: &mut World, waiting: Vec<Thread>, ok: bool, result: &LuaValue) {
    for thread in waiting {
        w.scheduler.defer(Job::Resume {
            thread,
            args: vec![LuaValue::Boolean(ok), result.clone()],
            wait: WaitKind::None,
            epoch: None,
        });
    }
}

pub fn abandon_load(lua: &Lua, module: InstanceId, loader: &Thread) {
    with_world(lua, |w| {
        if w.modules.loading.get(&module) == Some(loader) {
            w.modules.loading.remove(&module);
            let waiting = w.modules.waiting.remove(&module).unwrap_or_default();
            release_waiting(w, waiting, false, &LuaValue::Nil);
        }
    });
}

const LOAD_FAILED: &str = "Requested module experienced an error while loading";
const NOT_ONE_VALUE: &str = "Module code did not return exactly one value";

pub fn install(lua: &Lua) -> mlua::Result<()> {
    sandbox::install(lua)?;
    // Stopped scripts' environments, and the script environment each thread
    // `task.*` made belongs to (see `threads::thread_for`). Weak, so entries go with
    // what they describe.
    for key in [
        "rook.stopped_envs",
        "rook.outliving_threads",
        "rook.thread_owners",
        "rook.core_envs",
        "rook.env_scripts",
    ] {
        let t = lua.create_table()?;
        let mt = lua.create_table()?;
        mt.raw_set("__mode", "k")?;
        t.set_metatable(Some(mt))?;
        lua.set_named_registry_value(key, t)?;
    }
    // Runs the module body from Lua, so modules may yield while loading.
    let finished = api_ret(lua, |lua, args| {
        let a = Args::new(args, "require");
        let module = a.instance(0)?;
        let ok = a.truthy(1);
        let value = a.get(2).clone();
        let not_one_value = a.truthy(3);
        let waiting = with_world(lua, |w| {
            w.modules.loading.remove(&module);
            w.modules.waiting.remove(&module).unwrap_or_default()
        });
        if ok {
            let key = lua.create_registry_value(value.clone())?;
            with_world(lua, |w| w.modules.results.insert(module, key));
        } else {
            let again = if not_one_value {
                NOT_ONE_VALUE
            } else {
                LOAD_FAILED
            };
            with_world(lua, |w| w.modules.failed.insert(module, again));
            let msg = crate::runtime::ctx::args::display_value(lua, &value);
            report_load_error(lua, module, msg);
        }
        // Waiters resume after this thread's require returns.
        let result = if ok { value } else { LuaValue::Nil };
        with_world(lua, |w| release_waiting(w, waiting, ok, &result));
        Ok(())
    })?;
    // Waits for a module another thread is loading: its value, or the
    // error the loading require raised.
    let wait_native = api_fn(lua, |_, _| Ok(Outcome::Yield))?;
    let wait: Function = lua
        .load(
            r##"
            local wait, error = ...
            return function()
                local ok, value = wait()
                if not ok then
                    error("Requested module experienced an error while loading", 0)
                end
                return value
            end
            "##,
        )
        .set_name("=[rook] require")
        .call((wait_native, lua.globals().get::<Function>("error")?))?;
    lua.set_named_registry_value("rook.module_wait", wait)?;
    let runner: Function = lua
        .load(
            r##"
            local finished, pcall, select, error = ...
            local function check(module, ok, ...)
                if not ok then
                    finished(module, false, (...))
                    error("Requested module experienced an error while loading", 0)
                end
                if select("#", ...) ~= 1 then
                    finished(module, false, "Module code did not return exactly one value", true)
                    error("Module code did not return exactly one value", 0)
                end
                local value = ...
                finished(module, true, value)
                return value
            end
            return function(module, body)
                return check(module, pcall(body))
            end
            "##,
        )
        .set_name("=[rook] require")
        .call((
            finished,
            lua.globals().get::<Function>("pcall")?,
            lua.globals().get::<Function>("select")?,
            lua.globals().get::<Function>("error")?,
        ))?;
    lua.set_named_registry_value("rook.module_runner", runner)?;
    lua.globals().set("require", api_fn(lua, require)?)?;
    Ok(())
}
