mod captures;
mod contacts;
mod jumps;
mod paths;
mod search;
mod terrain;
mod transitions;

use crate::Runtime;
use crate::characters_area::prelude::*;
use crate::runtime::scheduler::{Clock, Queue};
use crate::runtime::world::MessageType;
use rook_dom::Dom;

fn step(rt: &Runtime) {
    let dt = rt.world_mut().scheduler.begin_frame();
    rt.render_step(dt);
    rt.restyle();
    rt.resume_due(Queue::Legacy);
    rt.step_run_service_animation(dt);
    rt.step_animations(dt);
    rt.step_run_service_simulation(dt);
    let rs = rt.world().dom.find_service("RunService");
    if let Some(rs) = rs {
        rt.fire_event(rs, "Heartbeat", dt);
        rt.drain_deferred();
    }
    rt.resume_due(Queue::Task);
    let mut world = rt.world_mut();
    let world = &mut *world;
    world.physics.write_terrain(&mut world.dom);
}

fn run(prelude: &str, script: &str, frames: u32) -> Vec<String> {
    run_in(Dom::new(), prelude, script, frames)
}

fn run_in(dom: Dom, prelude: &str, script: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        &format!("{prelude}\n{script}\nprint('done')"),
        None,
    )
    .unwrap();
    for _ in 0..frames {
        step(&rt);
    }
    rt.take_log()
        .into_iter()
        .map(|e| match e.kind {
            MessageType::Error => format!("ERR {}", e.message),
            _ => e.message,
        })
        .collect()
}

fn scene(prelude: &str, script: &str, frames: u32) {
    let out = run(prelude, script, frames);
    assert_eq!(out, ["done"], "\nscript:\n{script}");
}

#[test]
fn empty_cutoff_accepts_writes_and_still_reads_zero() {
    super::expect(
        r#"
        local service = game:GetService("PathfindingService")
        print(service.EmptyCutoff)
        for _, value in { 0.5, -1, 100, "abc" } do
            print(pcall(function() service.EmptyCutoff = value end), service.EmptyCutoff)
        end
        "#,
        0,
        &["0", "true 0", "true 0", "true 0", "true 0"],
    );
}
