use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::database;

use super::internal_services;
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
    }
    let id = mutate(lua, |w| {
        if at_root {
            let id = w.dom.get_service(&name)?;
            if name == "ControllerService" {
                crate::api::methods::controller::ensure_humanoid_controller(w, id)?;
            }
            provide(&mut w.dom, id, &name, is_client)?;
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
    ret_instance(lua, Some(id))
}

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

fn not_a_service(name: &str) -> ScriptError {
    ScriptError(format!("'{name}' is not a valid Service name"))
}

type Provided = (&'static str, &'static [&'static str], &'static str, bool);

#[rustfmt::skip]
const PROVIDED: &[Provided] = &[
    ("GuiService", &["ScreenshotHud"], "ScreenshotHud", false),
    ("MemStorageService", &["MemStorageConnection"], "MemStorageConnection", false),
    ("Stats", &["PerformanceStats"], "StatsItem", false),
    ("Stats", &["ChangeHistory"], "StatsItem", false),
    ("Stats", &["FrameRateManager"], "StatsItem", true),
    ("Stats", &["Luau"], "StatsItem", false),
    ("Stats", &["Network", "ServerStatsItem", "Data Ping"], "RunningAverageItemInt", false),
    ("Stats", &["Network", "ServerStatsItem", "Sent Data Packets", "New Items Per Sec"], "TotalCountTimeIntervalItem", false),
    ("Stats", &["Network", "ServerStatsItem", "Received Stream Data", "AvgReadTimePerItem"], "RunningAverageItemDouble", true),
    ("Stats", &["Render"], "StatsItem", true),
    ("Stats", &["RenderBreakdown"], "StatsItem", false),
    ("Stats", &["Sound"], "StatsItem", false),
    ("Stats", &["Workspace"], "StatsItem", false),
];

fn provide(
    dom: &mut Dom,
    service: InstanceId,
    name: &str,
    is_client: bool,
) -> Result<(), DomError> {
    for &(of, path, class, client_only) in PROVIDED {
        if of != name || (client_only && !is_client) {
            continue;
        }
        let mut parent = service;
        for (depth, &child) in path.iter().enumerate() {
            parent = match dom.find_first_child(parent, child, false) {
                Some(found) => found,
                None => {
                    let leaf = depth + 1 == path.len();
                    let id = dom.create_by_name(if leaf { class } else { "StatsItem" })?;
                    dom.set_name(id, child.to_owned())?;
                    dom.set_parent(id, Some(parent))?;
                    id
                }
            };
        }
    }
    Ok(())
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
        if !database()
            .class_by_name(&name)
            .is_some_and(|c| c.flags.service)
        {
            return Err(not_a_service(&name));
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
pub(super) fn policy_info(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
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
    let given = crate::runtime::ctx::args::type_name(a.get(0));
    if a.len() > 0 && matches!(given.as_str(), "nil" | "userdata") {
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
        ("DataModel", "IsLoaded") => true_,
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
