use crate::runtime::scheduler::Queue;
use crate::{MessageType, Runtime};

pub fn finish(rt: &Runtime, frames: u32, extra: fn(&Runtime, f64)) -> Vec<String> {
    // The scripts count as started from a Heartbeat handler, so that frame
    // still delivers what they logged.
    if frames > 0 {
        rt.deliver_messages();
    }
    for _ in 0..frames {
        step(rt, extra);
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

pub fn step(rt: &Runtime, extra: fn(&Runtime, f64)) {
    let dt = rt.world_mut().scheduler.begin_frame();
    rt.render_step(dt);
    rt.restyle();
    rt.resume_due(Queue::Legacy);
    rt.step_run_service_animation(dt);
    extra(rt, dt);
    rt.step_run_service_simulation(dt);
    rt.step_heartbeat(dt);
    rt.step_tweens();
}
