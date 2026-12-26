use crate::tests::*;

#[test]
fn animation_player_parameters_are_refused() {
    expect(
        r#"
        local p = Instance.new("AnimationPlayer")
        print(pcall(function() return p:GetParameter("Clip") end))
        print(pcall(function() p:SetParameter("Clip", "Walk") end))
        print(pcall(function() p:GetParameter() end))
        "#,
        0,
        &[
            "false AnimationPlayer:GetParameter is not available yet!",
            "false AnimationPlayer:SetParameter is not available yet!",
            "false Argument 1 missing or nil",
        ],
    );
}
