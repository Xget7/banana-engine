use rook_dom::Dom;
use rook_lua::Runtime;
use rook_lua::runtime::scheduler::Clock;
use rook_lua_characters::prelude::*;

mod animation;
mod audio_api;
mod characters;
mod gui;
mod inventory;
mod mesh_part;
mod scripting;
mod text_chat;
mod wrap;

fn register() {
    rook_lua_space::register();
    rook_lua_characters::register();
    rook_lua_interface::register();
    rook_lua_services::register();
}

fn new(dom: Dom, clock: Clock) -> mlua::Result<Runtime> {
    register();
    Runtime::new(dom, clock)
}

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

const HOOKS: rook_lua::testing::Hooks = rook_lua::testing::Hooks {
    rendered: rook_lua_interface::InterfaceRuntime::restyle,
    simulating: extra,
};

fn extra(rt: &Runtime, dt: f64) {
    rt.step_animations(dt);
    rt.step_controls(dt);
}

pub(crate) fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    rook_lua::testing::finish(rt, frames, HOOKS)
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
    let rt = new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, frames), lines, "\nsource:\n{source}");
}
