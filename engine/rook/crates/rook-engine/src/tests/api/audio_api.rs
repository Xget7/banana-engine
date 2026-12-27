use crate::tests::api::*;

#[test]
fn styled_writes_leave_the_wires_unscanned() {
    use rook_types::counters::{Counter, ENABLED, take_local};
    const { assert!(ENABLED) };
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gui = Instance.new("ScreenGui")
        local frame = Instance.new("Frame", gui)
        local sheet = Instance.new("StyleSheet")
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        rule:SetProperties({ BackgroundTransparency = 0.25, ZIndex = 3 })
        local link = Instance.new("StyleLink", gui)
        link.StyleSheet = sheet
        frame.BackgroundTransparency = 0.75
        task.wait()
        frame:ResetPropertyToDefault("BackgroundTransparency")
        print("reset", frame:GetStyled("BackgroundTransparency"))
        rule:SetProperties({ ZIndex = 5 })
        task.wait()
        print("restyled", frame:GetStyled("ZIndex"))
        "#,
        None,
    )
    .unwrap();
    take_local();
    assert_eq!(finish(&rt, 3), ["reset 0.25", "restyled 5"]);
    assert_eq!(take_local()[Counter::AudioWiringScans], 0);
}
