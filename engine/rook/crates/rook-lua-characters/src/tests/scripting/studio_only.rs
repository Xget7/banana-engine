use crate::tests::*;

#[test]
fn config_testing_values_take_anything_on_either_side() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Test",
        r#"
        local config = game:GetService("ConfigService")
        for _, value in { 5, Vector3.one, Instance.new("Folder"), function() end, 0 / 0, { 1, a = 2 } } do
            config:SetTestingValue("key", value)
        end
        config:SetTestingValue("", 1)
        config:SetTestingValue({}, 1)
        config:ClearTestingValue("")
        print(select(2, pcall(config.SetTestingValue, config, "key", nil)))
        print(select(2, pcall(config.GetConfigAsync, config)))
        local teleport = game:GetService("TeleportService")
        print(select(2, pcall(teleport.SetTeleportSetting, teleport, "key", nil)))
        teleport:SetTeleportSetting("key", { 1, a = 2 })
        print(#teleport:GetTeleportSetting("key"), teleport:GetTeleportSetting("key").a)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "Argument 2 missing or nil",
            "ConfigService is only available in the game server.",
            "Argument 2 missing or nil",
            "1 nil",
        ]
    );
}
