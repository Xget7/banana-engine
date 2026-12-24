//! Teams:RebalanceTeams evens team sizes deterministically and rejects
//! callers that are not the Teams service (creator-docs Teams).

use rook_dom::InstanceId;

use crate::tests::*;

#[test]
fn rebalance_teams_evens_players_and_leaves_neutral_players_alone() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let teams = rt.world_mut().dom.get_service("Teams").unwrap();
    let players = rt.world_mut().dom.get_service("Players").unwrap();
    let team = |name: &str| {
        let id = rt.world_mut().dom.create_by_name("Team").unwrap();
        rt.world_mut().dom.set_name(id, name.into()).unwrap();
        rt.world_mut().dom.set_parent(id, Some(teams)).unwrap();
        id
    };
    let red = team("Red");
    let blue = team("Blue");
    let _green = team("Green");
    let add = |name: &str, team: Option<InstanceId>| {
        let id = rt.world_mut().dom.create_by_name("Player").unwrap();
        rt.world_mut().dom.set_name(id, name.into()).unwrap();
        rt.world_mut().dom.set_parent(id, Some(players)).unwrap();
        if let Some(team) = team {
            crate::api::methods::characters::spawning::join_team(
                &mut rt.world_mut().dom,
                id,
                Some(team),
            )
            .unwrap();
        }
        id
    };
    add("A", Some(red));
    add("B", Some(red));
    add("C", Some(red));
    add("D", Some(blue));
    add("E", Some(red));
    add("F", None);
    rt.run_source(
        "Workspace.Script",
        r#"
        local Teams = game:GetService("Teams")
        local function show(label)
            local out = {}
            for _, team in Teams:GetTeams() do
                local names = {}
                for _, p in team:GetPlayers() do table.insert(names, p.Name) end
                table.sort(names)
                table.insert(out, team.Name .. "=" .. table.concat(names, ","))
            end
            print(label, table.concat(out, " "))
        end
        show("before")
        print("result", Teams:RebalanceTeams())
        show("after")
        Teams:RebalanceTeams()
        show("again")
        local neutral = game:GetService("Players"):FindFirstChild("F")
        print("neutral", neutral.Team == nil, neutral.Neutral)
        print("team-denied", pcall(function() return Teams.Red:RebalanceTeams() end))
        print("dot", pcall(function() return Teams.RebalanceTeams() end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "before Red=A,B,C,E Blue=D Green=",
            "result",
            "after Red=A,B Blue=C,D Green=E",
            "again Red=A,B Blue=C,D Green=E",
            "neutral true true",
            "team-denied false RebalanceTeams is not a valid member of Team \"Teams.Red\"",
            "dot false Expected ':' not '.' calling member function RebalanceTeams",
        ]
    );
}

#[test]
fn rebalance_teams_leaves_a_client_players_local_teams_alone_without_error() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local Teams = game:GetService("Teams")
        print("no teams", Teams:RebalanceTeams())
        local red = Instance.new("Team")
        red.Name = "Red"
        red.Parent = Teams
        local blue = Instance.new("Team")
        blue.Name = "Blue"
        blue.Parent = Teams
        print("empty", Teams:RebalanceTeams())
        print("counts", #Teams.Red:GetPlayers(), #Teams.Blue:GetPlayers())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["no teams", "empty", "counts 0 0"]);
}

#[test]
fn a_team_change_fires_color_neutral_and_the_teams_before_team() {
    expect(
        r#"
        local Teams = game:GetService("Teams")
        local player = Instance.new("Player")
        player.Parent = game:GetService("Players")
        local heard = {}
        for _, name in {"Red", "Blue"} do
            local team = Instance.new("Team")
            team.Name = name
            team.TeamColor = BrickColor.new("Bright " .. string.lower(name))
            team.AutoAssignable = false
            team.PlayerAdded:Connect(function() table.insert(heard, name .. "+") end)
            team.PlayerRemoved:Connect(function() table.insert(heard, name .. "-") end)
            team.Parent = Teams
        end
        for _, property in {"Team", "TeamColor", "Neutral"} do
            player:GetPropertyChangedSignal(property):Connect(function() table.insert(heard, property) end)
        end
        local function step(change)
            table.clear(heard)
            change()
            task.wait()
            print(table.concat(heard, " "))
        end
        step(function() player.Team = Teams.Red end)
        step(function() player.Team = Teams.Blue end)
        step(function() player.TeamColor = BrickColor.new("Bright red") end)
        step(function() player.TeamColor = BrickColor.new("Lime green") end)
        step(function() player.Team = Teams.Red end)
        "#,
        10,
        &[
            "TeamColor Neutral Red+ Team",
            "TeamColor Red- Blue+ Team",
            "TeamColor Blue- Red+ Team",
            "TeamColor Red- Team",
            "TeamColor Red+ Team",
        ],
    );
}
