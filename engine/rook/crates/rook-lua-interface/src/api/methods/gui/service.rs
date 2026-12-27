//! GuiService's native client UI state and callbacks, offline: the
//! avatar inspect menu, the emotes menu, the gameplay
//! paused notification setting and selection groups. Roblox's native
//! front end isn't drawn here; state and the events Roblox's CoreScripts
//! listen for are kept per client DataModel.

use crate::interface_area::INTERFACE;
use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{RawMethod, mutate};
use crate::api::instance::{LuaInstance, push_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("GuiService", "CloseInspectMenu") => close_inspect_menu,
        ("GuiService", "GetEmotesMenuOpen") => get_emotes_menu_open,
        ("GuiService", "GetGameplayPausedNotificationEnabled") => {
            get_gameplay_paused_notification_enabled
        }
        ("GuiService", "GetInspectMenuEnabled") => get_inspect_menu_enabled,
        ("GuiService", "InspectPlayerFromHumanoidDescription") => inspect_from_description,
        ("GuiService", "InspectPlayerFromUserId") => inspect_from_user_id,
        ("GuiService", "DismissNotification" | "SendNotification") => notifications_disabled,
        ("GuiService", "SetEmotesMenuOpen") => set_emotes_menu_open,
        ("GuiService", "SetGameplayPausedNotificationEnabled") => {
            set_gameplay_paused_notification_enabled
        }
        ("GuiService", "SetInspectMenuEnabled") => set_inspect_menu_enabled,
        ("GuiService", "SetMenuIsOpen") => set_menu_is_open,
        ("GuiService", "AddSelectionParent") => add_selection_parent,
        ("GuiService", "AddSelectionTuple") => add_selection_tuple,
        ("GuiService", "RemoveSelectionGroup") => remove_selection_group,
        _ => return None,
    })
}

#[derive(Debug)]
#[allow(dead_code, reason = "kept for inspect menu state and its tests")]
pub(crate) enum InspectTarget {
    UserId(i64),
    Description(InstanceId),
}

#[derive(Debug)]
pub(crate) enum SelectionGroup {
    Parent(InstanceId),
    Tuple(Vec<InstanceId>),
}

/// The native UI state of one client DataModel.
#[derive(Debug)]
pub(crate) struct State {
    pub(crate) emotes_menu_open: bool,
    pub(crate) gameplay_paused_notification_enabled: bool,
    pub(crate) inspect_menu_enabled: bool,
    pub(crate) inspect_menu: Option<InspectTarget>,
    pub(crate) open_menus: FxHashSet<String>,
    pub(crate) selection_groups: FxHashMap<String, SelectionGroup>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            emotes_menu_open: false,
            gameplay_paused_notification_enabled: true,
            inspect_menu_enabled: true,
            inspect_menu: None,
            open_menus: FxHashSet::default(),
            selection_groups: FxHashMap::default(),
        }
    }
}

impl State {
    /// Instances UI state still references, which must stay alive until
    /// the state drops them.
    pub(crate) fn held(&self) -> Vec<InstanceId> {
        let mut ids = Vec::new();
        if let Some(InspectTarget::Description(id)) = self.inspect_menu {
            ids.push(id);
        }
        for group in self.selection_groups.values() {
            match group {
                SelectionGroup::Parent(parent) => ids.push(*parent),
                SelectionGroup::Tuple(items) => ids.extend(items.iter().copied()),
            }
        }
        ids
    }

    /// Drop what was kept about a freed instance.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.selection_groups.retain(|_, group| match group {
            SelectionGroup::Parent(parent) => *parent != id,
            SelectionGroup::Tuple(items) => {
                items.retain(|&item| item != id);
                !items.is_empty()
            }
        });
        if let Some(InspectTarget::Description(target)) = self.inspect_menu
            && target == id
        {
            self.inspect_menu = None;
        }
    }
}

fn live_instance(lua: &Lua, a: &Args, i: usize, what: &str) -> ApiResult<InstanceId> {
    let id = a.instance(i)?;
    let live = with_world(lua, |w| w.dom.get(id).is_some() && !w.dom.is_destroyed(id));
    if !live {
        return Err(ScriptError(format!("{what} has been destroyed")));
    }
    Ok(id)
}

fn fire_changed(lua: &Lua, this: InstanceId, event: &'static str, value: bool) {
    fire(
        lua,
        &SignalKey::event(this, event),
        &[LuaValue::Boolean(value)],
    );
}

fn set_emotes_menu_open(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let open = a.required_bool(0)?;
    let changed = with_world(lua, |w| {
        if w.area[INTERFACE].gui_service.emotes_menu_open == open {
            return false;
        }
        w.area[INTERFACE].gui_service.emotes_menu_open = open;
        w.is_client
    });
    if changed {
        fire_changed(lua, this, "EmotesMenuOpenChanged", open);
    }
    Outcome::ret(lua, ())
}

fn get_emotes_menu_open(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let open = with_world(lua, |w| w.area[INTERFACE].gui_service.emotes_menu_open);
    Outcome::ret(lua, open)
}

fn set_gameplay_paused_notification_enabled(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let enabled = a.required_bool(0)?;
    let changed = with_world(lua, |w| {
        if w.area[INTERFACE]
            .gui_service
            .gameplay_paused_notification_enabled
            == enabled
        {
            return false;
        }
        w.area[INTERFACE]
            .gui_service
            .gameplay_paused_notification_enabled = enabled;
        w.is_client
    });
    if changed {
        fire_changed(lua, this, "NetworkPausedEnabledChanged", enabled);
    }
    Outcome::ret(lua, ())
}

