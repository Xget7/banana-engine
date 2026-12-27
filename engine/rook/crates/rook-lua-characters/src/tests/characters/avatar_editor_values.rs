use crate::Runtime;
use crate::runtime::scheduler::{Clock, Queue};
use crate::runtime::world::MessageType;
use rook_dom::Dom;

fn step(rt: &Runtime) {
    rt.world_mut().scheduler.begin_frame();
    rt.resume_due(Queue::Legacy);
    rt.resume_due(Queue::Task);
    rt.drain_deferred();
}

fn finish(rt: &Runtime, frames: u32) -> Vec<String> {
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

fn run(source: &str, frames: u32) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, frames)
}

#[track_caller]
fn expect(source: &str, frames: u32, lines: &[&str]) {
    let out = run(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn accessory_lists_keep_each_id_once() {
    expect(
        r#"
        local d = Instance.new("HumanoidDescription")
        d.HairAccessory = "10,11,10"
        d.HatAccessory = "1, 2,1"
        d.NeckAccessory = "7"
        print(d.HairAccessory, d.HatAccessory, d.NeckAccessory)
        "#,
        0,
        &["10,11 1,2 7"],
    );
}
