use crate::tests::*;

#[test]
fn onboarding_completion_round_trips() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(s:GetOnboardingCompleted("DynamicThumbstick"))
        print(s:SetOnboardingCompleted("DynamicThumbstick"))
        print(s:GetOnboardingCompleted("DynamicThumbstick"))
        s:SetOnboardingCompleted("DynamicThumbstick")
        print(s:GetOnboardingCompleted("DynamicThumbstick"))
        "#,
        0,
        &["false", "", "true", "true"],
    );
}

#[test]
fn onboarding_rejects_unknown_ids_and_bad_arguments() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(select(2, pcall(function() return s:GetOnboardingCompleted("NotAnOnboarding") end)))
        print(select(2, pcall(function() return s:SetOnboardingCompleted("NotAnOnboarding") end)))
        print(s:GetOnboardingCompleted("DynamicThumbstick"))
        print(select(2, pcall(function() return s:GetOnboardingCompleted() end)))
        print(select(2, pcall(function() return s:SetOnboardingCompleted({}) end)))
        "#,
        0,
        &[
            "NotAnOnboarding is not a valid onboarding ID",
            "NotAnOnboarding is not a valid onboarding ID",
            "false",
            "Argument 1 missing or nil",
            "invalid argument #1 to 'SetOnboardingCompleted' (string expected, got table)",
        ],
    );
}

#[test]
fn studio_mode_is_false() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(s:InStudioMode())
        "#,
        0,
        &["false"],
    );
}

#[test]
fn unavailable_properties_stay_unreachable() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        for _, name in { "StartMaximized", "StartScreenPosition", "StartScreenSize" } do
            local ok, err = pcall(function() return s[name] end)
            print(name, ok, string.find(err, "is not a valid member", 1, true) ~= nil)
            local wok, werr = pcall(function() s[name] = Vector2.new(1, 1) end)
            print(name, wok, string.find(werr, "is not a valid member", 1, true) ~= nil)
        end
        "#,
        0,
        &[
            "StartMaximized false true",
            "StartMaximized false true",
            "StartScreenPosition false true",
            "StartScreenPosition false true",
            "StartScreenSize false true",
            "StartScreenSize false true",
        ],
    );
}

#[test]
fn core_scripts_see_the_onboardings_property() {
    let out = run_core(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(s.OnboardingsCompleted)
        s:SetOnboardingCompleted("DynamicThumbstick")
        print(s.OnboardingsCompleted)
        "#,
        0,
    );
    assert_eq!(out, ["", "DynamicThumbstick"]);
}
