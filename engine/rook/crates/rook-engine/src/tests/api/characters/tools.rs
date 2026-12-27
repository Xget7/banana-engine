use crate::tests::api::*;
use rook_types::Value;

#[test]
fn context_action_hears_the_local_players_tools() {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let players = w.dom.get_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        w.dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local context = game:GetService("ContextActionService")
        context.LocalToolEquipped:Connect(function(t) print("local equipped", t.Name) end)
        context.LocalToolUnequipped:Connect(function(t) print("local unequipped", t.Name) end)
        local character = Instance.new("Model", workspace)
        local humanoid = Instance.new("Humanoid", character)
        game.Players.LocalPlayer.Character = character
        local t = Instance.new("Tool")
        t.RequiresHandle = false
        t.Equipped:Connect(function() print("equipped") end)
        t.Unequipped:Connect(function() print("unequipped") end)
        humanoid:EquipTool(t)
        humanoid:EquipTool(t)
        t:Destroy()
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "local equipped Tool",
            "equipped",
            "local unequipped Tool",
            "unequipped",
            "local equipped Tool",
            "equipped",
            "local unequipped Tool",
            "unequipped",
        ]
    );
}
