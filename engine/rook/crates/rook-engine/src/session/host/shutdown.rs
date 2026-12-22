use std::time::{Duration, Instant};

use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloseReason {
    #[default]
    Unknown,
    RobloxMaintenance,
    DeveloperShutdown,
    DeveloperUpdate,
    ServerEmpty,
    OutOfMemory,
    Moderation,
}

impl CloseReason {
    pub fn value(self) -> u32 {
        self as u32
    }
}

#[derive(Debug)]
pub(super) struct Shutdown {
    bound: rook_lua::Closing,
    limit: Duration,
    server_time: f64,
    real_time: Instant,
}

impl ServerHost {
    pub fn begin_close(&mut self, reason: CloseReason, limit: Duration) {
        if self.shutdown.is_some() {
            return;
        }
        let real_time = Instant::now() + limit;
        let server_time = self.server.now() + limit.as_secs_f64();
        let rt = self.server.runtime();
        let bound = rt.start_closing(reason.value(), real_time);
        self.shutdown = Some(Shutdown {
            bound,
            limit,
            server_time,
            real_time,
        });
        let players: Vec<InstanceId> = self.clients.iter().filter_map(|c| c.player).collect();
        for player in players {
            self.leave(player);
        }
    }

    pub fn is_closing(&self) -> bool {
        self.shutdown.is_some()
    }

    pub fn waits_to_close(&mut self) -> bool {
        let now = self.server.now();
        let lockstep = self.lockstep;
        let Some(shutdown) = &mut self.shutdown else {
            return false;
        };
        let in_time =
            now + 1e-9 < shutdown.server_time && (lockstep || Instant::now() < shutdown.real_time);
        in_time && self.server.runtime().unfinished(&mut shutdown.bound) > 0
    }

    pub fn finish_close(&mut self) -> usize {
        let Some(shutdown) = &mut self.shutdown else {
            return 0;
        };
        let rt = self.server.runtime();
        let unfinished = rt.unfinished(&mut shutdown.bound);
        if unfinished > 0 {
            let functions = if unfinished == 1 {
                "function"
            } else {
                "functions"
            };
            rt.world_mut().push_log(
                rook_lua::MessageType::Warning,
                format!(
                    "The server closed with {unfinished} BindToClose {functions} still running after {} s",
                    shutdown.limit.as_secs_f64()
                ),
            );
        }
        self.server.fire_close();
        unfinished
    }
}
