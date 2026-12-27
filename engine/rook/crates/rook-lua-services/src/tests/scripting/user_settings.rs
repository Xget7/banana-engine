use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

fn runtime() -> Runtime {
    crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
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
