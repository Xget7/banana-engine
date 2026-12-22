use crate::tests::*;

const WATCH: &str = r#"
local Teams = game:GetService("Teams")
local events = {}
local function watch(team)
    team.PlayerAdded:Connect(function(player)
        table.insert(events, team.Name .. "+" .. player.Name)
    end)
    team.PlayerRemoved:Connect(function(player)
        table.insert(events, team.Name .. "-" .. player.Name)
    end)
end
local function flush(label)
    task.wait(0.1)
    print(label, table.concat(events, " "))
    table.clear(events)
end
"#;

const TEAMS: &str = r#"
local function team(name, color)
    local made = Instance.new("Team")
    made.Name = name
    made.TeamColor = BrickColor.new(color)
    made.AutoAssignable = name == "Red"
    made.Parent = Teams
    watch(made)
    return made
end
local red, blue = team("Red", "Bright red"), team("Blue", "Bright blue")
"#;

fn joined(script: &str, players: &[&str], leaves: bool) -> (Vec<String>, Vec<String>) {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Script",
        &format!("{WATCH}{TEAMS}{script}"),
    );
    add_local_script(
        &server,
        "Watch",
        &format!(
            r#"{WATCH}
            watch(Teams:WaitForChild("Red"))
            watch(Teams:WaitForChild("Blue"))
            task.wait(1)
            flush("client")
            "#
        ),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let mut last = 0;
    for (i, name) in players.iter().enumerate() {
        last = session.join(name, i as i64 + 1).unwrap();
    }
    session.run_for(1.5);
    let client = lines(session.client(0).unwrap());
    if leaves {
        assert!(session.leave(last));
        session.run_for(1.0);
    }
    (lines(session.server()), client)
}

#[test]
fn teams_report_the_players_they_gain_and_lose() {
    let (server, client) = joined(
        r#"
        local player = game:GetService("Players").PlayerAdded:Wait()
        flush("join")
        task.wait(0.3)
        player.Team = blue
        flush("team")
        player.Team = blue
        flush("same team")
        player.TeamColor = red.TeamColor
        flush("color")
        player.Neutral = true
        flush("neutral")
        player.Neutral = false
        flush("not neutral")
        blue.TeamColor = BrickColor.new("Bright green")
        red.Parent = nil
        flush("no team")
        "#,
        &["Ann"],
        false,
    );
    assert_eq!(
        server,
        [
            "join Red+Ann",
            "team Red-Ann Blue+Ann",
            "same team ",
            "color Blue-Ann Red+Ann",
            "neutral Red-Ann",
            "not neutral Red+Ann",
            "no team Red-Ann",
        ]
    );
    assert!(
        client[0].starts_with("client Red-Ann Blue+Ann Blue-Ann Red+Ann"),
        "{client:?}"
    );
}

#[test]
fn a_team_loses_a_player_who_leaves_the_game() {
    let (server, _) = joined(
        r#"
        task.wait(1)
        flush("joined")
        task.wait(1)
        flush("left")
        "#,
        &["Ann", "Ben"],
        true,
    );
    assert_eq!(server, ["joined Red+Ann Red+Ben", "left Red-Ben"]);
}

#[test]
fn rebalancing_reports_the_player_it_moves() {
    let (server, _) = joined(
        r#"
        task.wait(1)
        flush("joined")
        Teams:RebalanceTeams()
        flush("rebalanced")
        "#,
        &["Ann", "Ben"],
        false,
    );
    assert_eq!(
        server,
        ["joined Red+Ann Red+Ben", "rebalanced Red-Ben Blue+Ben"]
    );
}
