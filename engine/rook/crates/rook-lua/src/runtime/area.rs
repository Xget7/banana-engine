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

pub(crate) trait AreaData: Any + std::fmt::Debug {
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
pub(crate) struct AreaState(Box<dyn AreaData>);

impl AreaState {
    pub(crate) fn new(dom: &Dom) -> Self {
        Self((current().state)(dom))
    }

    pub(crate) fn held(&self, dom: &Dom) -> Vec<InstanceId> {
        self.0.held(dom)
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.0.forget(id);
    }
}

pub(crate) struct Key<T>(PhantomData<fn() -> T>);

impl<T> Key<T> {
    pub(crate) const fn new() -> Self {
        Self(PhantomData)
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

pub(crate) struct Moving {
    pub(crate) weld: Option<InstanceId>,
    pub(crate) after: Box<dyn Any>,
}

pub(crate) struct Area {
    pub(crate) init: fn(),
    pub(crate) state: fn(&Dom) -> Box<dyn AreaData>,
    pub(crate) member: fn(&str, &str) -> Option<RawMethod>,
    pub(crate) only_checks_arguments: fn(&str, &str) -> bool,
    pub(crate) property_get: fn(&World, InstanceId, &str) -> Option<Value>,
    pub(crate) property_derived: fn(&World, InstanceId, &str) -> Option<Value>,
    pub(crate) property_set:
        fn(&mut World, InstanceId, &str, &Value) -> Option<Option<Result<(), DomError>>>,
    pub(crate) property_set_late:
        fn(&mut World, InstanceId, &str, &Value) -> Option<Option<Result<(), DomError>>>,
    pub(crate) body_colors_written: fn(&mut Dom, InstanceId) -> Result<(), DomError>,
    pub(crate) read_refusal: fn(&World, InstanceId, Option<PropertyId>) -> Option<&'static str>,
    pub(crate) keeps_read: fn(&Dom, InstanceId) -> bool,
    pub(crate) before_scale_write: fn(&Lua, InstanceId, &str, &mut Value) -> Option<Box<dyn Any>>,
    pub(crate) jump_request: fn(&Lua, InstanceId, &str, &Value) -> Option<InstanceId>,
    pub(crate) after_scale_write: fn(&Lua, &dyn Any) -> ApiResult<()>,
    pub(crate) grip_written: fn(&mut World, InstanceId) -> Result<(), DomError>,
    pub(crate) moving: fn(&Lua, InstanceId, Option<InstanceId>) -> Moving,
    pub(crate) moved_dom: fn(&mut Dom, InstanceId) -> Result<(), DomError>,
    pub(crate) moved: fn(&Lua, InstanceId, Box<dyn Any>) -> Result<(), DomError>,
    pub(crate) destroying: fn(&Lua, InstanceId) -> Option<InstanceId>,
    pub(crate) hears_hold: fn(&Dom, InstanceId, InstanceId) -> bool,
    pub(crate) holds_pins: fn(&Dom, InstanceId, PropertyId) -> bool,
    pub(crate) resets_pins: fn(&Dom, InstanceId, PropertyId) -> bool,
    pub(crate) retire_mice: fn(&mut World, InstanceId),
    pub(crate) equipped_mouse: fn(&Lua, InstanceId) -> Option<InstanceId>,
    pub(crate) destroyed: fn(&mut World, InstanceId),
    pub(crate) freed: fn(&Lua, InstanceId) -> mlua::Result<()>,
    pub(crate) stream_timeout: fn(&mut World, InstanceId, u64),
    pub(crate) loaded: fn(&mut World, &[InstanceId]),
    pub(crate) created: fn(&mut World, InstanceId),
    pub(crate) cloned: fn(&mut World, InstanceId),
    pub(crate) look_arrived: fn(&Lua, u64, Slot, i64, AssetModel),
    pub(crate) animation_loaded: fn(&mut World, i64, Option<&[u8]>),
    pub(crate) tool_holder: fn(&Dom, InstanceId) -> Option<InstanceId>,
    pub(crate) animation_memory: fn(&World) -> Vec<AnimationClipReport>,
}

static AREA: OnceLock<&'static Area> = OnceLock::new();

pub(crate) fn register(area: &'static Area) {
    let _ = AREA.set(area);
}

pub(crate) fn current() -> &'static Area {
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
