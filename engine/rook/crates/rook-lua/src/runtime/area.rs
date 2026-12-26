use std::any::Any;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};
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
use crate::runtime::world::World;

pub trait AreaData: Any + std::fmt::Debug {
    fn held(&self, dom: &Dom) -> Vec<InstanceId>;
    fn forget(&mut self, id: InstanceId);
}

#[derive(Debug)]
struct NoData;

impl AreaData for NoData {
    fn held(&self, _: &Dom) -> Vec<InstanceId> {
        Vec::new()
    }

    fn forget(&mut self, _: InstanceId) {}
}

#[derive(Debug)]
pub struct AreaState(Box<dyn AreaData>);

impl AreaState {
    pub fn new(dom: &Dom) -> Self {
        Self((current().state)(dom))
    }

    pub fn held(&self, dom: &Dom) -> Vec<InstanceId> {
        self.0.held(dom)
    }

    pub fn forget(&mut self, id: InstanceId) {
        self.0.forget(id);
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
        (&*self.0 as &dyn Any)
            .downcast_ref()
            .expect("the area's state")
    }
}

impl<T: AreaData> IndexMut<Key<T>> for AreaState {
    fn index_mut(&mut self, _: Key<T>) -> &mut T {
        (&mut *self.0 as &mut dyn Any)
            .downcast_mut()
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
pub type Moved = fn(&Lua, InstanceId, Box<dyn Any>) -> Result<(), DomError>;

#[derive(Debug)]
pub struct Area {
    pub init: fn(),
    pub state: fn(&Dom) -> Box<dyn AreaData>,
    pub member: fn(&str, &str) -> Option<RawMethod>,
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
    pub look_arrived: fn(&Lua, u64, Slot, i64, AssetModel),
    pub animation_loaded: fn(&mut World, i64, Option<&[u8]>),
    pub tool_holder: fn(&Dom, InstanceId) -> Option<InstanceId>,
    pub animation_memory: fn(&World) -> Vec<AnimationClipReport>,
}

static AREA: OnceLock<&'static Area> = OnceLock::new();

pub fn register(area: &'static Area) {
    let _ = AREA.set(area);
}

pub fn current() -> &'static Area {
    AREA.get().copied().unwrap_or(&NONE)
}

static NONE: Area = Area {
    init: || {},
    state: |_| Box::new(NoData),
    member: |_, _| None,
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
    look_arrived: |_, _, _, _, _| {},
    animation_loaded: |_, _, _| {},
    tool_holder: |_, _| None,
    animation_memory: |_| Vec::new(),
};
