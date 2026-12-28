use crate::characters_area::AT;
use mlua::{Lua, Thread, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Vector3;
use rustc_hash::FxHashMap;

use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::convert::from_lua_vector;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::scheduler::Queue;
use crate::runtime::world::{Job, WaitKind};

#[derive(Debug)]
struct Request {
    position: Vector3,
    timeout: f64,
    thread: Thread,
    epoch: Option<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct StreamRequests {
    next_id: u64,
    pending: FxHashMap<InstanceId, Vec<(u64, Request)>>,
}

impl StreamRequests {
    pub(crate) fn waiting(&self, player: InstanceId) -> Vec<(u64, Thread, Option<u64>)> {
        (self.pending.get(&player).into_iter().flatten())
            .map(|(id, request)| (*id, request.thread.clone(), request.epoch))
            .collect()
    }

    fn add(&mut self, player: InstanceId, request: Request) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.pending.entry(player).or_default().push((id, request));
        id
    }

    pub(crate) fn finish(&mut self, player: InstanceId, id: u64) {
        let Some(list) = self.pending.get_mut(&player) else {
            return;
        };
        let before = list.len();
        list.retain(|(pending, _)| *pending != id);
        if list.len() != before && list.is_empty() {
            self.pending.remove(&player);
        }
    }

    pub(crate) fn forget(&mut self, player: InstanceId) {
        self.pending.remove(&player);
    }

    pub(crate) fn of(&self, player: InstanceId) -> Vec<(Vector3, f64)> {
        self.pending
            .get(&player)
            .map(|list| {
                list.iter()
                    .map(|(_, request)| (request.position, request.timeout))
                    .collect()
            })
            .unwrap_or_default()
    }
}

pub(super) fn request_stream_around_async(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let position = match a.get(0) {
        LuaValue::Vector(v) => from_lua_vector(*v),
        _ => return Err(a.cast_error(0, "Vector3")),
    };
    let timeout = match a.get(1) {
        LuaValue::Nil => 0.0,
        LuaValue::Boolean(b) => f64::from(u8::from(*b)),
        v => number_of(v).ok_or_else(|| a.cast_error(1, "double"))?,
    };
    let thread = lua.current_thread();
    let epoch = crate::runtime::threads::next_epoch(lua, &thread);
    let request = Request {
        position,
        timeout,
        thread: thread.clone(),
        epoch,
    };
    let id = with_world(lua, |w| -> Result<Option<u64>, ScriptError> {
        if w.dom.is_destroyed(this) || w.dom.parent(this).is_none() {
            return Ok(None);
        }
        let streaming = w
            .dom
            .find_service("Workspace")
            .and_then(|ws| w.dom.bool_property(ws, "StreamingEnabled"))
            .unwrap_or(false);
        if !streaming {
            return Err(ScriptError(
                "Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync".into(),
            ));
        }
        Ok(Some(w.area[AT].stream_requests.add(this, request)))
    })?;
    let Some(id) = id else {
        return Outcome::ret(lua, ());
    };
    if timeout > 0.0 && timeout.is_finite() {
        with_world(lua, |w| {
            w.scheduler.schedule(
                Queue::Task,
                timeout,
                Job::Resume {
                    thread,
                    args: Vec::new(),
                    wait: WaitKind::StreamTimeout(this, id),
                    epoch,
                },
            );
        });
    }
    Ok(Outcome::Yield)
}
