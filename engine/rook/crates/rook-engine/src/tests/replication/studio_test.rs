use crate::tests::*;

const SERVER: &str = r#"
    local Players = game:GetService("Players")
    local tests = game:GetService("StudioTestService")
    print("args", tests:GetTestArgs())
    local ask = Instance.new("RemoteEvent")
    ask.Name = "Ask"
    ask.Parent = game:GetService("ReplicatedStorage")
    while #Players:GetPlayers() < 2 do
        task.wait()
    end
    Players.PlayerRemoving:Connect(function(player)
        print("removed", player.Name)
    end)
    task.wait(1)
    ask:FireClient(Players:FindFirstChild("B"))
    task.wait(1)
    print("count", #Players:GetPlayers())
    print("add", pcall(function() tests:AddPlayers(1) end))
    task.wait(1)
    print("count", #Players:GetPlayers())
    print("end", pcall(function() tests:EndTest("done") end))
"#;

const CLIENT: &str = r#"
    local tests = game:GetService("StudioTestService")
    print("client", tests:GetTestArgs(), tests:CanLeaveTest())
    game:GetService("ReplicatedStorage"):WaitForChild("Ask").OnClientEvent:Connect(function()
        print("leaving", pcall(function() tests:LeaveTest() end))
    end)
"#;

fn run(args: Option<&str>) -> Session {
    let mut server = Server::new(&Options::default()).unwrap();
    if let Some(args) = args {
        server.begin_studio_test(args).unwrap();
    }
    add_script(&server, "ServerScriptService", "Main", SERVER);
    let player = service(&server, "StarterPlayer");
    let scripts =
        server
            .runtime
            .world()
            .dom
            .find_first_child(player, "StarterPlayerScripts", false);
    let scripts = scripts.unwrap_or_else(|| {
        add_under(
            &server,
            player,
            "StarterPlayerScripts",
            "StarterPlayerScripts",
            "",
        )
    });
    add_under(&server, scripts, "LocalScript", "Watch", CLIENT);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(5.0);
    session
}

fn said(session: &Session, client: usize) -> Vec<String> {
    lines(session.client(client).unwrap())
}

#[test]
fn a_studio_test_adds_and_removes_players_and_ends_with_its_value() {
    let mut session = run(Some("260"));
    assert_eq!(
        lines(session.server()),
        [
            "args 260",
            "removed B",
            "count 1",
            "add true",
            "count 2",
            "end true",
        ]
    );
    assert_eq!(said(&session, 0), ["client 260 true"]);
    assert_eq!(said(&session, 1), ["client 260 true", "leaving true"]);
    assert_eq!(said(&session, 2), ["client 260 true"]);
    assert!(!session.is_connected(1));
    assert_eq!(session.studio_test_result(), Some("\"done\""));
    let ended = session.server().now();
    session.step();
    session.run_for(1.0);
    assert_eq!(session.server().now(), ended);
}

#[test]
fn a_session_without_a_studio_test_refuses_as_before() {
    let session = run(None);
    assert_eq!(
        lines(session.server()),
        [
            "args nil",
            "count 2",
            "add false StudioTestService:AddPlayers needs an active multiplayer test, and Rook runs none",
            "count 2",
            "end false StudioTestService:EndTest needs a running Studio test session, and Rook runs none",
        ]
    );
    assert_eq!(said(&session, 0), ["client nil false"]);
    assert_eq!(
        said(&session, 1),
        [
            "client nil false",
            "leaving false StudioTestService:LeaveTest needs an active multiplayer test, and Rook runs none",
        ]
    );
    assert_eq!(session.studio_test_result(), None);
}

#[test]
fn test_arguments_that_are_not_json_are_refused() {
    let mut server = Server::new(&Options::default()).unwrap();
    assert!(server.begin_studio_test("{").is_err());
}
