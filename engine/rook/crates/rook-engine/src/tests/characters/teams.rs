//! Teams:RebalanceTeams in a two-client session: team membership and
//! replicated player counts through kick and removal (creator-docs Teams).

use crate::tests::*;

#[test]
fn rebalance_teams_moves_players_and_replicates_through_kick() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Teams = game:GetService("Teams")
        local Players = game:GetService("Players")
        local function team(name, color)
            local t = Instance.new("Team")
            t.Name = name
            t.TeamColor = BrickColor.new(color)
            t.Parent = Teams
        end
        team("Red", "Bright red")
        team("Blue", "Bright blue")
        local function show(label)
            local out = {}
            for _, t in Teams:GetTeams() do
                local names = {}
                for _, p in t:GetPlayers() do table.insert(names, p.Name) end
                table.sort(names)
                table.insert(out, t.Name .. "=" .. table.concat(names, ","))
            end
            print(label, table.concat(out, " "))
        end
        Players.PlayerRemoving:Connect(function(p) print("leave", p.Name) end)
        task.wait(0.2)
        show("start")
        Players.A.TeamColor = Players.B.TeamColor
        show("unbalanced")
        print("rebalance", Teams:RebalanceTeams())
        show("balanced")
        Players.A:Kick("bye")
        task.wait(0.3)
        show("afterLeave")
        Teams:RebalanceTeams()
        show("again")
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local Teams = game:GetService("Teams")
        local me = game.Players.LocalPlayer
        if me.Name == "B" then
            local c = me.Character or me.CharacterAdded:Wait()
            task.wait(0.1)
            print("B start", c.Parent == workspace, me.Team.Name, #me.Team:GetPlayers())
            task.wait(1.2)
            print("B end", me.Team.Name, #me.Team:GetPlayers(), #Teams:GetTeams())
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.join("C", 3).unwrap();
    session.join("D", 4).unwrap();
    session.run_for(1.8);
    let log = lines(session.server());
    for line in [
        "start Red=A,C Blue=B,D",
        "unbalanced Red=C Blue=A,B,D",
        "rebalance",
        "balanced Red=C,D Blue=A,B",
        "leave A",
        "afterLeave Red=C,D Blue=B",
        "again Red=C,D Blue=B",
    ] {
        assert!(
            log.contains(&line.to_owned()),
            "{line} missing from {log:?}"
        );
    }
    let b = lines(session.client(1).unwrap());
    assert!(b.contains(&"B start true Blue 2".to_owned()), "{b:?}");
    assert!(b.contains(&"B end Blue 1 2".to_owned()), "{b:?}");
    assert!(!session.is_connected(0));
    assert!(session.is_connected(1));
}
