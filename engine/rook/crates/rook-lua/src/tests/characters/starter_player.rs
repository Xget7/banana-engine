//! StarterPlayer property scriptability in the 0.744 reflection database
//! and the ephemeral methods absent from it (creator-docs StarterPlayer).

use crate::tests::*;

#[test]
fn starter_player_unavailable_properties_and_unlisted_methods() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let sp = rt.world_mut().dom.get_service("StarterPlayer").unwrap();
    let heads = rt
        .world()
        .dom
        .enum_item_property(sp, "EnableDynamicHeads")
        .map(str::to_owned);
    let layered = rt
        .world()
        .dom
        .enum_item_property(sp, "LoadCharacterLayeredClothing")
        .map(str::to_owned);
    assert!(
        rt.world()
            .dom
            .enum_property(sp, "EnableDynamicHeads")
            .is_some()
    );
    assert!(
        rt.world()
            .dom
            .enum_property(sp, "LoadCharacterLayeredClothing")
            .is_some()
    );
    assert_eq!(heads.as_deref(), Some("Default"));
    assert_eq!(layered.as_deref(), Some("Default"));
    rt.run_source(
        "Workspace.Script",
        r#"
        local StarterPlayer = game:GetService("StarterPlayer")
        print("class", StarterPlayer.ClassName)
        print("readHeads", pcall(function() return StarterPlayer.EnableDynamicHeads end))
        print("writeHeads", pcall(function() StarterPlayer.EnableDynamicHeads = 1 end))
        print("readLayered", pcall(function() return StarterPlayer.LoadCharacterLayeredClothing end))
        print("writeLayered", pcall(function() StarterPlayer.LoadCharacterLayeredClothing = 1 end))
        print("getLayered", pcall(function() return StarterPlayer:GetLoadCharacterLayeredClothing() end))
        print("setLayered", pcall(function() StarterPlayer:SetLoadCharacterLayeredClothing(1) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "class StarterPlayer",
            "readHeads false EnableDynamicHeads is not a valid member of StarterPlayer \"StarterPlayer\"",
            "writeHeads false EnableDynamicHeads is not a valid member of StarterPlayer \"StarterPlayer\"",
            "readLayered false LoadCharacterLayeredClothing is not a valid member of StarterPlayer \"StarterPlayer\"",
            "writeLayered false LoadCharacterLayeredClothing is not a valid member of StarterPlayer \"StarterPlayer\"",
            "getLayered false The current thread cannot call 'GetLoadCharacterLayeredClothing' (lacking capability PluginOrOpenCloud)",
            "setLayered false The current thread cannot call 'SetLoadCharacterLayeredClothing' (lacking capability PluginOrOpenCloud)",
        ]
    );
}

#[test]
fn compiled_roblox_code_uses_the_layered_clothing_methods() {
    let out = run_core(
        r#"
        local sp = game:GetService("StarterPlayer")
        print(sp:GetLoadCharacterLayeredClothing())
        sp:SetLoadCharacterLayeredClothing(Enum.LoadCharacterLayeredClothing.Disabled)
        print(sp:GetLoadCharacterLayeredClothing())
        print(pcall(function() sp:SetLoadCharacterLayeredClothing() end))
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "Enum.LoadCharacterLayeredClothing.Default",
            "Enum.LoadCharacterLayeredClothing.Disabled",
            "false Argument 1 missing or nil",
        ]
    );
}
