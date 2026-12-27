use crate::tests::api::*;
use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::runtime::world::EffectCall;

fn effect_calls(source: &str) -> Vec<EffectCall> {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    (rt.world().effect_calls.iter())
        .map(|(_, call)| call.clone())
        .collect()
}

#[test]
fn wireframe_text_reaches_the_effect_calls() {
    let calls = effect_calls(
        r#"
        local w = Instance.new("WireframeHandleAdornment")
        w:AddText(Vector3.new(1, 2, 3), "hello")
        w:AddText(Vector3.new(-4, 5, 6), "big", 20)
        w:Clear()
        "#,
    );
    assert_eq!(
        calls,
        [
            EffectCall::Text {
                point: glam::Vec3::new(1.0, 2.0, 3.0),
                text: "hello".into(),
                size: 12.0
            },
            EffectCall::Text {
                point: glam::Vec3::new(-4.0, 5.0, 6.0),
                text: "big".into(),
                size: 20.0
            },
            EffectCall::Clear
        ]
    );
}
