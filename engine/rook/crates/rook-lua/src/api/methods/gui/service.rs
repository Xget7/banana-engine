//! GuiService's native client UI state and callbacks, offline: the
//! avatar inspect menu, notifications, the emotes menu, the gameplay
//! paused notification setting and selection groups. Roblox's native
//! front end isn't drawn here; state and the events Roblox's CoreScripts
//! listen for are kept per client DataModel.

use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::api::instance::{LuaInstance, push_instance};
use crate::api::scripts::caller_is_core;
use crate::runtime::ctx::args::{Args, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::{fire, spawn};
use crate::runtime::world::{Job, MessageType};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("GuiService", "CloseInspectMenu") => close_inspect_menu,
        ("GuiService", "DismissNotification") => dismiss_notification,
        ("GuiService", "GetEmotesMenuOpen") => get_emotes_menu_open,
        ("GuiService", "GetGameplayPausedNotificationEnabled") => {
            get_gameplay_paused_notification_enabled
        }
        ("GuiService", "GetInspectMenuEnabled") => get_inspect_menu_enabled,
        ("GuiService", "InspectPlayerFromHumanoidDescription") => inspect_from_description,
        ("GuiService", "InspectPlayerFromUserId") => inspect_from_user_id,
        ("GuiService", "SendNotification") => send_notification,
        ("GuiService", "SetEmotesMenuOpen") => set_emotes_menu_open,
        ("GuiService", "SetGameplayPausedNotificationEnabled") => {
            set_gameplay_paused_notification_enabled
        }
        ("GuiService", "SetInspectMenuEnabled") => set_inspect_menu_enabled,
        ("GuiService", "AddSelectionParent") => add_selection_parent,
        ("GuiService", "AddSelectionTuple") => add_selection_tuple,
        ("GuiService", "RemoveSelectionGroup") => remove_selection_group,
        _ => return None,
    })
}

#[derive(Debug)]
#[allow(dead_code, reason = "kept for the notification UI and its tests")]
pub(crate) struct Button {
    pub(crate) text: String,
    pub(crate) on_activated: Option<Function>,
}

#[derive(Debug)]
#[allow(dead_code, reason = "kept for the notification UI and its tests")]
pub(crate) struct Notification {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) icon: String,
    pub(crate) buttons: Vec<Button>,
    pub(crate) on_display: Option<Function>,
    pub(crate) on_dismiss: Option<Function>,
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
    pub(crate) notifications: Vec<Notification>,
    next_notification: u64,
    pub(crate) emotes_menu_open: bool,
    pub(crate) gameplay_paused_notification_enabled: bool,
    pub(crate) inspect_menu_enabled: bool,
    pub(crate) inspect_menu: Option<InspectTarget>,
    pub(crate) selection_groups: FxHashMap<String, SelectionGroup>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            notifications: Vec::new(),
            next_notification: 0,
            emotes_menu_open: false,
            gameplay_paused_notification_enabled: true,
            inspect_menu_enabled: true,
            inspect_menu: None,
            selection_groups: FxHashMap::default(),
        }
    }
}

impl State {
    fn queue(&mut self, mut notification: Notification) -> String {
        self.next_notification += 1;
        let id = format!("notification-{}", self.next_notification);
        notification.id = id.clone();
        self.notifications.push(notification);
        id
    }

    fn dismiss(&mut self, id: &str) -> Option<Notification> {
        let index = self.notifications.iter().position(|n| n.id == id)?;
        Some(self.notifications.remove(index))
    }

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

fn string_field(table: &Table, key: &str) -> Result<String, ScriptError> {
    match table
        .raw_get::<LuaValue>(key)
        .map_err(|e| ScriptError(e.to_string()))?
    {
        LuaValue::Nil => Ok(String::new()),
        LuaValue::String(s) => Ok(s.to_string_lossy()),
        other => Err(ScriptError(format!(
            "{key} must be a string, got {}",
            type_name(&other)
        ))),
    }
}

fn callback_field(table: &Table, key: &str) -> Result<Option<Function>, ScriptError> {
    match table
        .raw_get::<LuaValue>(key)
        .map_err(|e| ScriptError(e.to_string()))?
    {
        LuaValue::Nil => Ok(None),
        LuaValue::Function(f) => Ok(Some(f)),
        other => Err(ScriptError(format!(
            "{key} must be a function, got {}",
            type_name(&other)
        ))),
    }
}

fn parse_notification(table: &Table) -> Result<Notification, ScriptError> {
    let title = string_field(table, "Title")?;
    let text = string_field(table, "Text")?;
    let icon = string_field(table, "Icon")?;
    let on_display = callback_field(table, "OnDisplay")?;
    let on_dismiss = callback_field(table, "OnDismiss")?;
    let buttons = match table
        .raw_get::<LuaValue>("Buttons")
        .map_err(|e| ScriptError(e.to_string()))?
    {
        LuaValue::Nil => Vec::new(),
        LuaValue::Table(list) => {
            let mut buttons = Vec::new();
            for index in 1..=list.raw_len() {
                let LuaValue::Table(entry) = list
                    .raw_get::<LuaValue>(index)
                    .map_err(|e| ScriptError(e.to_string()))?
                else {
                    return Err(ScriptError(format!("Buttons[{index}] must be a table")));
                };
                buttons.push(Button {
                    text: string_field(&entry, "Text")?,
                    on_activated: callback_field(&entry, "OnActivated")?,
                });
            }
            buttons
        }
        other => {
            return Err(ScriptError(format!(
                "Buttons must be an array, got {}",
                type_name(&other)
            )));
        }
    };
    Ok(Notification {
        id: String::new(),
        title,
        text,
        icon,
        buttons,
        on_display,
        on_dismiss,
    })
}

fn call_callback(lua: &Lua, callback: Function, args: Vec<LuaValue>) -> ApiResult<()> {
    spawn(lua, callback, MultiValue::from_vec(args)).map_err(|e| ScriptError(e.to_string()))?;
    Ok(())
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
        if w.gui_service.emotes_menu_open == open {
            return false;
        }
        w.gui_service.emotes_menu_open = open;
        w.is_client
    });
    if changed {
        fire_changed(lua, this, "EmotesMenuOpenChanged", open);
    }
    Outcome::ret(lua, ())
}

