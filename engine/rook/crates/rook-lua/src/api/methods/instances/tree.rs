use super::internal_services;
use mlua::Lua;
use rook_dom::{DomError, InstanceId};

use crate::api::instance::{Member, check_property_capability, check_read_security, find_member};
use crate::api::methods::{RawMethod, mutate, ret_instance, ret_instances};
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::removal;
use crate::runtime::signal::SignalKind;
use crate::runtime::world::World;

#[derive(Clone, Copy)]
pub(crate) enum Found {
    Bool(bool),
    Instance(Option<InstanceId>),
}

/// The DOM work of a method with a fast form: the instance, its string
/// argument and the truthiness of the one after.
pub(crate) type Core = fn(&World, InstanceId, &str, bool) -> Found;

/// Methods scripts call so often (a small place walks whole maps with them several
/// times a second) that they also have a fast form, which takes the
/// instance's key and the string argument (when `takes_string`) instead of
/// going through the general shim. Both forms run the same [`Core`]; the
/// general one still handles everything unusual (wrong argument types,
/// calls with `.`).
pub(crate) fn fast(owner: &str, name: &str) -> Option<(Core, bool)> {
    Some(match (owner, name) {
        ("Object", "IsA") => (is_a_core, true),
        ("Instance", "FindFirstChild") => (find_first_child_core, true),
        _ => return None,
    })
}

/// Methods whose fast form keeps the array it filled per instance and
/// hands out copies until the children change (`kept_children`): walks
/// call `GetChildren` on the same parents every frame, and filling an
/// array costs far more than copying one.
pub(crate) fn keeps_children(owner: &str, name: &str) -> bool {
    matches!((owner, name), ("Instance", "GetChildren" | "children"))
}

fn ret_found(lua: &Lua, found: Found) -> ApiResult<Outcome> {
    match found {
        Found::Bool(b) => Outcome::ret(lua, b),
        Found::Instance(id) => ret_instance(lua, id),
    }
}

fn is_a_core(w: &World, this: InstanceId, class: &str, _: bool) -> Found {
    Found::Bool(w.dom.is_a(this, class))
}

pub(super) fn is_a(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    ret_found(lua, with_world(lua, |w| is_a_core(w, this, &class, false)))
}

pub(super) fn property_changed_signal(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = super::attributes::name_argument(a, 0)?;
    let (member, identity) = find_member(lua, this, &name, false);
    if let Some(Member::Untyped {
        read_only: true, ..
    }) = member
        && let Some(fixed) = rook_reflection::UNTYPED_PROPERTIES
            .iter()
            .find(|p| p.read_only && p.name == name)
    {
        return Outcome::ret(
            lua,
            LSignal {
                instance: this,
                kind: SignalKind::Event(fixed.name),
            },
        );
    }
    let Some(Member::Property(property)) = member else {
        let hidden = with_world(lua, |w| {
            w.dom.get(this).is_some_and(|i| {
                rook_reflection::database()
                    .find_property(i.class, &name)
                    .is_some()
            })
        });
        let kind = if hidden {
            "a scriptable property"
        } else {
            "a valid property name"
        };
        return Err(ScriptError(format!("{name} is not {kind}.")));
    };
    check_read_security(&name, property, identity)?;
    check_property_capability(lua, &name, property, false)?;
    let pid = with_world(lua, |w| {
        if name == "ConstrainedValue" && crate::api::properties::is_constrained(&w.dom, this) {
            return w.dom.property_id(this, "Value");
        }
        crate::api::properties::stored_property(w, this, &name)
    })
    .ok_or_else(|| ScriptError(format!("{name} is not a valid property name.")))?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::Property(pid),
        },
    )
}

fn find_first_child_core(w: &World, this: InstanceId, name: &str, recursive: bool) -> Found {
    Found::Instance(w.dom.find_first_child(this, name, recursive))
}

pub(super) fn find_first_child(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let recursive = a.truthy(1);
    let found = with_world(lua, |w| {
        match find_first_child_core(w, this, &name, recursive) {
            Found::Instance(Some(id)) if internal_services::concealed(lua, w, id) => {
                Found::Instance(None)
            }
            found => found,
        }
    });
    ret_found(lua, found)
}

fn find_child_by(
    lua: &Lua,
    this: InstanceId,
    recursive: bool,
    pred: impl Fn(&World, InstanceId) -> bool,
) -> ApiResult<Outcome> {
    let found = with_world(lua, |w| {
        let w = &*w;
        let shown = |c| !internal_services::concealed(lua, w, c) && pred(w, c);
        if recursive {
            w.dom.find_descendant(this, &shown)
        } else {
            w.dom.children(this).iter().copied().find(|c| shown(*c))
        }
    });
    ret_instance(lua, found)
}

pub(super) fn find_first_child_of_class(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    let found = with_world(lua, |w| {
        w.dom
            .find_first_child_of_class(this, &class)
            .filter(|&child| !internal_services::concealed(lua, w, child))
    });
    ret_instance(lua, found)
}

pub(super) fn find_first_child_which_is_a(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    find_child_by(lua, this, a.truthy(1), |w, c| w.dom.is_a(c, &class))
}

pub(super) fn find_first_descendant(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    if !crate::api::methods::script_context::may_use_capability(lua) {
        return Err(ScriptError("FindFirstDescendant is not enabled".into()));
    }
    find_child_by(lua, this, true, |w, c| w.dom.name(c) == name)
}

fn find_ancestor_by(
    lua: &Lua,
    this: InstanceId,
    pred: impl Fn(&World, InstanceId) -> bool,
) -> ApiResult<Outcome> {
    let found = with_world(lua, |w| {
        let ancestors: Vec<_> = w.dom.ancestors(this).collect();
        ancestors.into_iter().find(|a| pred(w, *a))
    });
    ret_instance(lua, found)
}

