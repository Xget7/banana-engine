use std::any::Any;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut, Range};
use std::sync::OnceLock;

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::PropertyId;
use rook_types::Value;

use crate::api::methods::RawMethod;
use crate::api::methods::content::assets::AssetModel;
use crate::api::methods::instances::scene_analysis::AnimationClipReport;
use crate::api::methods::worn_slots::Slot;
use crate::runtime::ctx::ApiResult;
use crate::runtime::signal::ConnectionId;
use crate::runtime::world::World;

pub trait AreaData: Any + std::fmt::Debug {
    fn held(&self, dom: &Dom) -> Vec<InstanceId>;
    fn forget(&mut self, id: InstanceId);
}

#[derive(Debug)]
pub struct AreaState(Vec<Box<dyn AreaData>>);

impl AreaState {
    pub fn new(dom: &mut Dom) -> Self {
        Self(
            all()
                .filter_map(|area| area.state)
                .map(|state| state(dom))
                .collect(),
        )
    }

    pub fn held(&self, dom: &Dom) -> Vec<InstanceId> {
        self.0.iter().flat_map(|area| area.held(dom)).collect()
    }

    pub fn forget(&mut self, id: InstanceId) {
        for area in &mut self.0 {
            area.forget(id);
        }
    }
}

#[derive(Debug)]
pub struct Key<T>(PhantomData<fn() -> T>);