fn get_emotes_menu_open(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let open = with_world(lua, |w| w.gui_service.emotes_menu_open);
    Outcome::ret(lua, open)
}

fn set_gameplay_paused_notification_enabled(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let enabled = a.required_bool(0)?;
    let changed = with_world(lua, |w| {
        if w.gui_service.gameplay_paused_notification_enabled == enabled {
            return false;
        }
        w.gui_service.gameplay_paused_notification_enabled = enabled;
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
    let enabled = with_world(lua, |w| w.gui_service.gameplay_paused_notification_enabled);
    Outcome::ret(lua, enabled)
}

fn set_inspect_menu_enabled(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let enabled = a.required_bool(0)?;
    let changed = with_world(lua, |w| {
        if !w.is_client || w.gui_service.inspect_menu_enabled == enabled {
            return false;
        }
        w.gui_service.inspect_menu_enabled = enabled;
        true
    });
    if changed {
        fire_changed(lua, this, "InspectMenuEnabledChangedSignal", enabled);
    }
    Outcome::ret(lua, ())
}

fn get_inspect_menu_enabled(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let enabled = with_world(lua, |w| !w.is_client || w.gui_service.inspect_menu_enabled);
    Outcome::ret(lua, enabled)
}

fn inspect_from_user_id(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let user_id = a.number(0)? as i64;
    let opened = with_world(lua, |w| {
        if !w.is_client {
            return false;
        }
        w.gui_service.inspect_menu = Some(InspectTarget::UserId(user_id));
        true
    });
    if opened {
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
        w.gui_service.inspect_menu = Some(InspectTarget::Description(description));
        true
    });
    if opened {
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
        w.gui_service.inspect_menu = None;
        true
    });
    if closed {
        fire(lua, &SignalKey::event(this, "CloseInspectMenuRequest"), &[]);
    }
    Outcome::ret(lua, ())
}

fn schedule_display(lua: &Lua, id: &str) -> ApiResult<()> {
    let id = id.to_owned();
    let display: Function = lua
        .create_function(move |lua, ()| {
            let callback = with_world(lua, |w| {
                w.gui_service
                    .notifications
                    .iter_mut()
                    .find(|n| n.id == id)
                    .and_then(|n| n.on_display.take())
            });
            if let Some(callback) = callback
                && let Err(e) = spawn(lua, callback, ())
            {
                with_world(lua, |w| {
                    w.push_log(
                        MessageType::Error,
                        crate::runtime::ctx::lua_error_message(&e),
                    )
                });
            }
            Ok(())
        })
        .map_err(|e| ScriptError(e.to_string()))?;
    with_world(lua, |w| {
        w.scheduler.schedule(
            Queue::Task,
            0.0,
            Job::Call {
                func: display,
                args: Vec::new(),
                legacy_since: None,
            },
        );
    });
    Ok(())
}

const NOTIFICATIONS_FLAG: &str = "RookNotifications";

fn require_notifications(lua: &Lua, a: &Args) -> ApiResult<()> {
    a.check_declared(lua)?;
    let on = with_world(lua, |w| {
        w.fast_flags
            .get(NOTIFICATIONS_FLAG)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    });
    if on || caller_is_core(lua) {
        return Ok(());
    }
    let (owner, name) = a.member();
    Err(ScriptError(format!("{owner}:{name} is not yet enabled!")))
}

fn send_notification(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_notifications(lua, a)?;
    let LuaValue::Table(info) = a.get(0) else {
        return Err(a.wrong(0, "table"));
    };
    let notification = parse_notification(info)?;
    let has_display = notification.on_display.is_some();
    let queued = with_world(lua, |w| {
        w.is_client.then(|| w.gui_service.queue(notification))
    });
    let Some(id) = queued else {
        return Outcome::ret(lua, String::new());
    };
    if has_display {
        schedule_display(lua, &id)?;
    }
    Outcome::ret(lua, id)
}

fn dismiss_notification(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_notifications(lua, a)?;
    let id = a.string(0)?;
    let dismissed = with_world(lua, |w| {
        if w.is_client {
            w.gui_service.dismiss(&id)
        } else {
            None
        }
    });
    let Some(notification) = dismissed else {
        return Outcome::ret(lua, false);
    };
    if let Some(callback) = notification.on_dismiss {
        call_callback(lua, callback, Vec::new())?;
    }
    Outcome::ret(lua, true)
}

fn add_selection_parent(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let parent = live_instance(lua, a, 1, "selectionParent")?;
    with_world(lua, |w| {
        if w.is_client {
            w.gui_service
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
            w.gui_service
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
            w.gui_service.selection_groups.remove(&name);
        }
    });
    Outcome::ret(lua, ())
}
