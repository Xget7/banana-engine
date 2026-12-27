//! Moving and destroying instances the way Roblox does for scripts: each
//! step's signals fire before the next step, so handlers see the tree as
//! it is then (conformance case `signals/destroy_order`). A dying meteor's
//! `DescendantRemoving` handler, say, still finds its emitters in place.

use mlua::Lua;
use rook_dom::{DomError, InstanceId};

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
pub fn set_parent(lua: &Lua, id: InstanceId, parent: Option<InstanceId>) -> Result<(), DomError> {
    if !with_world(lua, |w| w.dom.check_parent(id, parent))? {
        return Ok(());
    }
    let moving = (crate::runtime::area::current().moving)(lua, id, parent);
    announce(lua, id, parent);
    step(lua, |dom| dom.move_announced(id, parent))?;
    if let Some(weld) = moving.weld {
        destroy(lua, weld)?;
    }
    step(lua, |dom| {
        (crate::runtime::area::current().moved_dom)(dom, id)
    })?;
    (crate::runtime::area::current().moved)(lua, id, moving.after)?;
    Ok(())
}

/// `Instance:Destroy()`: the Parent locks and `Destroying` fires, the
/// instance leaves its parent, then the children it had at the start are
/// destroyed, even one a handler moved elsewhere meanwhile.
pub fn destroy(lua: &Lua, id: InstanceId) -> Result<(), DomError> {
    if let Some(weld) = (crate::runtime::area::current().destroying)(lua, id) {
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
    walk(lua, id, &leaving, |_| true);
}

fn walk(
    lua: &Lua,
    id: InstanceId,
    leaving: &[InstanceId],
    still: impl Fn(&rook_dom::Dom) -> bool,
) -> Vec<InstanceId> {
    let mut told = Vec::new();
    let mut pending = vec![id];
    while let Some(d) = pending.pop() {
        let inside = with_world(lua, |w| {
            still(&w.dom) && (d == id || w.dom.is_ancestor_of(id, d))
        });
        if !inside {
            continue;
        }
        told.push(d);
        step(lua, |dom| dom.note_removing(leaving.to_vec(), d));
        with_world(lua, |w| pending.extend(w.dom.children(d).iter().rev()));
    }
    told
}

pub fn hears_removing(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom.leaving_ancestors(id, None).iter().any(|&a| {
            w.signals
                .has_connections(&SignalKey::event(a, "DescendantRemoving"))
        })
    })
}

pub fn announce_hidden(lua: &Lua, id: InstanceId) -> (Vec<InstanceId>, Vec<InstanceId>) {
    let (leaving, parent) = with_world(lua, |w| {
        (w.dom.leaving_ancestors(id, None), w.dom.parent(id))
    });
    let told = walk(lua, id, &leaving, |dom| {
        !dom.is_destroyed(id) && dom.parent(id) == parent
    });
    (leaving, told)
}
