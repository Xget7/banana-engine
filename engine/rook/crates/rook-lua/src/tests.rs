use super::*;
use crate::characters_area::prelude::*;
use crate::runtime::scheduler::Queue;

/// Run `source` as a script, step `frames` 60 Hz frames, and return the
/// output lines (errors prefixed with `ERR `, warnings with `WARN `).
fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

/// [`run`], as Roblox's own code: a script that came compiled.
fn run_core(source: &str, frames: u32) -> Vec<String> {
    run_compiled(source, frames, true)
}

fn run_compiled(source: &str, frames: u32, core: bool) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new().compile(source).unwrap();
    let compiled = Compiled {
        code: code.into(),
        core,
    };
    rt.world_mut().bytecode.insert(script, compiled);
    assert!(rt.run_script(script));
    finish(&rt, frames)
}

pub(crate) fn run_with_player(is_client: bool, source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = is_client;
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"shared.player = Instance.new("Player")"#,
    )
    .unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

pub(crate) fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    // The scripts count as started from a Heartbeat handler, so that frame
    // still delivers what they logged.
    if frames > 0 {
        rt.deliver_messages();
    }
    for _ in 0..frames {
        step(rt);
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

fn step(rt: &Runtime) {
    let dt = rt.world_mut().scheduler.begin_frame();
    rt.render_step(dt);
    rt.restyle();
    rt.resume_due(Queue::Legacy);
    rt.step_run_service_animation(dt);
    rt.step_animations(dt);
    rt.step_controls(dt);
    rt.step_run_service_simulation(dt);
    rt.step_heartbeat(dt);
    rt.step_tweens();
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

fn expect_holding(class: &str, service: &str, source: &str, frames: u32, lines: &[&str]) {
    let mut dom = Dom::new();
    let parent = dom.get_service(service).unwrap();
    let held = dom.create_by_name(class).unwrap();
    dom.set_name(held, "P".into()).unwrap();
    dom.set_parent(held, Some(parent)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, frames), lines, "\nsource:\n{source}");
}

fn expect_core(source: &str, frames: u32, lines: &[&str]) {
    let out = run_core(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

fn expect_with_player(source: &str, frames: u32, lines: &[&str]) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
    }
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, frames), lines, "\nsource:\n{source}");
}

mod animation;
mod audio_api;
mod audio_streams;
mod base_part;
mod camera;
mod characters;
mod chat;
mod controller;
mod dragger;
mod effects;
mod gui;
mod input;
mod lighting;
mod mesh_part;
mod model_api;
mod navigation;
mod physics;
mod pivots;
mod pv_instance;
mod scripting;
mod text_chat;
mod workspace_api;
mod world_drag;
