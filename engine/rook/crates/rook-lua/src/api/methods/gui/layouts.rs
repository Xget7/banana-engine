//! UIGridStyleLayout's deprecated `ApplyLayout` and `SetCustomSortFunction`
//! (docs/behavior/gui/layout.md#ui-layouts). `SortOrder.Custom` is sorted
//! by the script's function over the visible GUI children, stored in the
//! GUI as a custom order before layout.

use mlua::{Function, Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_gui::CustomSortInput;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::api::instance::{LuaInstance, push_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::threads::dispatch;
use crate::runtime::world::World;

#[derive(Debug)]
struct LayoutSort {
    function: Option<Function>,
    /// The input the stored order was computed from.
    applied: Option<CustomSortInput>,
    /// Recompute even if the input matches: a new function or ApplyLayout.
    force: bool,
}

/// Per layout: the script's sort function and the input last sorted.
#[derive(Debug, Default)]
pub(crate) struct LayoutSorts {
    layouts: FxHashMap<InstanceId, LayoutSort>,
    /// A script's sort function is running; reads it makes must not sort
    /// again.
    busy: bool,
}

impl LayoutSorts {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.layouts.remove(&id);
    }
}

/// Install the Luau helper that runs a sort function with table.sort and
/// reports failure (an erroring or inconsistent comparator) as nil.
pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let table: Table = lua.globals().get("table")?;
    let sort: Function = table.get("sort")?;
    let pcall: Function = lua.globals().get("pcall")?;
    let helper: Function = lua
        .load(
            r#"
            local sort, pcall = ...
            return function(children, compare)
                local cache = {}
                local function cmp(a, b)
                    local row = cache[a]
                    if not row then
                        row = {}
                        cache[a] = row
                    end
                    local value = row[b]
                    if value == nil then
                        value = compare(a, b) and true or false
                        row[b] = value
                    end
                    return value
                end
                local sorted = pcall(sort, children, cmp)
                if not sorted then return nil end
                local ok, ordered = pcall(function()
                    local n = #children
                    for i = 1, n do
                        if cmp(children[i], children[i]) then return false end
                        for j = i + 1, n do
                            if cmp(children[j], children[i]) then return false end
                        end
                    end
                    for i = 1, n do
                        for j = 1, n do
                            if cmp(children[i], children[j]) then
                                for k = 1, n do
                                    if cmp(children[j], children[k]) and not cmp(children[i], children[k]) then
                                        return false
                                    end
                                end
                            end
                        end
                    end
                    return true
                end)
                if not ok or not ordered then return nil end
                return children
            end
            "#,
        )
        .set_name("=[rook] custom sort")
        .call((sort, pcall))?;
    lua.set_named_registry_value("rook.custom_sort", helper)
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("UIGridStyleLayout", "ApplyLayout") => apply_layout,
        ("UIGridStyleLayout", "SetCustomSortFunction") => set_custom_sort_function,
        _ => return None,
    })
}

fn sorts_custom(w: &World, layout: InstanceId) -> bool {
    w.dom.enum_item_property(layout, "SortOrder") == Some("Custom")
}

fn empty_sort_function() -> ScriptError {
    ScriptError("Empty sort function".into())
}

fn set_custom_sort_function(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let function = match a.get(0) {
        LuaValue::Nil => None,
        LuaValue::Function(f) => Some(f.clone()),
        _ => return Err(a.wrong(0, "function")),
    };
    with_world(lua, |w| match function {
        Some(function) => {
            let state = w.layout_sorts.layouts.entry(this).or_insert(LayoutSort {
                function: None,
                applied: None,
                force: false,
            });
            state.function = Some(function);
            state.force = true;
            Ok(())
        }
        None if sorts_custom(w, this) => {
            let state = w.layout_sorts.layouts.get_mut(&this);
            match state.and_then(|state| state.function.take()) {
                Some(_) => Err(empty_sort_function()),
                None => Ok(()),
            }
        }
        None => {
            w.layout_sorts.layouts.remove(&this);
            w.gui.set_custom_order(this, None);
            Ok(())
        }
    })?;
    Outcome::ret(lua, ())
}

