use super::*;
use crate::session::Session;

const REMOTES: &str = r#"
    local remotes = game:GetService("ReplicatedStorage")
    local function add(class, name)
        local made = Instance.new(class)
        made.Name = name
        made.Parent = remotes
        return made
    end
    add("RemoteEvent", "Event")
    add("RemoteFunction", "Ask")
    add("RemoteFunction", "AskBack")
"#;

fn session() -> Session {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    server.run_extra_script(REMOTES).unwrap();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(0.2);
    lines(session.server());
    session
}

#[test]
fn a_client_hears_the_events_sent_before_it_listened() {
    let mut session = session();
    session
        .server()
        .run_extra_script("for i = 1, 20 do game.ReplicatedStorage.Event:FireAllClients(i) end")
        .unwrap();
    session.run_for(0.2);
    session
        .client(0)
        .unwrap()
        .run_extra_script(
            "heard = {}
            game.ReplicatedStorage.Event.OnClientEvent:Connect(function(i)
                table.insert(heard, i)
                if i == 20 then print(table.concat(heard, ' ')) end
            end)",
        )
        .unwrap();
    session.run_for(0.2);
    let want: Vec<String> = (1..=20).map(|i| i.to_string()).collect();
    assert_eq!(lines(session.client(0).unwrap()), [want.join(" ")]);
}

#[test]
fn an_invoke_waits_for_its_callback_both_ways() {
    let mut session = session();
    let client = session.client(0).unwrap();
    client
        .run_extra_script(
            "task.spawn(function() print('client got', game.ReplicatedStorage.Ask:InvokeServer(2)) end)",
        )
        .unwrap();
    session
        .server()
        .run_extra_script(
            "task.spawn(function()
                print('server got', game.ReplicatedStorage.AskBack:InvokeClient(game.Players.A, 3))
            end)",
        )
        .unwrap();
    session.run_for(0.3);
    assert!(lines(session.client(0).unwrap()).is_empty());
    assert!(lines(session.server()).is_empty());
    session
        .server()
        .run_extra_script(
            "game.ReplicatedStorage.Ask.OnServerInvoke = function(_, n) return n * 10 end",
        )
        .unwrap();
    session
        .client(0)
        .unwrap()
        .run_extra_script(
            "game.ReplicatedStorage.AskBack.OnClientInvoke = function(n) return n * 10 end",
        )
        .unwrap();
    session.run_for(0.3);
    assert_eq!(lines(session.client(0).unwrap()), ["client got 20"]);
    assert_eq!(lines(session.server()), ["server got 30"]);
}

#[test]
fn an_event_sent_after_an_instance_arrived_names_it() {
    let mut session = session();
    (session.client(0).unwrap())
        .run_extra_script(
            "game.ReplicatedStorage.Event.OnClientEvent:Connect(function(made)
                print('heard', made.Name, made.Parent.Name)
            end)",
        )
        .unwrap();
    session
        .server()
        .run_extra_script(
            "local made = Instance.new('Folder')
            made.Name = 'Made'
            made.Parent = game.ReplicatedStorage
            task.wait(0.1)
            game.ReplicatedStorage.Event:FireAllClients(made)",
        )
        .unwrap();
    session.run_for(0.4);
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["heard Made ReplicatedStorage"]
    );
}