impl<T> Key<T> {
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for Key<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: AreaData> Index<Key<T>> for AreaState {
    type Output = T;

    fn index(&self, _: Key<T>) -> &T {
        (self.0.iter())
            .find_map(|area| (&**area as &dyn Any).downcast_ref())
            .expect("the area's state")
    }
}

impl<T: AreaData> IndexMut<Key<T>> for AreaState {
    fn index_mut(&mut self, _: Key<T>) -> &mut T {
        (self.0.iter_mut())
            .find_map(|area| (&mut **area as &mut dyn Any).downcast_mut())
            .expect("the area's state")
    }
}

#[derive(Debug)]
pub struct Moving {
    pub weld: Option<InstanceId>,
    pub after: Box<dyn Any>,
}

pub type PropertyWrite =
    fn(&mut World, InstanceId, &str, &Value) -> Option<Option<Result<(), DomError>>>;
pub type BeforeScaleWrite = fn(&Lua, InstanceId, &str, &mut Value) -> Option<Box<dyn Any>>;
pub type WriteCharacter = fn(&Lua, InstanceId, &str, &Value) -> Option<ApiResult<()>>;
pub type Moved = fn(&Lua, InstanceId, Box<dyn Any>) -> Result<(), DomError>;

pub type State = fn(&mut Dom) -> Box<dyn AreaData>;
pub type OnceHeard = fn(&mut World, &[Range<u64>]) -> Vec<(InstanceId, &'static str)>;
pub type LookArrived = fn(&Lua, u64, Slot, i64, AssetModel);

#[derive(Debug)]
pub struct Area {
    pub init: fn(),
    pub install: fn(&Lua) -> mlua::Result<()>,
    pub state: Option<State>,
    pub member: fn(&str, &str) -> Option<RawMethod>,
    pub luau_source: fn(&str, &str) -> Option<&'static str>,
    pub only_checks_arguments: fn(&str, &str) -> bool,
    pub property_get: fn(&World, InstanceId, &str) -> Option<Value>,
    pub property_derived: fn(&World, InstanceId, &str) -> Option<Value>,
    pub property_set: PropertyWrite,
    pub property_set_late: PropertyWrite,
    pub body_colors_written: fn(&mut Dom, InstanceId) -> Result<(), DomError>,
    pub read_refusal: fn(&World, InstanceId, Option<PropertyId>) -> Option<&'static str>,
    pub keeps_read: fn(&Dom, InstanceId) -> bool,
    pub before_scale_write: BeforeScaleWrite,
    pub jump_request: fn(&Lua, InstanceId, &str, &Value) -> Option<InstanceId>,
    pub after_scale_write: fn(&Lua, &dyn Any) -> ApiResult<()>,
    pub write_character: WriteCharacter,
    pub grip_written: fn(&mut World, InstanceId) -> Result<(), DomError>,
    pub moving: fn(&Lua, InstanceId, Option<InstanceId>) -> Moving,
    pub moved_dom: fn(&mut Dom, InstanceId) -> Result<(), DomError>,
    pub moved: Moved,
    pub destroying: fn(&Lua, InstanceId) -> Option<InstanceId>,
    pub hears_hold: fn(&Dom, InstanceId, InstanceId) -> bool,
    pub holds_pins: fn(&Dom, InstanceId, PropertyId) -> bool,
    pub resets_pins: fn(&Dom, InstanceId, PropertyId) -> bool,
    pub retire_mice: fn(&mut World, InstanceId),
    pub equipped_mouse: fn(&Lua, InstanceId) -> Option<InstanceId>,
    pub destroyed: fn(&mut World, InstanceId),
    pub freed: fn(&Lua, InstanceId) -> mlua::Result<()>,
    pub stream_timeout: fn(&mut World, InstanceId, u64),
    pub loaded: fn(&mut World, &[InstanceId]),
    pub created: fn(&mut World, InstanceId),
    pub cloned: fn(&mut World, InstanceId),
    pub look_arrived: Option<LookArrived>,
    pub animation_loaded: fn(&mut World, i64, Option<&[u8]>),
    pub tool_holder: fn(&Dom, InstanceId) -> Option<InstanceId>,
    pub animation_memory: fn(&World) -> Vec<AnimationClipReport>,
    pub audio_memory: fn(&World) -> Vec<(InstanceId, u64)>,
    pub read: fn(&Lua, InstanceId, &str) -> ApiResult<Option<Value>>,
    pub before_write: fn(&Lua, InstanceId, &str) -> Option<Box<dyn Any>>,
    pub written: fn(&mut World, InstanceId, &mut dyn Any) -> Result<(), DomError>,
    pub write_heard: fn(&Lua, InstanceId, &str, &dyn Any, bool) -> ApiResult<()>,
    pub parent_written: fn(&mut World, InstanceId) -> Result<(), DomError>,
    pub disconnected: fn(&mut World, ConnectionId),
    pub before_script: fn(&World),
    pub before_tasks: fn(&Lua),
    pub before_simulation: fn(&Lua),
    pub note_change: fn(&mut World, u64),
    pub passed_unheard: fn(&mut World, Range<u64>),
    pub heard: fn(&Lua, &[Range<u64>]),
    pub unused: fn(&World) -> Vec<InstanceId>,
    pub before_trim: fn(&mut World),
    pub forgotten: fn(&mut World, InstanceId),
    pub service_made: fn(&mut World, &str, InstanceId) -> Result<(), DomError>,
    pub before_layout_read: fn(&Lua),
    pub font_arrived: fn(&Lua, &str),
    pub script_wrote: fn(&mut World, InstanceId, PropertyId) -> bool,
    pub quiet: fn(&World, u64) -> bool,
    pub events_once_heard: OnceHeard,
    pub losing_input: fn(&World, u64) -> Option<Box<dyn Any>>,
    pub lost_input: fn(&Lua, Box<dyn Any>),
    pub focus_moved: fn(&Lua, InstanceId),
}

impl Area {
    pub const NONE: Self = Self {
        init: || {},
        install: |_| Ok(()),
        state: None,
        member: |_, _| None,
        luau_source: |_, _| None,
        only_checks_arguments: |_, _| false,
        property_get: |_, _, _| None,
        property_derived: |_, _, _| None,
        property_set: |_, _, _, _| None,
        property_set_late: |_, _, _, _| None,
        body_colors_written: |_, _| Ok(()),
        read_refusal: |_, _, _| None,
        keeps_read: |_, _| false,
        before_scale_write: |_, _, _, _| None,
        jump_request: |_, _, _, _| None,
        after_scale_write: |_, _| Ok(()),
        write_character: |_, _, _, _| None,
        grip_written: |_, _| Ok(()),
        moving: |_, _, _| Moving {
            weld: None,
            after: Box::new(()),
        },
        moved_dom: |_, _| Ok(()),
        moved: |_, _, _| Ok(()),
        destroying: |_, _| None,
        hears_hold: |_, _, _| false,
        holds_pins: |_, _, _| false,
        resets_pins: |_, _, _| false,
        retire_mice: |_, _| {},
        equipped_mouse: |_, _| None,
        destroyed: |_, _| {},
        freed: |_, _| Ok(()),
        stream_timeout: |_, _, _| {},
        loaded: |_, _| {},
        created: |_, _| {},
        cloned: |_, _| {},
        look_arrived: None,
        animation_loaded: |_, _, _| {},
        tool_holder: |_, _| None,
        animation_memory: |_| Vec::new(),
        audio_memory: |_| Vec::new(),
        read: |_, _, _| Ok(None),
        before_write: |_, _, _| None,
        written: |_, _, _| Ok(()),
        write_heard: |_, _, _, _, _| Ok(()),
        parent_written: |_, _| Ok(()),
        disconnected: |_, _| {},
        before_script: |_| {},
        before_tasks: |_| {},
        before_simulation: |_| {},
        note_change: |_, _| {},
        passed_unheard: |_, _| {},
        heard: |_, _| {},
        unused: |_| Vec::new(),
        before_trim: |_| {},
        forgotten: |_, _| {},
        service_made: |_, _, _| Ok(()),
        before_layout_read: |_| {},
        font_arrived: |_, _| {},
        script_wrote: |_, _, _| false,
        quiet: |_, _| false,
        events_once_heard: |_, _| Vec::new(),
        losing_input: |_, _| None,
        lost_input: |_, _| {},
        focus_moved: |_, _| {},
    };
}

const MOST: usize = 4;

static AREAS: [OnceLock<&'static Area>; MOST] = [const { OnceLock::new() }; MOST];

pub fn register(area: &'static Area) {
    let slot = AREAS
        .iter()
        .find(|slot| std::ptr::eq(*slot.get_or_init(|| area), area));
    assert!(slot.is_some(), "no room for another area");
}

pub fn all() -> impl Iterator<Item = &'static Area> {
    AREAS.iter().map_while(|slot| slot.get().copied())
}

pub(crate) fn init() {
    all().for_each(|area| (area.init)());
}

pub(crate) fn member(owner: &str, name: &str) -> Option<RawMethod> {
    all().find_map(|area| (area.member)(owner, name))
}

pub fn only_checks_arguments(owner: &str, name: &str) -> bool {
    all().any(|area| (area.only_checks_arguments)(owner, name))
}

pub(crate) fn property_get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    all().find_map(|area| (area.property_get)(w, id, name))
}

pub(crate) fn property_derived(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    all().find_map(|area| (area.property_derived)(w, id, name))
}

pub(crate) fn property_set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Option<Result<(), DomError>>> {
    all().find_map(|area| (area.property_set)(w, id, name, value))
}

pub(crate) fn property_set_late(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Option<Result<(), DomError>>> {
    all().find_map(|area| (area.property_set_late)(w, id, name, value))
}

pub(crate) fn body_colors_written(dom: &mut Dom, id: InstanceId) -> Result<(), DomError> {
    all().try_for_each(|area| (area.body_colors_written)(dom, id))
}

pub(crate) fn read_refusal(
    w: &World,
    id: InstanceId,
    property: Option<PropertyId>,
) -> Option<&'static str> {
    all().find_map(|area| (area.read_refusal)(w, id, property))
}

pub(crate) fn keeps_read(dom: &Dom, id: InstanceId) -> bool {
    all().any(|area| (area.keeps_read)(dom, id))
}

pub(crate) fn before_scale_write(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &mut Value,
) -> Option<Box<dyn Any>> {
    all().find_map(|area| (area.before_scale_write)(lua, id, name, value))
}

pub(crate) fn after_scale_write(lua: &Lua, rescale: &dyn Any) -> ApiResult<()> {
    all().try_for_each(|area| (area.after_scale_write)(lua, rescale))
}

pub(crate) fn write_character(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<ApiResult<()>> {
    all().find_map(|area| (area.write_character)(lua, id, name, value))
}

pub(crate) fn jump_request(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<InstanceId> {
    all().find_map(|area| (area.jump_request)(lua, id, name, value))
}

pub(crate) fn grip_written(w: &mut World, id: InstanceId) -> Result<(), DomError> {
    all().try_for_each(|area| (area.grip_written)(w, id))
}

pub(crate) fn moving(
    lua: &Lua,
    id: InstanceId,
    parent: Option<InstanceId>,
) -> Vec<(&'static Area, Moving)> {
    all()
        .map(|area| (area, (area.moving)(lua, id, parent)))
        .collect()
}

pub(crate) fn moved_dom(dom: &mut Dom, id: InstanceId) -> Result<(), DomError> {
    all().try_for_each(|area| (area.moved_dom)(dom, id))
}

pub(crate) fn destroying(lua: &Lua, id: InstanceId) -> Vec<InstanceId> {
    all()
        .filter_map(|area| (area.destroying)(lua, id))
        .collect()
}

pub(crate) fn hears_hold(dom: &Dom, id: InstanceId, parent: InstanceId) -> bool {
    all().any(|area| (area.hears_hold)(dom, id, parent))
}

pub(crate) fn holds_pins(dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
    all().any(|area| (area.holds_pins)(dom, id, property))
}

pub(crate) fn resets_pins(dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
    all().any(|area| (area.resets_pins)(dom, id, property))
}

pub(crate) fn retire_mice(w: &mut World, id: InstanceId) {
    all().for_each(|area| (area.retire_mice)(w, id));
}

pub(crate) fn equipped_mouse(lua: &Lua, tool: InstanceId) -> Option<InstanceId> {
    all().find_map(|area| (area.equipped_mouse)(lua, tool))
}

pub(crate) fn destroyed(w: &mut World, id: InstanceId) {
    all().for_each(|area| (area.destroyed)(w, id));
}

pub(crate) fn freed(lua: &Lua, id: InstanceId) -> mlua::Result<()> {
    all().try_for_each(|area| (area.freed)(lua, id))
}

pub(crate) fn stream_timeout(w: &mut World, player: InstanceId, request: u64) {
    all().for_each(|area| (area.stream_timeout)(w, player, request));
}

pub fn loaded(w: &mut World, roots: &[InstanceId]) {
    all().for_each(|area| (area.loaded)(w, roots));
}

pub(crate) fn created(w: &mut World, id: InstanceId) {
    all().for_each(|area| (area.created)(w, id));
}

pub(crate) fn cloned(w: &mut World, root: InstanceId) {
    all().for_each(|area| (area.cloned)(w, root));
}

pub(crate) fn look_arrived(lua: &Lua, dressing: u64, slot: Slot, asset: i64, model: AssetModel) {
    if let Some(arrived) = all().find_map(|area| area.look_arrived) {
        arrived(lua, dressing, slot, asset, model);
    }
}

pub(crate) fn animation_loaded(w: &mut World, asset: i64, clip: Option<&[u8]>) {
    all().for_each(|area| (area.animation_loaded)(w, asset, clip));
}

pub fn tool_holder(dom: &Dom, tool: InstanceId) -> Option<InstanceId> {
    all().find_map(|area| (area.tool_holder)(dom, tool))
}

pub(crate) fn animation_memory(w: &World) -> Vec<AnimationClipReport> {
    all().flat_map(|area| (area.animation_memory)(w)).collect()
}

pub(crate) fn audio_memory(w: &World) -> Vec<(InstanceId, u64)> {
    all().flat_map(|area| (area.audio_memory)(w)).collect()
}

pub(crate) fn read(lua: &Lua, id: InstanceId, name: &str) -> ApiResult<Option<Value>> {
    all()
        .find_map(|area| (area.read)(lua, id, name).transpose())
        .transpose()
}

pub(crate) struct Written(Vec<(&'static Area, Box<dyn Any>)>);

pub(crate) fn before_write(lua: &Lua, id: InstanceId, name: &str) -> Written {
    Written(
        all()
            .filter_map(|area| Some((area, (area.before_write)(lua, id, name)?)))
            .collect(),
    )
}

impl Written {
    pub(crate) fn written(&mut self, w: &mut World, id: InstanceId) -> Result<(), DomError> {
        self.0
            .iter_mut()
            .try_for_each(|(area, before)| (area.written)(w, id, &mut **before))
    }

    pub(crate) fn heard(
        &self,
        lua: &Lua,
        id: InstanceId,
        name: &str,
        script: bool,
    ) -> ApiResult<()> {
        self.0
            .iter()
            .try_for_each(|(area, before)| (area.write_heard)(lua, id, name, &**before, script))
    }
}

pub(crate) fn parent_written(w: &mut World, id: InstanceId) -> Result<(), DomError> {
    all().try_for_each(|area| (area.parent_written)(w, id))
}

pub(crate) fn disconnected(w: &mut World, connection: ConnectionId) {
    all().for_each(|area| (area.disconnected)(w, connection));
}

pub(crate) fn before_script(w: &World) {
    all().for_each(|area| (area.before_script)(w));
}

pub(crate) fn before_tasks(lua: &Lua) {
    all().for_each(|area| (area.before_tasks)(lua));
}

pub(crate) fn before_simulation(lua: &Lua) {
    all().for_each(|area| (area.before_simulation)(lua));
}

pub(crate) fn note_change(w: &mut World, at: u64) {
    all().for_each(|area| (area.note_change)(w, at));
}

pub(crate) fn passed_unheard(w: &mut World, entries: &Range<u64>) {
    all().for_each(|area| (area.passed_unheard)(w, entries.clone()));
}

pub(crate) fn heard(lua: &Lua, entries: &[Range<u64>]) {
    all().for_each(|area| (area.heard)(lua, entries));
}

pub(crate) fn unused(w: &World) -> Vec<InstanceId> {
    all().flat_map(|area| (area.unused)(w)).collect()
}

pub(crate) fn before_trim(w: &mut World) {
    all().for_each(|area| (area.before_trim)(w));
}

pub(crate) fn forgotten(w: &mut World, id: InstanceId) {
    all().for_each(|area| (area.forgotten)(w, id));
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    all().try_for_each(|area| (area.install)(lua))
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    all().find_map(|area| (area.luau_source)(owner, name))
}

pub(crate) fn service_made(w: &mut World, name: &str, id: InstanceId) -> Result<(), DomError> {
    all().try_for_each(|area| (area.service_made)(w, name, id))
}

pub(crate) fn before_layout_read(lua: &Lua) {
    all().for_each(|area| (area.before_layout_read)(lua));
}

pub(crate) fn font_arrived(lua: &Lua, url: &str) {
    all().for_each(|area| (area.font_arrived)(lua, url));
}

pub(crate) fn script_wrote(w: &mut World, id: InstanceId, property: PropertyId) -> bool {
    let mut styled = false;
    for area in all() {
        styled |= (area.script_wrote)(w, id, property);
    }
    styled
}

pub(crate) fn quiet(w: &World, at: u64) -> bool {
    all().any(|area| (area.quiet)(w, at))
}

pub(crate) fn events_once_heard(
    w: &mut World,
    entries: &[Range<u64>],
) -> Vec<(InstanceId, &'static str)> {
    all()
        .flat_map(|area| (area.events_once_heard)(w, entries))
        .collect()
}

pub(crate) type LostInput = (&'static Area, Box<dyn Any>);

pub(crate) fn losing_input(w: &World, at: u64) -> Option<LostInput> {
    all().find_map(|area| Some((area, (area.losing_input)(w, at)?)))
}

pub(crate) fn lost_input(lua: &Lua, (area, lost): LostInput) {
    (area.lost_input)(lua, lost);
}

pub(crate) fn focus_moved(lua: &Lua, id: InstanceId) {
    all().for_each(|area| (area.focus_moved)(lua, id));
}
