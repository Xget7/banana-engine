use std::time::Instant;

use crate::Runtime;
use crate::runtime::threads::{drain_deferred, spawn, stopped_function, stopped_thread, watchdog};
use mlua::prelude::LuaThreadStatus as ThreadStatus;

#[derive(Debug, Default)]
pub struct Closing {
    running: Vec<mlua::Thread>,
    never_started: usize,
}

impl Runtime {
    pub fn start_closing(&self, reason: u32, deadline: Instant) -> Closing {
        let bound = (self.lua)
            .named_registry_value::<Option<Vec<mlua::Function>>>("rook.bind_to_close")
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut closing = Closing::default();
        for function in bound {
            if stopped_function(&self.lua, &function) {
                continue;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let Ok(reason) = self.push_enum_item("CloseReason", reason) else {
                continue;
            };
            if left.is_zero() {
                closing.never_started += 1;
                continue;
            }
            watchdog::guarded(self.timeout.get().min(left), self.heap_limit.get(), || {
                closing.running.extend(spawn(&self.lua, function, reason));
                drain_deferred(&self.lua);
            });
        }
        closing
    }

    pub fn unfinished(&self, closing: &mut Closing) -> usize {
        closing.running.retain(|thread| {
            thread.status() == ThreadStatus::Resumable && !stopped_thread(&self.lua, thread)
        });
        closing.running.len() + closing.never_started
    }
}
