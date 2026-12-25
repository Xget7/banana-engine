//! Collision groups on WorldRoot (Workspace and each WorldModel),
//! PhysicsService forwarding to Workspace, `BasePart:CanCollideWith` and
//! RocketPropulsion's Fire and Abort. Behavior and messages observed in
//! Studio 0.742; the groups themselves live on each WorldRoot (see
//! `rook_physics::contacts::groups`).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_physics::Command;
use rook_physics::contacts::groups::{self, CollisionGroups, GroupError, MAX_GROUPS};
use rook_types::Value;

use super::{RawMethod, mutate};
use crate::api::methods::instances::attributes::name_argument;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("PhysicsService", "RegisterCollisionGroup") => service_register,
        ("PhysicsService", "UnregisterCollisionGroup" | "RemoveCollisionGroup") => {
            service_unregister
        }
        ("PhysicsService", "RenameCollisionGroup") => service_rename,
        ("PhysicsService", "CollisionGroupSetCollidable") => service_set_collidable,
        ("PhysicsService", "CollisionGroupsAreCollidable") => service_are_collidable,
        ("PhysicsService", "IsCollisionGroupRegistered") => service_is_registered,
        ("PhysicsService", "GetRegisteredCollisionGroups") => service_registered_groups,
        ("PhysicsService", "GetCollisionGroups") => service_legacy_groups,
        ("PhysicsService", "CreateCollisionGroup") => service_create,
        ("PhysicsService", "GetCollisionGroupId") => service_group_id,
        ("PhysicsService", "GetCollisionGroupName") => service_group_name,
        ("WorldRoot", "RegisterCollisionGroup") => register,
        ("WorldRoot", "UnregisterCollisionGroup") => unregister,
        ("WorldRoot", "RenameCollisionGroup") => rename,
        ("WorldRoot", "CollisionGroupSetCollidable") => set_collidable,
        ("WorldRoot", "CollisionGroupsAreCollidable") => are_collidable,
        ("WorldRoot", "IsCollisionGroupRegistered") => is_registered,
        ("WorldRoot", "GetRegisteredCollisionGroups") => registered_groups,
        ("PhysicsService" | "WorldRoot", "GetMaxCollisionGroups") => max_groups,
        ("PhysicsService", "SetPartCollisionGroup") => set_part_group,
        ("PhysicsService", "CollisionGroupContainsPart") => contains_part,
        ("BasePart", "CanCollideWith") => can_collide_with,
        ("RocketPropulsion", "Fire" | "fire") => fire_rocket,
        ("RocketPropulsion", "Abort") => abort_rocket,
        _ => return None,
    })
}

fn read(lua: &Lua, target: InstanceId) -> CollisionGroups {
    with_world(lua, |w| CollisionGroups::read_world(&w.dom, target))
}

/// Change one world's groups and save them on that WorldRoot.
fn edit(
    lua: &Lua,
    target: InstanceId,
    f: impl FnOnce(&mut CollisionGroups) -> Result<(), GroupError>,
) -> ApiResult<()> {
    let mut groups = read(lua, target);
    f(&mut groups).map_err(|e| ScriptError(e.to_string()))?;
    mutate(lua, |w| groups.write_world(&mut w.dom, target))
}

/// Collision group edits are server-side only.
fn deny_client(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "This API can only be used on the server!".into(),
        ));
    }
    Ok(())
}

fn workspace(lua: &Lua) -> ApiResult<InstanceId> {
    with_world(lua, |w| w.dom.find_service("Workspace"))
        .ok_or_else(|| ScriptError("Workspace is not available.".into()))
}

fn register(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    deny_client(lua)?;
    edit(lua, target, |g| g.register(&name))?;
    Outcome::ret(lua, ())
}

fn unregister(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    deny_client(lua)?;
    if name.is_empty() {
        return Err(ScriptError(GroupError::EmptyName.to_string()));
    }
    edit(lua, target, |g| g.unregister(&name))?;
    Outcome::ret(lua, ())
}

fn rename(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (from, to) = (a.string(0)?, a.string(1)?);
    deny_client(lua)?;
    edit(lua, target, |g| g.rename(&from, &to))?;
    Outcome::ret(lua, ())
}

fn set_collidable(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let x = a.string(0)?;
    let y = a.string(1)?;
    if matches!(a.get(2), mlua::Value::Nil) {
        return Err(a.missing(2));
    }
    let collides = a.truthy(2);
    deny_client(lua)?;
    edit(lua, target, |g| g.set_collidable(&x, &y, collides))?;
    Outcome::ret(lua, ())
}

fn are_collidable(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (x, y) = (a.string(0)?, a.string(1)?);
    Outcome::ret(lua, read(lua, target).collidable(&x, &y))
}

fn is_registered(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    Outcome::ret(lua, read(lua, target).get(&name).is_some())
}

/// Tables of `name` and `mask`; the legacy `GetCollisionGroups` adds `id`.
fn group_tables(lua: &Lua, target: InstanceId, with_id: bool) -> ApiResult<Outcome> {
    let groups = read(lua, target);
    let list = lua.create_table()?;
    for (i, g) in groups.0.iter().enumerate() {
        let t = lua.create_table()?;
        t.set("name", g.name.as_str())?;
        t.set("mask", g.mask)?;
        if with_id {
            t.set("id", g.id)?;
        }
        list.raw_set(i + 1, t)?;
    }
    Outcome::ret(lua, list)
}

