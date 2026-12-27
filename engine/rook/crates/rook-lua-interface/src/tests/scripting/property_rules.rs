use crate::tests::*;

#[test]
fn a_tween_reports_its_info_as_studio_does() {
    expect(
        r#"
        local Tweens = game:GetService("TweenService")
        local info = TweenInfo.new(2, Enum.EasingStyle.Sine, Enum.EasingDirection.In, 3, true, 0.5)
        local tween = Tweens:Create(Instance.new("Folder"), info, {})
        print(tween.TweenInfo == info, rawequal(tween.TweenInfo, info), tween.TweenInfo.Time)
        for _, value in {TweenInfo.new(1), 1} do
            print(select(2, pcall(function() tween.TweenInfo = value end)))
        end
        print(select(2, pcall(function() tween.TweenInfo = nil end)))
        print(typeof(tween:GetPropertyChangedSignal("TweenInfo")))
        print(select(2, pcall(tween.IsPropertyModified, tween, "TweenInfo")))
        local bare = Instance.new("Tween").TweenInfo
        print(bare.Time, bare.DelayTime, bare.RepeatCount, bare.Reverses, bare.EasingDirection.Name, bare.EasingStyle.Name)
        "#,
        0,
        &[
            "true false 2",
            "Unable to assign property TweenInfo. Property is read only",
            "Unable to assign property TweenInfo. TweenInfo expected, got number",
            "Unable to assign property TweenInfo. TweenInfo expected, got nil",
            "RBXScriptSignal",
            "Invalid argument to IsPropertyModified(): Tween.TweenInfo is read-only",
            "1 0 0 false Out Quad",
        ],
    );
}
