use crate::api::instance::push_instance;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use mlua::Lua;
use rook_dom::InstanceId;
use rook_reflection::{database, is_engine_name, started_service};

use super::internal_services;
use crate::api::globals::creation_refusal;
use crate::api::methods::{
    RawMethod, false_, mutate, ret_instance, ret_instances, script_context, true_,
};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

/// The DataModel's services, or those of `settings()` and
/// `UserSettings()` (made under them on first use, as the DataModel's
/// are).
pub(super) fn get_service(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let (at_root, is_client) = with_world(lua, |w| (this == w.dom.root(), w.is_client));
    if at_root {
        if name == "ControllerService" && !is_client {
            return ret_instance(lua, None);
        }
        if !script_context::may_use_capability(lua)
            && (internal_services::hidden(&name, is_client) || command_bar_only(&name))
        {
            return ret_instance(lua, None);
        }
        refuse_service(lua, &name, is_client)?;
        if matches!(name.as_str(), "Player" | "AuroraScript")
            && !script_context::may_use_capability(lua)
            && let Some(refused) = creation_refusal(&name)
        {
            return Err(ScriptError(refused));
        }
        if no_service(&name)? {
            return ret_instance(lua, None);
        }
    }
    let new = at_root
        && !started_service(&name, is_client)
        && with_world(lua, |w| w.dom.find_service(&name).is_none());
    let id = mutate(lua, |w| {
        if at_root {
            let id = w.dom.get_service(&name)?;
            if name == "ControllerService" {
                crate::api::methods::controller::ensure_humanoid_controller(w, id)?;
            }
            if name == "CoreGuiConfiguration" {
                for class in CORE_GUI_CONFIGURATIONS {
                    w.dom.provide(id, class, class)?;
                }
            }
            return Ok(id);
        }
        if let Some(found) = w.dom.find_first_child_of_class(this, &name) {
            return Ok(found);
        }
        let id = w.dom.create_by_name(&name)?;
        w.dom.set_name(id, name.clone())?;
        w.dom.set_parent(id, Some(this))?;
        Ok(id)
    })?;
    if new {
        let service = mlua::IntoLua::into_lua(push_instance(lua, id)?, lua)?;
        fire(lua, &SignalKey::event(this, "ServiceAdded"), &[service]);
    }
    ret_instance(lua, Some(id))
}

const CORE_GUI_CONFIGURATIONS: [&str; 3] = [
    "CapturesViewConfiguration",
    "PlayerListConfiguration",
    "SelfViewConfiguration",
];

fn command_bar_only(name: &str) -> bool {
    matches!(
        name,
        "CustomLog"
            | "PlaceSettings"
            | "PluginDebugService"
            | "PluginService"
            | "ScriptDebuggerService"
            | "Studio"
    )
}

fn refuse_service(lua: &Lua, name: &str, is_client: bool) -> ApiResult<()> {
    let (exists, place) = with_world(lua, |w| {
        (
            w.dom.find_service(name).is_some(),
            w.dom.name(w.dom.root()).to_owned(),
        )
    });
    if matches!(name, "LuaSettings" | "NetworkSettings" | "TaskScheduler") {
        return Err(ScriptError(format!(
            "Invalid parent for Service. {name} cannot be parented to {place} ."
        )));
    }
    if matches!(name, "BulkImportService" | "WrapDeformMeshProvider") {
        return Err(not_a_service(name));
    }
    let capability = match name {
        "NetworkClient" if !is_client => "Plugin",
        "NetworkServer" if is_client => "RobloxEngine",
        _ => return Ok(()),
    };
    if exists || script_context::may_use_capability(lua) {
        return Ok(());
    }
    Err(ScriptError(format!(
        "The current thread cannot create '{name}' (lacking capability {capability})"
    )))
}

fn no_service(name: &str) -> ApiResult<bool> {
    if database()
        .class_by_name(name)
        .is_some_and(|c| c.flags.service)
    {
        Ok(false)
    } else if is_engine_name(name) {
        Ok(true)
    } else {
        Err(not_a_service(name))
    }
}

fn not_a_service(name: &str) -> ScriptError {
    ScriptError(format!("'{name}' is not a valid Service name"))
}

pub(super) fn find_service(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let (at_root, is_client) = with_world(lua, |w| (this == w.dom.root(), w.is_client));
    if at_root {
        if !script_context::may_use_capability(lua)
            && (internal_services::hidden(&name, is_client) || command_bar_only(&name))
        {
            return ret_instance(lua, None);
        }
        if no_service(&name)? {
            return ret_instance(lua, None);
        }
        if started_service(&name, is_client) {
            let id = mutate(lua, |w| w.dom.get_service(&name))?;
            return ret_instance(lua, Some(id));
        }
    }
    ret_instance(
        lua,
        with_world(lua, |w| {
            if at_root {
                w.dom.find_service(&name)
            } else {
                w.dom.find_first_child_of_class(this, &name)
            }
        }),
    )
}

fn is_loaded(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, with_world(lua, |w| w.is_client))
}

