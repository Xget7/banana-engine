//! UIGridStyleLayout's deprecated `ApplyLayout` and `SetCustomSortFunction`
//! (docs/behavior/gui/layout.md#ui-layouts). `SortOrder.Custom` is sorted
//! by the script's function over the visible GUI children, stored in the
//! GUI as a custom order before layout.

use crate::interface_area::INTERFACE;
use mlua::{Function, Lua, Table, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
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
    /// A GUI child was parented here since the last sort.
    added: bool,
    /// Sort though no child was added: a function not yet called.
    force: bool,
    kept: Vec<InstanceId>,
}

/// Per layout: the script's sort function and what calls it again.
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

    pub(crate) fn note_change(&mut self, dom: &Dom, change: &Change) {
        if self.layouts.is_empty() {
            return;
        }
        let Change::Reparented {
            id,
            new_ancestors,
            subtree,
            ..
        } = change
        else {
            return;
        };
        let is_gui = |&id: &InstanceId| dom.is_a(id, "GuiObject");
        let is_folder = |id: InstanceId| dom.class_name(id) == "Folder";
        let brings = is_gui(id) || is_folder(*id) && subtree.iter().any(is_gui);
        let holder = new_ancestors.iter().copied().find(|&a| !is_folder(a));
        for (&layout, state) in &mut self.layouts {
            let gains = if layout == *id {
                holder.is_some()
            } else {
                brings && holder.is_some() && holder == dom.parent(layout)
            };
            state.added |= gains
                && state.function.is_some()
                && dom.enum_item_property(layout, "SortOrder") == Some("Custom");
        }
    }
}