fn get_gameplay_paused_notification_enabled(
    lua: &Lua,
    _: InstanceId,
    _: &Args,
) -> ApiResult<Outcome> {
    let enabled = with_world(lua, |w| {
        w.area[INTERFACE]
            .gui_service
            .gameplay_paused_notification_enabled
    });
    Outcome::ret(lua, enabled)
}

fn set_inspect_menu_enabled(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let enabled = a.required_bool(0)?;
    let changed = with_world(lua, |w| {
        if !w.is_client || w.area[INTERFACE].gui_service.inspect_menu_enabled == enabled {
            return false;
        }
        w.area[INTERFACE].gui_service.inspect_menu_enabled = enabled;
        true
    });
    if changed {
        fire_changed(lua, this, "InspectMenuEnabledChangedSignal", enabled);
    }
    Outcome::ret(lua, ())
}

fn get_inspect_menu_enabled(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let enabled = with_world(lua, |w| {
        !w.is_client || w.area[INTERFACE].gui_service.inspect_menu_enabled
    });
    Outcome::ret(lua, enabled)
}

const INSPECT_MENU: &str = "InspectMenu";

fn set_menu_open(lua: &Lua, this: InstanceId, menu: &str, open: bool) -> ApiResult<()> {
    let any = with_world(lua, |w| {
        let menus = &mut w.area[INTERFACE].gui_service.open_menus;
        let was = !menus.is_empty();
        if open {
            menus.insert(menu.to_owned());
        } else {
            menus.remove(menu);
        }
        (was == menus.is_empty()).then_some(!menus.is_empty())
    });
    let Some(any) = any else {
        return Ok(());
    };
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "MenuIsOpen", Value::Bool(any))
    })?;
    let event = if any { "MenuOpened" } else { "MenuClosed" };
    fire(lua, &SignalKey::event(this, event), &[]);
    Ok(())
}

fn set_menu_is_open(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let open = a.required_bool(0)?;
    let menu = a.opt_string(1)?.unwrap_or_default();
    if with_world(lua, |w| w.is_client) {
        set_menu_open(lua, this, &menu, open)?;
    }
    Outcome::ret(lua, ())
}

fn inspect_from_user_id(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user_id = a.number(0)? as i64;
    let opened = with_world(lua, |w| {
        if !w.is_client {
            return false;
        }
        w.area[INTERFACE].gui_service.inspect_menu = Some(InspectTarget::UserId(user_id));
        true
    });
    if opened {
        set_menu_open(lua, this, INSPECT_MENU, true)?;
        let ctx = LuaValue::String(lua.create_string("")?);
        fire(
            lua,
            &SignalKey::event(this, "InspectPlayerFromUserIdWithCtxRequest"),
            &[mlua::IntoLua::into_lua(user_id, lua)?, ctx],
        );
    }
    Outcome::ret(lua, ())
}

fn inspect_from_description(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let description = a.instance(0)?;
    let valid = with_world(lua, |w| {
        w.dom.get(description).is_some()
            && !w.dom.is_destroyed(description)
            && w.dom.is_a(description, "HumanoidDescription")
    });
    if !valid {
        return Err(ScriptError(
            "GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object."
                .into(),
        ));
    }
    let name = a.string(1)?;
    let opened = with_world(lua, |w| {
        if !w.is_client {
            return false;
        }
        w.area[INTERFACE].gui_service.inspect_menu = Some(InspectTarget::Description(description));
        true
    });
    if opened {
        set_menu_open(lua, this, INSPECT_MENU, true)?;
        let instance = LuaValue::UserData(push_instance(lua, description)?);
        let name = LuaValue::String(lua.create_string(&name)?);
        fire(
            lua,
            &SignalKey::event(this, "InspectPlayerFromHumanoidDescriptionRequest"),
            &[instance, name],
        );
    }
    Outcome::ret(lua, ())
}

fn close_inspect_menu(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let closed = with_world(lua, |w| {
        if !w.is_client {
            return false;
        }
        w.area[INTERFACE].gui_service.inspect_menu = None;
        true
    });
    if closed {
        set_menu_open(lua, this, INSPECT_MENU, false)?;
        fire(lua, &SignalKey::event(this, "CloseInspectMenuRequest"), &[]);
    }
    Outcome::ret(lua, ())
}

fn notifications_disabled(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let (owner, name) = a.member();
    Err(ScriptError(format!("{owner}:{name} is not yet enabled!")))
}

fn add_selection_parent(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let parent = live_instance(lua, a, 1, "selectionParent")?;
    with_world(lua, |w| {
        if w.is_client {
            w.area[INTERFACE]
                .gui_service
                .selection_groups
                .insert(name, SelectionGroup::Parent(parent));
        }
    });
    Outcome::ret(lua, ())
}

fn add_selection_tuple(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let selections = (1..a.len())
        .filter(|&i| matches!(a.get(i), LuaValue::UserData(ud) if ud.is::<LuaInstance>()))
        .map(|i| live_instance(lua, a, i, "selection"))
        .collect::<ApiResult<Vec<_>>>()?;
    with_world(lua, |w| {
        if w.is_client {
            w.area[INTERFACE]
                .gui_service
                .selection_groups
                .insert(name, SelectionGroup::Tuple(selections));
        }
    });
    Outcome::ret(lua, ())
}

fn remove_selection_group(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    with_world(lua, |w| {
        if w.is_client {
            w.area[INTERFACE].gui_service.selection_groups.remove(&name);
        }
    });
    Outcome::ret(lua, ())
}
