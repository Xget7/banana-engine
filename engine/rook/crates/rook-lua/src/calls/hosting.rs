use std::io;
use std::path::Path;
use std::time::Instant;

use mlua::prelude::LuaThreadStatus as ThreadStatus;
use rook_dom::InstanceId;

use crate::Runtime;
use crate::runtime::threads::{drain_deferred, spawn, stopped_function, stopped_thread, watchdog};

#[derive(Debug, Default)]
pub struct Closing {
    running: Vec<mlua::Thread>,
    never_started: usize,
}

impl Runtime {
    pub fn keep_data_stores(&self, dir: &Path) -> io::Result<()> {
        crate::api::methods::web::data_stores::keep(&self.lua, dir)
    }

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
    pub fn leave_text_channels(&self, player: InstanceId) {
        let left: Vec<InstanceId> = {
            let w = self.world();
            let dom = &w.dom;
            let Some(user) = dom.number_property(player, "UserId") else {
                return;
            };
            let is_user = |id: InstanceId| dom.number_property(id, "UserId") == Some(user);
            let still_here = (dom.find_service("Players"))
                .is_some_and(|players| dom.children(players).iter().any(|&id| is_user(id)));
            if still_here {
                return;
            }
            let Some(chat) = dom.find_service("TextChatService") else {
                return;
            };
            (dom.descendants(chat).into_iter())
                .filter(|&id| dom.is_a(id, "TextSource") && is_user(id))
                .collect()
        };
        for source in left {
            self.destroy(source);
        }
    }
}