/// Install the Luau helper that sorts as Studio does: a bottom-up merge of
/// neighbouring runs, asking whether the later item goes first (measured
/// with comparators that are not consistent). It returns nil and the text of
/// an error the comparator raised.
pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let pcall: Function = lua.globals().get("pcall")?;
    let tostring: Function = lua.globals().get("tostring")?;
    let helper: Function = lua
        .load(
            r#"
            local pcall, tostring = ...
            return function(children, compare)
                local ok, sorted = pcall(function()
                    local runs = {}
                    for i = 1, #children do runs[i] = { children[i] } end
                    while #runs > 1 do
                        local merged = {}
                        for r = 1, #runs, 2 do
                            local left, right = runs[r], runs[r + 1] or {}
                            local out, i, j = {}, 1, 1
                            while i <= #left and j <= #right do
                                if compare(right[j], left[i]) then
                                    out[#out + 1] = right[j]
                                    j += 1
                                else
                                    out[#out + 1] = left[i]
                                    i += 1
                                end
                            end
                            table.move(left, i, #left, #out + 1, out)
                            table.move(right, j, #right, #out + 1, out)
                            merged[#merged + 1] = out
                        end
                        runs = merged
                    end
                    return runs[1] or {}
                end)
                if not ok then return nil, tostring(sorted) end
                return sorted
            end
            "#,
        )
        .set_name("=[rook] custom sort")
        .call((pcall, tostring))?;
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
    let clears = function.is_none();
    let (cleared, custom) = with_world(lua, |w| {
        let custom = sorts_custom(w, this);
        let state = w.area[INTERFACE]
            .layout_sorts
            .layouts
            .entry(this)
            .or_insert(LayoutSort {
                function: None,
                added: false,
                force: false,
                kept: Vec::new(),
            });
        state.added = false;
        state.force = custom && !clears;
        let before = std::mem::replace(&mut state.function, function);
        (clears && before.is_some(), custom)
    });
    if !custom {
        return Outcome::ret(lua, ());
    }
    if cleared {
        return Err(empty_sort_function());
    }
    sort_now(lua, this)?;
    Outcome::ret(lua, ())
}

fn sort_now(lua: &Lua, layout: InstanceId) -> ApiResult<()> {
    match refresh(lua, Some(layout), true) {
        Some(failure) => Err(ScriptError(format!(
            "Custom sort callback generated an error: {failure}"
        ))),
        None => Ok(()),
    }
}

fn apply_layout(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if with_world(lua, |w| w.area[INTERFACE].layout_sorts.busy) {
        return Outcome::ret(lua, ());
    }
    let empty = with_world(lua, |w| {
        let function =
            (w.area[INTERFACE].layout_sorts.layouts.get(&this)).and_then(|s| s.function.as_ref());
        function.is_none() && sorts_custom(w, this)
    });
    if empty {
        return Err(empty_sort_function());
    }
    let sorted = sort_now(lua, this);
    let start = with_world(lua, |w| {
        let start = w.dom.journal().end();
        w.gui.relayout(this);
        w.gui.sync_for(&mut w.dom, this);
        start
    });
    dispatch(lua, start);
    sorted?;
    Outcome::ret(lua, ())
}

/// Sort the custom orders a child was added to, calling each script's sort
/// function with the visible GUI children; `Some(layout)` with `force`
/// sorts just that layout anyway (`ApplyLayout`). Measured: switching
/// SortOrder to Custom or changing, hiding or removing a child calls
/// nothing. Returns the text of an error a sort function raised.
pub(crate) fn refresh(lua: &Lua, only: Option<InstanceId>, force: bool) -> Option<String> {
    if with_world(lua, |w| w.area[INTERFACE].layout_sorts.busy) {
        return None;
    }
    let ids: Vec<InstanceId> = with_world(lua, |w| match only {
        Some(id) => (w.area[INTERFACE].layout_sorts.layouts.contains_key(&id))
            .then_some(vec![id])
            .unwrap_or_default(),
        None => w.area[INTERFACE]
            .layout_sorts
            .layouts
            .keys()
            .copied()
            .collect(),
    });
    if ids.is_empty() {
        return None;
    }
    let mut failure = None;
    with_world(lua, |w| w.area[INTERFACE].layout_sorts.busy = true);
    for id in ids {
        let Some((input, function, needs)) = with_world(lua, |w| {
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) {
                return None;
            }
            let input = w.gui.custom_sort_input(&w.dom, id);
            let state = w.area[INTERFACE].layout_sorts.layouts.get_mut(&id)?;
            let added = std::mem::take(&mut state.added);
            let function = state.function.clone()?;
            if input.order != Some("Custom") {
                return None;
            }
            let needs = added || state.force || (force && only == Some(id));
            Some((input, function, needs))
        }) else {
            continue;
        };
        if !needs {
            continue;
        }
        let order = match try_sort(lua, &input, &function) {
            Ok(Ok(ids)) => ids,
            Ok(Err(message)) => {
                failure = Some(message);
                kept_order(lua, id, &input)
            }
            Err(_) => name_order(&input),
        };
        let order_kept = order.clone();
        with_world(lua, |w| {
            w.gui.set_custom_order(id, Some(order));
            if let Some(state) = w.area[INTERFACE].layout_sorts.layouts.get_mut(&id) {
                state.kept = order_kept;
                state.force = false;
            }
        });
    }
    with_world(lua, |w| w.area[INTERFACE].layout_sorts.busy = false);
    failure
}

/// The sorted children, or the text of an error the function raised.
fn try_sort(
    lua: &Lua,
    input: &CustomSortInput,
    function: &Function,
) -> mlua::Result<Result<Vec<InstanceId>, String>> {
    let children = lua.create_table_with_capacity(input.children.len(), 0)?;
    for (index, child) in input.children.iter().enumerate() {
        children.raw_set(index + 1, push_instance(lua, child.id)?)?;
    }
    let helper: Function = lua.named_registry_value("rook.custom_sort")?;
    let (sorted, failure): (Option<Table>, Option<String>) =
        helper.call((children, function.clone()))?;
    let Some(sorted) = sorted else {
        return Ok(Err(failure.unwrap_or_default()));
    };
    let ids = sorted
        .sequence_values::<mlua::AnyUserData>()
        .map(|value| Ok(value?.borrow::<LuaInstance>()?.0))
        .collect::<mlua::Result<_>>()?;
    Ok(Ok(ids))
}

fn kept_order(lua: &Lua, layout: InstanceId, input: &CustomSortInput) -> Vec<InstanceId> {
    let mut order = with_world(lua, |w| {
        w.area[INTERFACE]
            .layout_sorts
            .layouts
            .get(&layout)
            .map(|state| state.kept.clone())
            .unwrap_or_default()
    });
    order.retain(|&id| input.children.iter().any(|child| child.id == id));
    for id in name_order(input) {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

fn name_order(input: &CustomSortInput) -> Vec<InstanceId> {
    let mut children: Vec<_> = input.children.iter().collect();
    children.sort_by(|a, b| a.name.cmp(&b.name));
    children.into_iter().map(|child| child.id).collect()
}
