use std::any::Any;
use std::ops::Range;
use std::rc::Rc;

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;
use rustc_hash::FxHashMap;

use crate::api::methods::gui::{dialog, drag, helpers, layouts, path2d, service, text, textbox};
use crate::api::methods::input::haptic::Haptics;
use crate::api::methods::{
    RawMethod, context_actions, controller, first, gui, input, input_actions, localization, style,
    user_settings,
};
use crate::runtime::area::{Area, AreaData, Key};
use crate::runtime::ctx::with_world;
use crate::runtime::world::{MessageType, World};
use crate::styles::{self, Styles};

pub const INTERFACE: Key<Interface> = Key::new();

type Entries = (String, Rc<Vec<localization::Entry>>);

#[derive(Debug, Default)]
pub struct Interface {
    pub(crate) styles: Styles,
    pub(crate) dialogs: dialog::Dialogs,
    pub(crate) drag_detectors: drag::DragDetectors,
    pub(crate) gui_service: service::State,
    pub(crate) layout_sorts: layouts::LayoutSorts,
    pub(crate) paths: path2d::Paths,
    pub(crate) controllers: controller::Controllers,
    pub(crate) localization: FxHashMap<InstanceId, Entries>,
    pub(crate) translators: FxHashMap<InstanceId, Option<InstanceId>>,
    pub(crate) topbar_transparency: FxHashMap<InstanceId, f32>,
    pub(crate) haptics: Haptics,
    pub(crate) fonts: FxHashMap<String, Vec<text::Waiting>>,
}

impl AreaData for Interface {
    fn held(&self, dom: &Dom) -> Vec<InstanceId> {
        let shown = self.gui_service.held().into_iter();
        (self.translators.values().flatten().copied())
            .chain(shown.filter(|&id| !dom.is_destroyed(id)))
            .collect()
    }

    fn forget(&mut self, id: InstanceId) {
        self.localization.remove(&id);
        self.translators.remove(&id);
        self.topbar_transparency.remove(&id);
        self.styles.forget(id);
        self.drag_detectors.forget(id);
        self.layout_sorts.forget(id);
        self.paths.forget(id);
        self.gui_service.forget(id);
        self.controllers.forget(id);
        self.haptics.forget(id);
    }
}

pub(crate) static AREA: Area = Area {
    state: Some(|_| Box::new(Interface::default())),
    install,
    member,
    luau_source,
    property_get,
    disconnected: |w, connection| {
        (w.area[INTERFACE].drag_detectors).forget_connection(connection);
    },
    note_change,
    heard,
    forgotten,
    service_made,
    before_layout_read: |lua| _ = layouts::refresh(lua, None, false),
    font_arrived: text::deliver,
    script_wrote: |w, id, property| {
        (w.area[INTERFACE].styles).script_wrote(id, property);
        w.styled.remove(id, property)
    },
    quiet: |w, at| w.area[INTERFACE].styles.is_quiet(at),
    events_once_heard,
    losing_input,
    lost_input,
    focus_moved,
    ..Area::NONE
};

fn install(lua: &Lua) -> mlua::Result<()> {
    helpers::install(lua)?;
    layouts::install(lua)?;
    text::install(lua)?;
    gui::text_chat::install(lua)
}

fn member(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            style::native,
            controller::native,
            gui::native,
            input::native,
            input_actions::native,
            context_actions::native,
            user_settings::native,
            localization::native,
        ],
        owner,
        name,
    )
}

fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(
        &[context_actions::luau_source, gui::luau_source],
        owner,
        name,
    )
}

fn property_get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    match name {
        "ViewportDisplaySize" | "PreferredTextSize" | "ReducedMotionEnabled"
            if w.dom.class_name(id) == "GuiService" =>
        {
            styles::conditions::gui_property(w, name)
        }
        _ => None,
    }
}

fn note_change(w: &mut World, at: u64) {
    if let Some(change) = w.dom.journal().get(at) {
        w.area[INTERFACE].layout_sorts.note_change(&w.dom, change);
    }
}

fn heard(lua: &Lua, entries: &[Range<u64>]) {
    let end = entries.last().map_or(0, |range| range.end);
    with_world(lua, |w| w.area[INTERFACE].styles.forget_quiet(end));
}

fn forgotten(w: &mut World, id: InstanceId) {
    for dialog in w.area[INTERFACE].dialogs.forget(id) {
        if dialog != id && w.dom.get(dialog).is_some() && !w.dom.is_destroyed(dialog) {
            let _ = (w.dom).set_property_by_name(dialog, "InUse", Value::Bool(false));
        }
    }
}

fn service_made(w: &mut World, name: &str, id: InstanceId) -> Result<(), DomError> {
    match name {
        "ControllerService" => controller::ensure_humanoid_controller(w, id),
        _ => Ok(()),
    }
}

fn events_once_heard(w: &mut World, entries: &[Range<u64>]) -> Vec<(InstanceId, &'static str)> {
    let mut edited = Vec::new();
    for range in entries {
        let styles = &mut w.area[INTERFACE].styles;
        for base in styles.edited_rule_lists(&w.dom, range.start, range.end) {
            if !edited.contains(&(base, "StyleRulesChanged")) {
                edited.push((base, "StyleRulesChanged"));
            }
        }
    }
    edited
}

fn losing_input(w: &World, at: u64) -> Option<Box<dyn Any>> {
    let lost = input_actions::note_change(w, w.dom.journal().get(at)?)?;
    Some(Box::new(lost))
}

fn lost_input(lua: &Lua, lost: Box<dyn Any>) {
    if let Ok(lost) = lost.downcast() {
        input_actions::apply(lua, *lost);
    }
}

fn focus_moved(lua: &Lua, id: InstanceId) {
    if textbox::focused(lua) != Some(id) {
        return;
    }
    if let Err(e) = textbox::release(lua, false, LuaValue::Nil, false) {
        with_world(lua, |w| w.push_log(MessageType::Error, e.to_string()));
    }
}

pub trait InterfaceWorld {
    fn note_style_changes(&mut self);
    fn mouse_freed(&self) -> bool;
}

impl InterfaceWorld for World {
    fn note_style_changes(&mut self) {
        self.area[INTERFACE].styles.note_changes(&self.dom);
    }

    fn mouse_freed(&self) -> bool {
        let shown = &self.area[INTERFACE].gui_service;
        shown.emotes_menu_open || shown.inspect_menu.is_some() || self.gui.modal_shown(&self.dom)
    }
}
