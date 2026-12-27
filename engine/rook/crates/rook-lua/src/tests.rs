use super::*;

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
    crate::testing::finish(rt, frames, crate::testing::Hooks::NONE)
}

fn step(rt: &Runtime) {
    crate::testing::step(rt, crate::testing::Hooks::NONE);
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

mod chat;
mod scripting;
