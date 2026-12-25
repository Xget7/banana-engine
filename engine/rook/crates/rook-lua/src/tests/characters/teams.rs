use crate::tests::*;

#[test]
fn rebalance_teams_moves_nobody() {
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
    team("Blue");
    for _ in 0..3 {
        let id = rt.world_mut().dom.create_by_name("Player").unwrap();
        rt.world_mut().dom.set_parent(id, Some(players)).unwrap();
        crate::api::methods::characters::spawning::join_team(
            &mut rt.world_mut().dom,
            id,
            Some(red),
        )
        .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local Teams = game:GetService("Teams")
        print(select('#', Teams:RebalanceTeams(1, "two")), #Teams.Red:GetPlayers(), #Teams.Blue:GetPlayers())
        print(pcall(function() return Teams.Red:RebalanceTeams() end))
        print(pcall(function() return Teams.RebalanceTeams() end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "0 3 0",
            "false RebalanceTeams is not a valid member of Team \"Teams.Red\"",
            "false Expected ':' not '.' calling member function RebalanceTeams",
        ]
    );
}

#[test]
fn a_team_change_fires_color_neutral_and_the_teams_before_team() {
    expect_with_player(
        r#"
        local Teams = game:GetService("Teams")
        local player = game:GetService("Players"):GetPlayers()[1]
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