pub(super) fn find_first_ancestor(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    find_ancestor_by(lua, this, |w, c| w.dom.name(c) == name)
}

pub(super) fn find_first_ancestor_of_class(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    find_ancestor_by(lua, this, |w, c| w.dom.class_name(c) == class)
}

pub(super) fn find_first_ancestor_which_is_a(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let class = a.string(0)?;
    find_ancestor_by(lua, this, |w, c| w.dom.is_a(c, &class))
}

pub(super) fn get_children(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let children = with_world(lua, |w| {
        let children = w.dom.children(this).iter().copied();
        children
            .filter(|&c| !internal_services::concealed(lua, w, c))
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &children)
}

pub(super) fn get_descendants(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let descendants = with_world(lua, |w| {
        let mut descendants = w.dom.descendants(this);
        if this == w.dom.root() {
            let hidden: Vec<_> = (w.dom.children(this).iter().copied())
                .filter(|&c| internal_services::concealed(lua, w, c))
                .collect();
            descendants.retain(|&d| {
                !hidden
                    .iter()
                    .any(|&h| d == h || w.dom.ancestors(d).any(|a| a == h))
            });
        }
        descendants
    });
    ret_instances(lua, &descendants)
}

/// Everything descends from nil: `IsDescendantOf(nil)` is true and
/// `IsAncestorOf(nil)` false (measured).
/// The Actor an Instance belongs to: itself when it is an Actor, else its
/// closest ancestor Actor (creator-docs Instance:GetActor).
pub(super) fn get_actor(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let actor = with_world(lua, |w| {
        if w.dom.class_name(this) == "Actor" {
            return Some(this);
        }
        w.dom
            .ancestors(this)
            .find(|&ancestor| w.dom.class_name(ancestor) == "Actor")
    });
    ret_instance(lua, actor)
}

pub(super) fn is_descendant_of(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let result = match a.object(0)? {
        Some(other) => with_world(lua, |w| w.dom.is_ancestor_of(other, this)),
        None => true,
    };
    Outcome::ret(lua, result)
}

pub(super) fn is_ancestor_of(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let result = match a.object(0)? {
        Some(other) => with_world(lua, |w| w.dom.is_ancestor_of(this, other)),
        None => false,
    };
    Outcome::ret(lua, result)
}

pub(super) fn destroy(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    removal::destroy(lua, this)?;
    Outcome::ret(lua, ())
}

/// Deprecated `Remove`: Parent to nil, then the same for each descendant
/// (creator-docs Instance:Remove). Unlike Destroy nothing is locked.
pub(super) fn remove(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    fn rec(lua: &Lua, id: InstanceId) -> Result<(), DomError> {
        removal::set_parent(lua, id, None)?;
        for child in with_world(lua, |w| w.dom.children(id).to_vec()) {
            rec(lua, child)?;
        }
        Ok(())
    }
    rec(lua, this)?;
    Outcome::ret(lua, ())
}

pub(super) fn clear_all_children(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    for child in with_world(lua, |w| w.dom.children(this).to_vec()) {
        // Locked children (services) are skipped, as in Roblox.
        if !with_world(lua, |w| w.dom.is_parent_locked(child)) {
            removal::destroy(lua, child)?;
        }
    }
    Outcome::ret(lua, ())
}

pub(super) fn clone(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let copy = mutate(lua, |w| {
        let copy = w.dom.clone_instance(this);
        if let Some(copy) = copy {
            w.float_curves.load_dom(&w.dom, &[copy]);
        }
        if w.is_client
            && let Some(root) = copy
        {
            let cloned = std::iter::once(root).chain(w.dom.descendants(root));
            w.looks
                .client_humanoids
                .extend(cloned.filter(|&id| w.dom.is_a(id, "Humanoid")));
        }
        Ok(copy)
    })?;
    ret_instance(lua, copy)
}

pub(super) fn get_full_name(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, with_world(lua, |w| w.dom.full_name(this)))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Object", "IsA") => is_a,
        ("Object", "GetPropertyChangedSignal") => property_changed_signal,
        ("Instance", "FindFirstChild") => find_first_child,
        ("Instance", "FindFirstChildOfClass") => find_first_child_of_class,
        ("Instance", "FindFirstChildWhichIsA") => find_first_child_which_is_a,
        ("Instance", "FindFirstAncestor") => find_first_ancestor,
        ("Instance", "FindFirstAncestorOfClass") => find_first_ancestor_of_class,
        ("Instance", "FindFirstAncestorWhichIsA") => find_first_ancestor_which_is_a,
        ("Instance", "FindFirstDescendant") => find_first_descendant,
        ("Instance", "GetChildren" | "children") => get_children,
        ("Instance", "GetDescendants") => get_descendants,
        ("Instance", "IsDescendantOf") => is_descendant_of,
        ("Instance", "IsAncestorOf") => is_ancestor_of,
        ("Instance", "Destroy") => destroy,
        ("Instance", "Remove") => remove,
        ("Instance", "ClearAllChildren") => clear_all_children,
        ("Instance", "Clone") => clone,
        ("Instance", "GetFullName") => get_full_name,
        ("Instance", "GetActor") => get_actor,
        _ => return None,
    })
}
pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    match (owner, name) {
        // Confirmed: creator-docs Instance:WaitForChild (returns nil after
        // timeOut; without one, warns about a possible infinite yield after
        // 5 seconds). Warning text is Inference.
        ("Instance", "WaitForChild") => Some(include_str!("../../luau/wait_for_child.luau")),
        _ => None,
    }
}