fn apply_layout(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.layout_sorts.busy) {
        return Outcome::ret(lua, ());
    }
    let empty = with_world(lua, |w| {
        let function = (w.layout_sorts.layouts.get(&this)).and_then(|s| s.function.as_ref());
        function.is_none() && sorts_custom(w, this)
    });
    if empty {
        return Err(empty_sort_function());
    }
    refresh(lua, Some(this), true);
    let start = with_world(lua, |w| {
        let start = w.dom.journal().end();
        w.gui.relayout(this);
        w.gui.sync_for(&mut w.dom, this);
        start
    });
    dispatch(lua, start);
    Outcome::ret(lua, ())
}

/// Recompute custom orders that changed since last sorted, calling each
/// script's sort function with its visible GUI children; `Some(layout)`
/// with `force` sorts just that layout even if its input is unchanged
/// (`ApplyLayout` after the function's captured state changed).
pub(crate) fn refresh(lua: &Lua, only: Option<InstanceId>, force: bool) {
    if with_world(lua, |w| w.layout_sorts.busy) {
        return;
    }
    let ids: Vec<InstanceId> = with_world(lua, |w| match only {
        Some(id) => (w.layout_sorts.layouts.contains_key(&id))
            .then_some(vec![id])
            .unwrap_or_default(),
        None => w.layout_sorts.layouts.keys().copied().collect(),
    });
    if ids.is_empty() {
        return;
    }
    with_world(lua, |w| w.layout_sorts.busy = true);
    for id in ids {
        let Some((input, function, needs)) = with_world(lua, |w| {
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) {
                return None;
            }
            let state = w.layout_sorts.layouts.get(&id)?;
            let input = w.gui.custom_sort_input(&w.dom, id);
            let forced = state.force || (force && only == Some(id));
            let needs = forced || state.applied.as_ref() != Some(&input);
            Some((input, state.function.clone(), needs))
        }) else {
            continue;
        };
        if !needs || (function.is_none() && input.order == Some("Custom")) {
            continue;
        }
        let order = compute_order(lua, &input, function.as_ref());
        with_world(lua, |w| {
            w.gui.set_custom_order(id, order);
            if let Some(state) = w.layout_sorts.layouts.get_mut(&id) {
                state.applied = Some(input);
                state.force = false;
            }
        });
    }
    with_world(lua, |w| w.layout_sorts.busy = false);
}

fn compute_order(
    lua: &Lua,
    input: &CustomSortInput,
    function: Option<&Function>,
) -> Option<Vec<InstanceId>> {
    if input.order != Some("Custom") {
        return None;
    }
    let function = function?;
    match try_sort(lua, input, function) {
        Ok(Some(ids)) => Some(ids),
        // A deterministic sort failure (erroring or inconsistent function)
        // falls back to Name order.
        _ => Some(name_order(input)),
    }
}

fn try_sort(
    lua: &Lua,
    input: &CustomSortInput,
    function: &Function,
) -> mlua::Result<Option<Vec<InstanceId>>> {
    let children = lua.create_table_with_capacity(input.children.len(), 0)?;
    for (index, child) in input.children.iter().enumerate() {
        children.raw_set(index + 1, push_instance(lua, child.id)?)?;
    }
    let helper: Function = lua.named_registry_value("rook.custom_sort")?;
    let sorted: Option<Table> = helper.call((children, function.clone()))?;
    let Some(sorted) = sorted else {
        return Ok(None);
    };
    let expected: rustc_hash::FxHashSet<InstanceId> =
        input.children.iter().map(|child| child.id).collect();
    let mut ids = Vec::with_capacity(input.children.len());
    for value in sorted.sequence_values::<mlua::AnyUserData>() {
        let id = value?.borrow::<LuaInstance>()?.0;
        if !expected.contains(&id) || ids.contains(&id) {
            return Ok(None);
        }
        ids.push(id);
    }
    if ids.len() != expected.len() {
        return Ok(None);
    }
    Ok(Some(ids))
}

fn name_order(input: &CustomSortInput) -> Vec<InstanceId> {
    let mut children: Vec<_> = input.children.iter().collect();
    children.sort_by(|a, b| a.name.cmp(&b.name));
    children.into_iter().map(|child| child.id).collect()
}
