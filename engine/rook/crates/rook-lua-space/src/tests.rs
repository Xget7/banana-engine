use super::*;
use rook_lua::runtime::world::Compiled;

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

pub(crate) fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
    rook_lua::testing::finish(rt, frames, rook_lua::testing::Hooks::NONE)
}

fn step(rt: &Runtime) {
    rook_lua::testing::step(rt, rook_lua::testing::Hooks::NONE);
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

fn expect_core(source: &str, frames: u32, lines: &[&str]) {
    let out = run_core(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

mod audio_api;
mod audio_streams;
mod base_part;
mod dragger;
mod effects;
mod lighting;
mod mesh_part;
mod model_api;
mod navigation;
mod physics;
mod pivots;
mod pv_instance;
mod scripting;
mod workspace_api;
mod world_drag;
