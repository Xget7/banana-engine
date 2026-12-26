use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;
use rook_types::Value;

const UNIVERSE: i64 = 7_001;

fn runtime(is_client: bool, universe: i64) -> Runtime {
    let mut dom = Dom::new();
    let root = dom.root();
    dom.set_property_by_name(root, "GameId", Value::Int64(universe))
        .unwrap();
    let players = dom.get_service("Players").unwrap();
    for (name, id) in [("Local", 42), ("Other", 43)] {
        let player = dom.create_by_name("Player").unwrap();
        dom.set_name(player, name.to_owned()).unwrap();
        dom.set_property_by_name(player, "UserId", Value::Int64(id))
            .unwrap();
        dom.set_parent(player, Some(players)).unwrap();
        if is_client && name == "Local" {
            dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
                .unwrap();
        }
    }
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = is_client;
    rt
}

fn check(is_client: bool, universe: i64, source: &str, lines: &[&str]) {
    let rt = runtime(is_client, universe);
    rt.run_source("Script", source, None).unwrap();
    assert_eq!(finish(&rt, 1), lines, "client {is_client}");
}

#[test]
fn player_user_matches_the_player_on_both_sides() {
    for is_client in [false, true] {
        check(
            is_client,
            UNIVERSE,
            r#"
            for _, player in game.Players:GetPlayers() do
                local user = player.User
                print(typeof(user), user.Id == player.UserId, user.Id, user.DomainId, user.DomainType.Value)
                print(user == User.fromId(player.UserId), user == player.User, player.user == user)
            end
            print(game.Players.Local.User == game.Players.Other.User, typeof(User))
            "#,
            &[
                "User true 42 7001 1",
                "true true true",
                "User true 43 7001 1",
                "true true true",
                "false table",
            ],
        );
    }
}