fn registered_groups(lua: &Lua, target: InstanceId, _: &Args) -> ApiResult<Outcome> {
    group_tables(lua, target, false)
}

fn legacy_groups(lua: &Lua, target: InstanceId, _: &Args) -> ApiResult<Outcome> {
    group_tables(lua, target, true)
}

fn max_groups(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, MAX_GROUPS)
}

/// Deprecated: registers the group and returns its id; the name must be
/// new.
fn create(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    deny_client(lua)?;
    if read(lua, target).get(&name).is_some() {
        return Err(ScriptError(GroupError::Exists.to_string()));
    }
    edit(lua, target, |g| g.register(&name))?;
    Outcome::ret(lua, read(lua, target).id_of(&name))
}

fn group_id(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = name_argument(a, 0)?;
    let id = read(lua, target)
        .get(&name)
        .map(|g| g.id)
        .ok_or_else(|| ScriptError(GroupError::NotFound.to_string()))?;
    Outcome::ret(lua, id)
}

/// The name for an id, or an empty string.
fn group_name(lua: &Lua, target: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.number(0)?;
    let groups = read(lua, target);
    let name = groups
        .0
        .iter()
        .find(|g| f64::from(g.id) == id)
        .map_or("", |g| g.name.as_str());
    Outcome::ret(lua, name)
}

fn set_part_group(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let part = a.object_of(lua, 0, "BasePart")?;
    let name = a.string(1)?;
    let part = part.ok_or_else(|| {
        ScriptError("Parameter 1 must be BasePart in SetPartCollisionGroup.".into())
    })?;
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(part, "CollisionGroup", Value::String(name))
    })?;
    Outcome::ret(lua, ())
}

fn contains_part(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let part = a.object_of(lua, 1, "BasePart")?.ok_or_else(|| {
        ScriptError("Parameter 2 must be BasePart in CollisionGroupContainsPart.".into())
    })?;
    Outcome::ret(
        lua,
        with_world(lua, |w| groups::part_group(&w.dom, part) == name),
    )
}

// PhysicsService and its legacy group-number methods act on Workspace.

fn service_register(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    register(lua, workspace(lua)?, a)
}

fn service_unregister(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    unregister(lua, workspace(lua)?, a)
}

fn service_rename(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    rename(lua, workspace(lua)?, a)
}

fn service_set_collidable(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    set_collidable(lua, workspace(lua)?, a)
}

fn service_are_collidable(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    are_collidable(lua, workspace(lua)?, a)
}

fn service_is_registered(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    is_registered(lua, workspace(lua)?, a)
}

fn service_registered_groups(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    registered_groups(lua, workspace(lua)?, a)
}

fn service_legacy_groups(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    legacy_groups(lua, workspace(lua)?, a)
}

fn service_create(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    create(lua, workspace(lua)?, a)
}

fn service_group_id(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    group_id(lua, workspace(lua)?, a)
}

fn service_group_name(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    group_name(lua, workspace(lua)?, a)
}

/// Both parts collide, their groups collide (creator-docs
/// BasePart:CanCollideWith) and no constraint that stops them colliding
/// connects them (release note 392). The recorded error for detached parts requires
/// a shared WorldRoot. Nested models form independent worlds.
fn can_collide_with(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let other = a
        .object_of(lua, 0, "BasePart")?
        .ok_or_else(|| ScriptError("CanCollideWith expects a BasePart argument.".into()))?;
    let result = with_world(lua, |w| {
        let dom = &w.dom;
        let workspace = dom.find_service("Workspace");
        let root = |part| {
            dom.ancestors(part)
                .find(|&id| Some(id) == workspace || rook_physics::is_world_model(dom, id))
        };
        let world = root(this)?;
        if root(other) != Some(world) || !dom.is_ancestor_of(dom.root(), world) {
            return None;
        }
        if dom.bool_property(this, "CanCollide") == Some(false)
            || dom.bool_property(other, "CanCollide") == Some(false)
            || rook_physics::joined_without_collision(dom, world, this, other)
        {
            return Some(false);
        }
        let groups = if Some(world) == workspace
            || dom.bool_property(world, "UseWorkspaceCollisionGroups") == Some(true)
        {
            CollisionGroups::read(dom)
        } else {
            CollisionGroups::read_world(dom, world)
        };
        Some(groups.collidable(
            &groups::part_group(dom, this),
            &groups::part_group(dom, other),
        ))
    })
    .ok_or_else(|| {
        ScriptError(
            "CanCollideWith expects both parts to be descendants of the same WorldRoot.".into(),
        )
    })?;
    Outcome::ret(lua, result)
}

/// Starts the rocket flying toward its target at the next physics step.
fn fire_rocket(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.physics.command(Command::FireRocket(this)));
    Outcome::ret(lua, ())
}

fn abort_rocket(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.physics.command(Command::AbortRocket(this)));
    Outcome::ret(lua, ())
}
