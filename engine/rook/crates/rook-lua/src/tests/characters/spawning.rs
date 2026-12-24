use std::sync::Arc;

use rook_types::Value;

use crate::api::methods::characters::{RigSource, RigType};
use crate::tests::*;

#[test]
fn a_load_announces_the_character_first_and_keeps_one_retired_body() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let player = {
        let mut w = rt.world_mut();
        w.rigs = Some(RigSource(Arc::new(|dom, _: RigType| {
            let model = dom.create_by_name("Model").ok()?;
            for (class, name) in [
                ("Part", "HumanoidRootPart"),
                ("Part", "Head"),
                ("Humanoid", "Humanoid"),
            ] {
                let part = dom.create_by_name(class).ok()?;
                dom.set_name(part, name.into()).ok()?;
                dom.set_parent(part, Some(model)).ok()?;
            }
            Some(model)
        })));
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom
            .set_property_by_name(player, "DisplayName", Value::String("Ada".into()))
            .unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        player
    };
    rt.run_source(
        "Workspace.Script",
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        local loads = {}
        player:GetPropertyChangedSignal("Character"):Connect(function() print("changed") end)
        player.CharacterAdded:Connect(function(c)
            print("added", player.Character == c, c.Head.CanCollide)
            table.insert(loads, c)
            c.Destroying:Connect(function() print("destroying", table.find(loads, c)) end)
        end)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..3 {
        rt.load_character(player).unwrap();
        step(&rt);
    }
    assert_eq!(
        finish(&rt, 1),
        [
            "added true false",
            "changed",
            "added true false",
            "changed",
            "destroying 1",
            "added true false",
            "changed",
        ]
    );
}
