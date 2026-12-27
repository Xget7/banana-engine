use mlua::{Function, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::platform::named_item;
use crate::api::instance::{push_instance, set_runtime_property};
use crate::runtime::ctx::{ApiResult, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::world::Job;
use crate::services_area::SERVICES;
use crate::types::datetime::LDateTime;

#[derive(Debug, Clone)]
pub struct CaptureFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl CaptureFrame {
    pub fn fits(width: u32, height: u32) -> bool {
        const MAX_SIDE: u32 = 8192;
        const MAX_PIXELS: u64 = 7680 * 4320;
        (1..=MAX_SIDE).contains(&width)
            && (1..=MAX_SIDE).contains(&height)
            && u64::from(width) * u64::from(height) <= MAX_PIXELS
    }

    fn is_valid(&self) -> bool {
        Self::fits(self.width, self.height)
            && self.pixels.len() as u64 == u64::from(self.width) * u64::from(self.height) * 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRequest {
    pub id: u64,
    pub screen_gui: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Captures {
    pub enabled: bool,
    pub(crate) outbox: Vec<CaptureRequest>,
    held: Vec<CaptureRequest>,
    waiting: FxHashMap<u64, Function>,
    pub(crate) made: Vec<InstanceId>,
    next: u64,
}

impl Captures {
    fn add(&mut self, func: Function, screen_gui: bool) -> CaptureRequest {
        self.next += 1;
        self.waiting.insert(self.next, func);
        CaptureRequest {
            id: self.next,
            screen_gui,
        }
    }

    pub(crate) fn enable(&mut self, on: bool) {
        self.enabled = on;
        if on {
            self.outbox.append(&mut self.held);
        }
    }
}

pub(crate) fn request(lua: &Lua, func: Function, screen_gui: bool) -> ApiResult<()> {
    let refuse_later = lua.create_function(|lua, ()| {
        for request in with_world(lua, |w| std::mem::take(&mut w.area[SERVICES].captures.held)) {
            deliver(lua, request.id, None);
        }
        Ok(())
    })?;
    let refused = with_world(lua, |w| {
        if w.area[SERVICES].captures.enabled {
            let request = w.area[SERVICES].captures.add(func, screen_gui);
            w.area[SERVICES].captures.outbox.push(request);
        } else if w.scheduler.frame() == 0 {
            let request = w.area[SERVICES].captures.add(func, screen_gui);
            w.area[SERVICES].captures.held.push(request);
            let job = Job::Call {
                func: refuse_later,
                args: Vec::new(),
                legacy_since: None,
            };
            w.scheduler.schedule(Queue::Task, 0.0, job);
        } else {
            return Some(func);
        }
        None
    });
    match refused {
        Some(func) => answer(lua, func, LuaValue::Nil),
        None => Ok(()),
    }
}

fn answer(lua: &Lua, func: Function, capture: LuaValue) -> ApiResult<()> {
    let item = if capture.is_nil() {
        "NoDeviceSupport"
    } else {
        "Success"
    };
    let result = named_item(lua, "ScreenshotCaptureResult", item)?;
    with_world(lua, |w| {
        w.scheduler.defer(Job::Call {
            func,
            args: vec![result, capture],
            legacy_since: None,
        });
    });
    Ok(())
}

fn screenshot(lua: &Lua) -> ApiResult<LuaValue> {
    let id = with_world(lua, |w| {
        let id = w.dom.create_by_name("ScreenshotCapture");
        if let Ok(id) = id {
            w.area[SERVICES].captures.made.push(id);
        }
        id
    })
    .map_err(|e| mlua::Error::runtime(e.to_string()))?;
    let capture = push_instance(lua, id)?;
    let taken = lua.create_userdata(LDateTime::now())?;
    set_runtime_property(lua, id, "CaptureTime", LuaValue::UserData(taken))?;
    Ok(LuaValue::UserData(capture))
}

pub(crate) fn deliver(lua: &Lua, request: u64, frame: Option<&CaptureFrame>) {
    let Some(func) = with_world(lua, |w| w.area[SERVICES].captures.waiting.remove(&request)) else {
        return;
    };
    let capture = if frame.is_some_and(CaptureFrame::is_valid) {
        screenshot(lua)
    } else {
        Ok(LuaValue::Nil)
    };
    let answered = capture.and_then(|capture| answer(lua, func, capture));
    if let Err(error) = answered {
        tracing::warn!("delivering a screenshot failed: {error:?}");
    }
}
