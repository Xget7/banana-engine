use super::characters_area::prelude::*;
use super::*;
use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::runtime::world::Compiled;

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

fn run_core(source: &str, frames: u32) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new().compile(source).unwrap();
    let compiled = Compiled {
        code: code.into(),
        core: true,
    };
    rt.world_mut().bytecode.insert(script, compiled);
    assert!(rt.run_script(script));
    finish(&rt, frames)
}

fn extra(rt: &Runtime, dt: f64) {
    rt.step_animations(dt);
    rt.step_controls(dt);
}

pub(crate) fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    rook_lua::testing::finish(rt, frames, extra)
}

fn step(rt: &Runtime) {
    rook_lua::testing::step(rt, extra);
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

fn expect_with_player(source: &str, frames: u32, lines: &[&str]) {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
mod camera;
mod characters;
mod input;
mod inventory;
mod scripting {
    mod errors;
    mod newer_members;
    mod object_arguments;
    mod property_rules;
    mod sandbox;
    mod scene_analysis;
    mod studio_access;
    mod studio_only;
    mod teleport;
    mod user;
}
mod text_chat;
