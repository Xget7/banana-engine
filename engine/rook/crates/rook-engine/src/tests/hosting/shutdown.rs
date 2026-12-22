use super::*;
use crate::session::host::{PlayerExitReason, ServerHost};

const HOOKS: &str = r#"
    local Players = game:GetService("Players")
    Players.PlayerRemoving:Connect(function(player, reason)
        print("removing", player.Name, reason.Name)
    end)
    game:BindToClose(function(reason)
        print("first", reason, #Players:GetPlayers())
        task.wait(1)
        print("first done", #Players:GetPlayers())
    end)
    game:BindToClose(function()
        print("second", #Players:GetPlayers())
        task.wait(0.5)
        print("second done")
    end)
    game.Close:Connect(function() print("close") end)
"#;

const ORDER: [&str; 7] = [
    "first Enum.CloseReason.DeveloperUpdate 2",
    "second 2",
    "removing A Unknown",
    "removing B Unknown",
    "second done",
    "first done 0",
    "close",
];

fn closing_session(options: &Options) -> Session {
    let session = session_with(HOOKS, &["A", "B"], 0.2, options);
    lines(session.server());
    session
}

#[test]
fn a_close_runs_every_bound_function_at_once_and_then_ends_the_game() {
    let mut session = closing_session(&Options::default());
    let started = session.server().now();
    assert_eq!(session.close(CloseReason::DeveloperUpdate), 0);
    assert_eq!(lines(session.server()), ORDER);
    let took = session.server().now() - started;
    assert!((1.0..1.1).contains(&took), "{took}");
    for client in 0..2 {
        assert!(!session.is_connected(client));
        let notice = session.disconnect_notice(client).unwrap();
        assert_eq!(notice.reason, PlayerExitReason::Unknown);
    }
}

#[test]
fn the_order_check_fails_on_players_who_left_first_and_on_a_plain_drop() {
    let mut session = closing_session(&Options::default());
    session.leave(0);
    session.leave(1);
    session.close(CloseReason::DeveloperUpdate);
    assert_ne!(lines(session.server()), ORDER);
    let mut session = closing_session(&Options::default());
    session.run_for(2.0);
    assert!(lines(session.server()).is_empty());
}

#[test]
fn deferred_signals_and_functions_run_in_a_close_too() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    server.runtime.world_mut().signal_behavior = rook_lua::SignalBehavior::Deferred;
    add_script(&server, "ServerScriptService", "Setup", HOOKS);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(0.2);
    lines(session.server());
    session.close(CloseReason::DeveloperUpdate);
    assert_eq!(lines(session.server()), ORDER);
}

fn closing_time(source: &str, options: &Options) -> (usize, f64, Vec<String>) {
    let mut session = session_with(source, &[], 0.1, options);
    let started = session.server().now();
    let unfinished = session.close(CloseReason::ServerEmpty);
    let took = session.server().now() - started;
    (unfinished, took, lines(session.server()))
}

#[test]
fn a_close_waits_thirty_seconds_and_no_longer() {
    let waits = |seconds: f64| {
        format!("game:BindToClose(function() task.wait({seconds}) print('saved') end)")
    };
    let (unfinished, took, said) = closing_time(&waits(29.5), &Options::default());
    assert_eq!((unfinished, said), (0, vec!["saved".to_owned()]));
    assert!((29.5..29.6).contains(&took), "{took}");
    let (unfinished, took, said) = closing_time(&waits(31.0), &Options::default());
    assert_eq!(unfinished, 1);
    assert!((30.0..30.1).contains(&took), "{took}");
    assert_eq!(
        said,
        ["The server closed with 1 BindToClose function still running after 30 s"]
    );
    let quick = Options {
        close_timeout: Duration::from_secs(2),
        ..Options::default()
    };
    let (unfinished, took, _) = closing_time(&waits(29.5), &quick);
    assert_eq!(unfinished, 1);
    assert!((2.0..2.1).contains(&took), "{took}");
}

#[test]
fn a_bound_function_that_never_yields_or_fails_keeps_no_other_from_running() {
    let options = Options {
        script_timeout: Duration::from_millis(50),
        ..Options::default()
    };
    let (unfinished, _, said) = closing_time(
        r#"
        game:BindToClose(function() while true do end end)
        game:BindToClose(function() error("broken") end)
        game:BindToClose(function() print("saved") end)
        "#,
        &options,
    );
    assert_eq!(unfinished, 0);
    assert_eq!(said.len(), 3, "{said:#?}");
    assert!(said[0].contains("Script timeout"), "{said:#?}");
    assert!(said[1].contains("broken"), "{said:#?}");
    assert_eq!(said[2], "saved");
}

#[test]
fn functions_that_never_yield_share_the_time_a_close_has() {
    let options = Options {
        close_timeout: Duration::from_millis(200),
        ..Options::default()
    };
    let started = std::time::Instant::now();
    let (unfinished, _, _) = closing_time(
        "for _ = 1, 20 do game:BindToClose(function() while true do end end) end",
        &options,
    );
    assert!(unfinished >= 18, "{unfinished}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn nobody_joins_a_closing_server() {
    let mut server = Server::new(&Options::default()).unwrap();
    server.start();
    let mut host = ServerHost::new(server);
    host.join("A", 1).unwrap();
    host.begin_close(CloseReason::Moderation, Duration::from_secs(1));
    let refused = host.join("B", 2).unwrap_err();
    assert_eq!(refused.to_string(), "the server is closing");
    assert!(!host.is_connected(0));
}

#[test]
fn a_client_hears_close_when_its_game_ends() {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_local_script(
        &server,
        "Local",
        "game.Close:Connect(function() print('client close') end)",
    );
    let mut session = Session::new(server, Options::default());
    session.server_mut().start();
    session.join("A", 1).unwrap();
    session.run_for(0.2);
    assert!(lines(session.client(0).unwrap()).is_empty());
    session.close(CloseReason::Unknown);
    assert_eq!(lines(session.client(0).unwrap()), ["client close"]);
}
