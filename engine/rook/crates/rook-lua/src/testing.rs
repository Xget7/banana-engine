use crate::runtime::scheduler::Queue;
use crate::{MessageType, Runtime};

#[derive(Debug, Clone, Copy)]
pub struct Hooks {
    pub rendered: fn(&Runtime),
    pub simulating: fn(&Runtime, f64),
}

impl Hooks {
    pub const NONE: Self = Self {
        rendered: |_| {},
        simulating: |_, _| {},
    };
}

pub fn finish(rt: &Runtime, frames: u32, hooks: Hooks) -> Vec<String> {
    if frames > 0 {
        rt.deliver_messages();
    }
    for _ in 0..frames {
        step(rt, hooks);
    }
    rt.take_log()
        .into_iter()
        .map(|e| match e.kind {
            MessageType::Error => format!("ERR {}", e.message),
            MessageType::Warning => format!("WARN {}", e.message),
            _ => e.message,
        })
        .collect()
}

pub fn step(rt: &Runtime, hooks: Hooks) {
    let dt = rt.world_mut().scheduler.begin_frame();
    rt.render_step(dt);
    (hooks.rendered)(rt);
    rt.resume_due(Queue::Legacy);
    rt.step_run_service_animation(dt);
    (hooks.simulating)(rt, dt);
    rt.step_run_service_simulation(dt);
    rt.step_heartbeat(dt);
    rt.step_tweens();
}
