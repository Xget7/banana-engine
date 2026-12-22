use rook_dom::Dom;
use rook_types::Value;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

fn runtime() -> Runtime {
    Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn core_script(rt: &Runtime, source: &str) {
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new().compile(source).unwrap();
    rt.world_mut().bytecode.insert(
        script,
        Compiled {
            code: code.into(),
            core: true,
        },
    );
    assert!(rt.run_script(script));
}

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
fn onboarding_reads_unknown_ids_as_incomplete_and_checks_arguments() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(s:GetOnboardingCompleted("NotAnOnboarding"), s:GetOnboardingCompleted(5))
        print(select(2, pcall(function() return s:SetOnboardingCompleted("NotAnOnboarding") end)))
        print(s:GetOnboardingCompleted("DynamicThumbstick"))
        print(select(2, pcall(function() return s:GetOnboardingCompleted() end)))
        print(select(2, pcall(function() return s:SetOnboardingCompleted({}) end)))
        "#,
        0,
        &[
            "false false",
            "NotAnOnboarding is not a valid onboarding ID",
            "false",
            "Argument 1 missing or nil",
            "{} is not a valid onboarding ID",
        ],
    );
}

#[test]
fn studio_mode_is_true() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        print(s:InStudioMode(), s:InStudioMode(1))
        "#,
        0,
        &["true true"],
    );
}

