//! Moving and destroying instances the way Roblox does for scripts: each
//! step's signals fire before the next step, so handlers see the tree as
//! it is then (conformance case `signals/destroy_order`). A dying meteor's
//! `DescendantRemoving` handler, say, still finds its emitters in place.

use mlua::Lua;
use rook_dom::{DomError, InstanceId};

use crate::api::methods::characters;
use crate::api::methods::characters::movement;
use crate::api::methods::{prompts, tools};
use crate::runtime::ctx::with_world;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::dispatch;

/// Run `f` on the world and fire the signals it recorded.
fn step<R>(lua: &Lua, f: impl FnOnce(&mut rook_dom::Dom) -> R) -> R {
    let start = with_world(lua, |w| w.dom.journal().end());
    let result = with_world(lua, |w| f(&mut w.dom));
    dispatch(lua, start);
    result
}

/// Set `id`'s Parent: `DescendantRemoving` before the move, the rest after.
/// A Tool lets go of its grip before and takes one after
/// (`methods::tools`).
pub(crate) fn set_parent(
    lua: &Lua,
    id: InstanceId,
    parent: Option<InstanceId>,
) -> Result<(), DomError> {
    if !with_world(lua, |w| w.dom.check_parent(id, parent))? {
        return Ok(());
    }
    tools::lose_handle(lua, id, parent);
    let tool = tools::before(lua, id, parent);
    let humanoid = with_world(lua, |w| movement::entering_workspace(&w.dom, id));
    let holding = with_world(lua, |w| {
        (!w.is_client)
            .then(|| characters::head_weld(&w.dom, id))
            .flatten()
    });
    announce(lua, id, parent);
    step(lua, |dom| dom.move_announced(id, parent))?;
    if let Some(weld) = holding {
        destroy(lua, weld)?;
    }
    step(lua, |dom| {
        if dom.class_name(id) == "BodyColors" {
            characters::paint_body_colors(dom, id)?;
        }
        characters::weld_loose_accessories(dom, id)
    })?;
    if let Some(humanoid) = humanoid {
        let start = with_world(lua, |w| w.dom.journal().end());
        movement::entered_workspace(lua, humanoid)?;
        dispatch(lua, start);
    }
    if let Some(leaving) = tool {
        tools::after(lua, id, leaving);
    }
    prompts::leaving(lua, id, false);
    Ok(())
}

/// `Instance:Destroy()`: the Parent locks and `Destroying` fires, the
/// instance leaves its parent, then the children it had at the start are
/// destroyed, even one a handler moved elsewhere meanwhile.
pub(crate) fn destroy(lua: &Lua, id: InstanceId) -> Result<(), DomError> {
    prompts::leaving(lua, id, true);
    tools::lose_handle(lua, id, None);
    if let Some(weld) = with_world(lua, |w| {
        (!w.is_client)
            .then(|| characters::head_weld(&w.dom, id))
            .flatten()
    }) {
        destroy(lua, weld)?;
    }
    let Some(children) = step(lua, |dom| dom.begin_destroy(id))? else {
        return Ok(());
    };
    announce(lua, id, None);
    step(lua, |dom| dom.detach_destroyed(id));
    for child in children {
        destroy(lua, child)?;
    }
    step(lua, |dom| dom.end_destroy(id));
    Ok(())
}

/// Fire `DescendantRemoving` for `id` and its descendants on the ancestors
/// they'll leave for `parent`, in pre-order. Each one's children are taken
/// after its handlers ran, so a child they moved out isn't announced.
fn announce(lua: &Lua, id: InstanceId, parent: Option<InstanceId>) {
    let leaving = with_world(lua, |w| w.dom.leaving_ancestors(id, parent));
    // With no handler on any of them, nothing runs during the walk to
    // connect one, so none of its firings would reach a handler.
    let heard = with_world(lua, |w| {
        leaving.iter().any(|&a| {
            w.signals
                .has_connections(&SignalKey::event(a, "DescendantRemoving"))
        })
    });
    if !heard {
        return;
    }
    let mut pending = vec![id];
    while let Some(d) = pending.pop() {
        let inside = with_world(lua, |w| d == id || w.dom.is_ancestor_of(id, d));
        if !inside {
            continue;
        }
        step(lua, |dom| dom.note_removing(leaving.clone(), d));
        with_world(lua, |w| pending.extend(w.dom.children(d).iter().rev()));
    }
}
