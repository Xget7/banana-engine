use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::runtime::world::EffectCall;
use crate::tests::*;
use rook_dom::Dom;

fn effect_calls(source: &str) -> Vec<EffectCall> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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

#[test]
fn add_text_rejects_bad_arguments() {
    let source = r#"
        local w = Instance.new("WireframeHandleAdornment")
        print(pcall(function() w:AddText("x", "hi") end))
        print(pcall(function() w:AddText(Vector3.new(), true) end))
        print(pcall(function() w:AddText(Vector3.new(), "hi", "big") end))
        print(pcall(function() w:AddText(nil, "hi") end))
        "#;
    expect(
        source,
        0,
        &[
            "false invalid argument #1 to 'AddText' (Vector3 expected, got string)",
            "false invalid argument #2 to 'AddText' (string expected, got boolean)",
            "false invalid argument #3 to 'AddText' (number expected, got string)",
            "false Argument 1 missing or nil",
        ],
    );
    assert_eq!(effect_calls(source), []);
}