#[test]
fn unavailable_properties_stay_unreachable() {
    expect(
        r#"
        local s = UserSettings():GetService("UserGameSettings")
        for _, name in { "StartMaximized", "StartScreenPosition", "StartScreenSize" } do
            print(pcall(function() return s[name] end))
            print(pcall(function() s[name] = Vector2.new(1, 1) end))
        end
        "#,
        0,
        &[
            "false StartMaximized is not a valid member of UserGameSettings \"GameSettings\"",
            "false StartMaximized is not a valid member of UserGameSettings \"GameSettings\"",
            "false StartScreenPosition is not a valid member of UserGameSettings \"GameSettings\"",
            "false StartScreenPosition is not a valid member of UserGameSettings \"GameSettings\"",
            "false StartScreenSize is not a valid member of UserGameSettings \"GameSettings\"",
            "false StartScreenSize is not a valid member of UserGameSettings \"GameSettings\"",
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

#[test]
fn user_features_read_the_flag_registry() {
    let rt = runtime();
    rt.world_mut().fast_flags = std::sync::Arc::new(
        [
            ("FFlagUserTestOn", "true"),
            ("DFFlagUserTestOff", "false"),
            ("FFlagNotAUserFeature", "true"),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect(),
    );
    rt.run_source(
        "Workspace.Script",
        r#"
        local s = UserSettings()
        print("on", s:IsUserFeatureEnabled("UserTestOn"))
        print("off", s:IsUserFeatureEnabled("UserTestOff"))
        print("again", s:IsUserFeatureEnabled("UserTestOn"))
        print("missing", pcall(function() return s:IsUserFeatureEnabled("UserMissingFeature") end))
        print("not user", pcall(function() return s:IsUserFeatureEnabled("NotAUserFeature") end))
        print("no argument", pcall(function() return s:IsUserFeatureEnabled() end))
        print("table", pcall(function() return s:IsUserFeatureEnabled({}) end))
        "#,
        None,
    )
    .unwrap();

    assert_eq!(
        finish(&rt, 0),
        [
            "on true",
            "off false",
            "again true",
            "missing false Flag UserMissingFeature does not exist",
            "not user false Flag NotAUserFeature does not exist",
            "no argument false Argument 1 missing or nil",
            "table false Flag {} does not exist",
        ]
    );
}

#[test]
fn reset_restores_every_default_and_keeps_unrelated_state() {
    let rt = runtime();
    let (_, game) = crate::user_settings::ensure(&mut rt.world_mut());
    let part = rt.world_mut().dom.create_by_name("Part").unwrap();
    {
        let dom = &mut rt.world_mut().dom;
        for (name, value) in [
            ("MasterVolume", Value::Float32(0.25)),
            ("Fullscreen", Value::Bool(true)),
            ("CameraYInverted", Value::Bool(true)),
            (
                "OnboardingsCompleted",
                Value::String("DynamicThumbstick".into()),
            ),
        ] {
            dom.set_property_by_name(game, name, value).unwrap();
        }
        dom.set_property_by_name(part, "Anchored", Value::Bool(true))
            .unwrap();
        let settings = dom.instance_mut(game).unwrap();
        settings.unknown_properties.extend([
            ("SettingFromLater".into(), Value::String("kept".into())),
            (
                crate::user_settings::OUTPUT_DEVICE.into(),
                Value::String("Headphones".into()),
            ),
        ]);
    }

    core_script(
        &rt,
        r#"
        local root = UserSettings()
        local s = root:GetService("UserGameSettings")
        print("before", s.MasterVolume, s.Fullscreen, s.CameraYInverted)
        print("reset", root:Reset())
        print("after", s.MasterVolume, s.Fullscreen, s.CameraYInverted)
        print("again", root:Reset())
        print("last", s.MasterVolume, s.Fullscreen, s.CameraYInverted)
        print("onboarding", s:GetOnboardingCompleted("DynamicThumbstick"))
        "#,
    );

    assert_eq!(
        finish(&rt, 0),
        [
            "before 0.25 true true",
            "reset",
            "after 1 false false",
            "again",
            "last 1 false false",
            "onboarding true",
        ]
    );

    let world = rt.world();
    for (name, value) in crate::user_settings::defaults() {
        assert_eq!(
            world
                .dom
                .property_id(game, name)
                .and_then(|key| world.dom.property(game, key)),
            Some(value),
            "{name} was not restored"
        );
    }
    assert_eq!(world.dom.bool_property(part, "Anchored"), Some(true));
    assert_eq!(
        crate::user_settings::output_device(&world.dom, game).as_deref(),
        Some("Headphones")
    );
    let kept = world
        .dom
        .get(game)
        .unwrap()
        .unknown_properties
        .iter()
        .any(|(name, value)| name == "SettingFromLater" && *value == Value::String("kept".into()));
    assert!(kept, "a setting from a later version was discarded");
}

#[test]
fn reset_from_a_game_script_is_denied_before_any_change() {
    let rt = runtime();
    let (_, game) = crate::user_settings::ensure(&mut rt.world_mut());
    {
        let dom = &mut rt.world_mut().dom;
        dom.set_property_by_name(game, "MasterVolume", Value::Float32(0.25))
            .unwrap();
        dom.set_property_by_name(game, "CameraYInverted", Value::Bool(true))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local root = UserSettings()
        local s = root:GetService("UserGameSettings")
        print("before", s:GetCameraYInvertValue())
        local ok, err = pcall(function() return root:Reset() end)
        print("reset", ok, err)
        print("after", s:GetCameraYInvertValue())
        "#,
        None,
    )
    .unwrap();

    assert_eq!(
        finish(&rt, 0),
        [
            "before -1",
            "reset false The current thread cannot call 'Reset' (lacking capability RobloxScript)",
            "after -1",
        ]
    );
    let dom = &rt.world().dom;
    assert_eq!(dom.float_property(game, "MasterVolume"), Some(0.25));
    assert_eq!(dom.bool_property(game, "CameraYInverted"), Some(true));
}

#[test]
fn reset_is_isolated_between_runtimes() {
    let first = runtime();
    let second = runtime();
    let (_, first_game) = crate::user_settings::ensure(&mut first.world_mut());
    let (_, second_game) = crate::user_settings::ensure(&mut second.world_mut());
    first
        .world_mut()
        .dom
        .set_property_by_name(first_game, "MasterVolume", Value::Float32(0.25))
        .unwrap();
    second
        .world_mut()
        .dom
        .set_property_by_name(second_game, "MasterVolume", Value::Float32(0.5))
        .unwrap();

    core_script(&first, "UserSettings():Reset()");

    assert!(finish(&first, 0).is_empty());
    assert_eq!(
        first.world().dom.float_property(first_game, "MasterVolume"),
        Some(1.0)
    );
    assert_eq!(
        second
            .world()
            .dom
            .float_property(second_game, "MasterVolume"),
        Some(0.5)
    );
}
