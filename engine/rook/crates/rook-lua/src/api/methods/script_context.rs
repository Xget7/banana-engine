//! ScriptContext coverage (`EnableCoverage`, `GetCoverageStats`).
//! Both members require the PluginOrOpenCloud capability (Creator Hub
//! ScriptContext page; version 751 docs), which Rook grants to the command
//! bar environment and compiled Roblox code, the same stand-ins its other
//! Plugin-capability methods use. Tracked scripts are compiled at Luau
//! statement coverage level 1 so `Function::coverage` supplies the per-line
//! and per-function hits without a per-instruction hook.

use mlua::{Function, Lua, MultiValue, Table};
use rook_dom::{Dom, InstanceId};
use rustc_hash::FxHashMap;

use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

const CAPABILITY: &str = "PluginOrOpenCloud";

#[derive(Debug, Default)]
pub(crate) struct Coverage {
    pub(crate) enabled: bool,
    pub(crate) roots: Vec<InstanceId>,
    pub(crate) functions: FxHashMap<InstanceId, Function>,
}

impl Coverage {
    /// Whether `id`'s compiled code should record coverage: it is under
    /// any coverage root (the root itself when it is a script included).
    pub(crate) fn covers(&self, dom: &Dom, id: InstanceId) -> bool {
        !self.roots.is_empty()
            && self
                .roots
                .iter()
                .any(|&root| root == id || dom.is_ancestor_of(root, id))
    }

    pub(crate) fn track(&mut self, id: InstanceId, function: Function) {
        self.functions.insert(id, function);
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.roots.retain(|&root| root != id);
        self.functions.remove(&id);
    }
}

/// The command bar or compiled Roblox code holds the PluginOrOpenCloud
/// capability in Rook; ordinary gameplay scripts do not.
pub(crate) fn may_use_capability(lua: &Lua) -> bool {
    if crate::api::scripts::caller_is_core(lua) {
        return true;
    }
    let Ok(Some(bar)) = lua.named_registry_value::<Option<Table>>("rook.env.CommandBar") else {
        return false;
    };
    let bar = bar.to_pointer();
    for level in 0.. {
        let env = lua.inspect_stack(level, |d| {
            let rook = d
                .source()
                .source
                .is_some_and(|s| s.trim_start_matches('=').starts_with("[rook]"));
            (!rook).then(|| d.function().environment()).flatten()
        });
        match env {
            None => return false,
            Some(Some(env)) => return env.to_pointer() == bar,
            Some(None) => {}
        }
    }
    false
}

pub(crate) fn require_capability(lua: &Lua, method: &str) -> ApiResult<()> {
    if may_use_capability(lua) {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "The current thread cannot call '{method}' (lacking capability {CAPABILITY})"
        )))
    }
}

fn enable_coverage(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "EnableCoverage")?;
    let instance = a.instance(0)?;
    with_world(lua, |w| {
        w.coverage.enabled = true;
        if !w.coverage.roots.contains(&instance) {
            w.coverage.roots.push(instance);
        }
    });
    Outcome::ret(lua, ())
}

fn script_descendants(w: &World) -> Vec<InstanceId> {
    let mut seen = rustc_hash::FxHashSet::default();
    let mut scripts = Vec::new();
    for &root in &w.coverage.roots {
        if w.dom.get(root).is_none() || w.dom.is_destroyed(root) {
            continue;
        }
        let mut candidates = vec![root];
        candidates.extend(w.dom.descendants(root));
        for id in candidates {
            if w.dom.is_destroyed(id) {
                continue;
            }
            if matches!(
                w.dom.class_name(id),
                "Script" | "LocalScript" | "ModuleScript" | "CoreScript"
            ) && seen.insert(id)
            {
                scripts.push(id);
            }
        }
    }
    scripts
}

/// Build the two tables `GetHits` returns: line hit counts and named
/// function records. Coverage recorded as 0 (never executed) is reported
/// as -1, as the Creator Hub page specifies.
fn hits_tables(
    lua: &Lua,
    function: Option<Function>,
    source_lines: usize,
) -> mlua::Result<(Table, Table)> {
    let mut infos = Vec::new();
    if let Some(function) = function {
        function.coverage(|info| infos.push(info));
    }
    let max_line = infos
        .iter()
        .map(|info| info.hits.len().saturating_sub(1))
        .max()
        .unwrap_or(0);
    let total = source_lines.max(max_line);
    let mut line_hits = vec![-1i32; total + 1];
    let mut records = Vec::new();
    for info in &infos {
        for (line, &hits) in info.hits.iter().enumerate() {
            if line >= line_hits.len() {
                continue;
            }
            if hits > 0 && hits > line_hits[line] {
                line_hits[line] = hits;
            }
        }
        if info.depth > 0 {
            let hits = info
                .hits
                .iter()
                .copied()
                .filter(|&h| h > 0)
                .max()
                .unwrap_or(0);
            records.push((
                info.function.clone().unwrap_or_default(),
                info.line_defined.max(0),
                hits,
            ));
        }
    }
    let lines = lua.create_table_with_capacity(total, 0)?;
    for (line, hits) in line_hits.iter().enumerate().skip(1) {
        lines.raw_set(line, *hits)?;
    }
    let functions = lua.create_table_with_capacity(records.len(), 0)?;
    for (i, (name, line, hits)) in records.into_iter().enumerate() {
        let entry = lua.create_table_with_capacity(0, 3)?;
        entry.set("Name", name)?;
        entry.set("Line", line)?;
        entry.set("Hits", hits)?;
        functions.raw_set(i + 1, entry)?;
    }
    Ok((lines, functions))
}

fn get_coverage_stats(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "GetCoverageStats")?;
    let enabled = with_world(lua, |w| w.coverage.enabled);
    if !enabled {
        return Err(ScriptError("Coverage collection is not enabled".into()));
    }
    let stats = lua.create_table()?;
    let scripts = with_world(lua, |w| script_descendants(w));
    for (i, id) in scripts.into_iter().enumerate() {
        let (function, source_lines) = with_world(lua, |w| {
            let source = w.dom.string_property(id, "Source").unwrap_or_default();
            (
                w.coverage.functions.get(&id).cloned(),
                source.lines().count(),
            )
        });
        let entry = lua.create_table()?;
        entry.set("Script", push_instance(lua, id)?)?;
        entry.set(
            "GetHits",
            lua.create_function(move |lua, _: MultiValue| {
                hits_tables(lua, function.clone(), source_lines)
            })?,
        )?;
        stats.raw_set(i + 1, entry)?;
    }
    Outcome::ret(lua, stats)
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ScriptContext", "EnableCoverage") => enable_coverage,
        ("ScriptContext", "GetCoverageStats") => get_coverage_stats,
        _ => return None,
    })
}
