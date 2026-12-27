use super::*;
use rook_lua::runtime::world::Compiled;
use rook_lua::testing::Hooks;

const HOOKS: Hooks = Hooks {
    rendered: InterfaceRuntime::restyle,
    ..Hooks::NONE
};

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

fn run_core(source: &str, frames: u32) -> Vec<String> {
    run_compiled(source, frames, true)
}

fn run_compiled(source: &str, frames: u32, core: bool) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
    rook_lua::testing::finish(rt, frames, HOOKS)
}

fn step(rt: &Runtime) {
    rook_lua::testing::step(rt, HOOKS);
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
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    assert_eq!(finish(&rt, frames), lines, "\nsource:\n{source}");
}

mod controller;
mod gui;
mod input;
mod scripting;
mod text_chat;