/// The Teams under Teams, in order (creator-docs Teams:GetTeams).
pub(super) fn get_teams(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let teams = with_world(lua, |w| {
        w.dom
            .children(this)
            .iter()
            .copied()
            .filter(|&c| w.dom.is_a(c, "Team"))
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &teams)
}

/// The policies for a player with no restrictions (creator-docs
/// PolicyService:GetPolicyInfoForPlayerAsync lists the keys): a local
/// session has no region or age to restrict by.
pub(super) fn policy_info(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(player) = a.opt_instance(0).ok().flatten() else {
        return Err(ScriptError(
            "Argument 1 is invalid: expected 'Instance' instance type".into(),
        ));
    };
    if !with_world(lua, |w| w.dom.is_a(player, "Player")) {
        return Err(ScriptError("Instance was not a player".into()));
    }
    let other = with_world(lua, |w| {
        w.is_client
            && w.dom
                .find_service("Players")
                .and_then(|players| w.dom.ref_property(players, "LocalPlayer"))
                != Some(player)
    });
    if other {
        return Err(ScriptError(
            "This method cannot be called on the client for a non-local player".into(),
        ));
    }
    let t = lua.create_table()?;
    t.set("AreAdsAllowed", true)?;
    t.set("ArePaidRandomItemsRestricted", false)?;
    t.set("IsContentSharingAllowed", true)?;
    t.set("IsEligibleToPurchaseSubscription", true)?;
    t.set("IsPaidItemTradingAllowed", true)?;
    t.set("IsSubjectToChinaPolicies", false)?;
    let links = [
        "Discord", "Facebook", "Twitch", "YouTube", "X", "GitHub", "Guilded",
    ];
    t.set(
        "AllowedExternalLinkReferences",
        lua.create_sequence_from(links)?,
    )?;
    Outcome::ret(lua, t)
}

/// Seconds since the Unix epoch on the clock every machine in a game
/// shares (creator-docs Workspace:GetServerTimeNow); one machine's clock
/// here.
pub(super) fn server_time_now(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    Outcome::ret(lua, now)
}

/// Stored for the engine to call at shutdown.
pub(super) fn bind_to_close(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if crate::runtime::ctx::args::type_name(a.get(0)) == "userdata" {
        if with_world(lua, |w| w.is_client) {
            return Err(ScriptError(
                "BindToClose can only be called on the server.".into(),
            ));
        }
        return Outcome::ret(lua, ());
    }
    let f = a.function(0)?;
    let list: mlua::Table =
        match lua.named_registry_value::<Option<mlua::Table>>("rook.bind_to_close")? {
            Some(t) => t,
            None => {
                let t = lua.create_table()?;
                lua.set_named_registry_value("rook.bind_to_close", t.clone())?;
                t
            }
        };
    list.raw_push(f)?;
    Outcome::ret(lua, ())
}

pub(super) fn debris_add_item(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let item = a.object(0)?;
    // Default lifetime 10 seconds (creator-docs Debris:AddItem).
    let lifetime = a.number_or(1, 10.0)?;
    // A nil item is accepted and nothing happens (measured).
    let Some(item) = item else {
        return Outcome::ret(lua, ());
    };
    with_world(lua, |w| w.destroy_after(item, lifetime));
    Outcome::ret(lua, ())
}

fn is_server(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, !with_world(lua, |w| w.is_client))
}

fn is_client(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, with_world(lua, |w| w.is_client))
}

#[expect(
    clippy::match_same_arms,
    reason = "a row per member: members that behave alike stay listed apart"
)]
pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ServiceProvider", "GetService" | "service") => get_service,
        ("ServiceProvider", "FindService") => find_service,
        ("DataModel", "IsLoaded") => is_loaded,
        // Measured on Roblox's servers: true (the PGS solver is the only
        // one left; A-Chassis cars ask before they build themselves).
        ("Workspace", "PGSIsEnabled") => true_,
        ("DataModel", "BindToClose") => bind_to_close,
        ("Debris", "AddItem" | "addItem") => debris_add_item,
        ("RunService", "IsRunning") => true_,
        ("RunService", "IsStudio" | "IsRunMode" | "IsEdit") => false_,
        ("PolicyService", "GetPolicyInfoForPlayerAsync") => policy_info,
        ("Workspace", "GetServerTimeNow") => server_time_now,
        ("RunService", "IsServer") => is_server,
        ("RunService", "IsClient") => is_client,
        ("Teams", "GetTeams") => get_teams,
        _ => return None,
    })
}
pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    match (owner, name) {
        // `luau/render_step.luau`, which the engine steps each frame.
        ("RunService", "BindToRenderStep") => Some(
            "local r = (...).render_step return function(_, ...) \
             local n = select('#', ...) \
             if n < 2 then error('Argument ' .. n + 1 .. ' missing or nil', 0) end \
             r.bind(...) end",
        ),
        ("RunService", "UnbindFromRenderStep") => Some(
            "local r = (...).render_step return function(_, ...) \
                 if select('#', ...) == 0 then error('Argument 1 missing or nil', 0) end \
                 r.unbind(...) end",
        ),
        _ => None,
    }
}
