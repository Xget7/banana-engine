//! NetworkReplicator:GetPlayer with engine-managed replicator instances
//! (creator-docs NetworkReplicator; offline 2026-12-19).

use rook_dom::{Dom, InstanceId};

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

fn runtime_with_replicator() -> (Runtime, InstanceId, InstanceId) {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let (player, replicator) = {
        let mut w = rt.world_mut();
        let players = w.dom.get_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_name(player, "Host".into()).unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        let network = w.dom.get_service("NetworkServer").unwrap();
        let replicator = w.dom.create_by_name("ServerReplicator").unwrap();
        w.dom.set_parent(replicator, Some(network)).unwrap();
        w.network_replicators.insert(replicator, Some(player));
        (player, replicator)
    };
    (rt, player, replicator)
}

#[test]
fn get_player_returns_the_connection_player_and_ignores_extra_arguments() {
    let (rt, player, _replicator) = runtime_with_replicator();
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local rep = game:GetService("NetworkServer"):FindFirstChildWhichIsA("NetworkReplicator")
        print(rep.ClassName, rep:IsA("NetworkReplicator"), rep:IsA("Instance"))
        local p = rep:GetPlayer()
        print(p and p.Name, p == game:GetService("Players"):FindFirstChild("Host"))
        print(rep:GetPlayer(1, "ignored") == p)
        local fn = rep.GetPlayer
        local ok, err = pcall(fn, Instance.new("Part"))
        print("wrong self", ok, err)
        local no, why = pcall(function() return Instance.new("NetworkReplicator") end)
        print("new", no, why)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "ServerReplicator true true",
            "Host true",
            "true",
            "wrong self false Expected ':' not '.' calling member function GetPlayer",
            "new false Unable to create an Instance of type \"NetworkReplicator\"",
        ]
    );
    assert!(!rt.world().dom.is_destroyed(player));
}

#[test]
fn get_player_is_nil_without_a_player_or_after_teardown() {
    let (rt, _player, replicator) = runtime_with_replicator();
    rt.world_mut().network_replicators.insert(replicator, None);
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local rep = game:GetService("NetworkServer"):FindFirstChildWhichIsA("NetworkReplicator")
        print("unassigned", rep:GetPlayer())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["unassigned nil"]);

    rt.world_mut().network_replicators.remove(&replicator);
    rt.world_mut().dom.destroy(replicator).unwrap();
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local network = game:GetService("NetworkServer")
        print("torn down", network:FindFirstChildWhichIsA("NetworkReplicator"))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["torn down nil"]);
}
