//! TextChatService messages as a client sees them.

use crate::tests::*;
use rook_types::Value;

fn chat_options() -> Options {
    Options {
        chat_permissions: Some(crate::ChatPermissions {
            groups: [(1, 0), (2, 0), (3, 1)].into(),
            direct: [(1, 2)].into(),
        }),
        ..Options::default()
    }
}

#[test]
fn chat_checks_the_sender_and_each_recipient_even_if_the_client_allows_more() {
    let mut server = text_chat_server();
    add_local_script(
        &server,
        "Talk",
        r#"
        local chat = game:GetService("TextChatService")
        local me = game.Players.LocalPlayer
        local general = chat:WaitForChild("TextChannels"):WaitForChild("RBXGeneral")
        general:WaitForChild(me.Name)
        chat.MessageReceived:Connect(function(m) print("got", m.Text) end)
        task.wait(0.4)
        print(general:SendAsync(me.Name).Status.Name)
    "#,
    );
    server.start();
    let mut options = chat_options();
    options
        .chat_permissions
        .as_mut()
        .unwrap()
        .groups
        .insert(4, 0);
    let mut session = Session::new(server, options);
    let clients = (1..=5)
        .map(|id| session.join(&format!("P{id}"), id).unwrap())
        .collect::<Vec<_>>();
    session.run_for(1.0);
    let output = |index| {
        let mut log = lines(session.client(index).unwrap());
        log.sort();
        log
    };
    for &id in &clients[..2] {
        assert_eq!(output(id), ["Sending", "got P1", "got P2"]);
    }
    assert_eq!(output(clients[2]), ["Sending", "got P3"]);
    assert_eq!(output(clients[3]), ["Sending"]);
    assert_eq!(output(clients[4]), ["InvalidTextChannelPermissions"]);
}

fn text_chat_server() -> Server {
    let mut dom = rook_dom::Dom::new();
    let chat = dom.get_service("TextChatService").unwrap();
    let version = dom.database().enum_by_name("ChatVersion").unwrap();
    let item = version.items.iter().find(|i| i.0 == "TextChatService");
    let value = Value::Enum(item.unwrap().1);
    dom.set_property_by_name(chat, "ChatVersion", value)
        .unwrap();
    crate::ensure_terrain(&mut dom);
    Server::with_dom(dom, &chat_options(), crate::Role::Server).unwrap()
}

#[test]
fn a_legacy_chat_place_has_no_channels_on_either_side() {
    let mut server = Server::new(&chat_options()).unwrap();
    server.start();
    let mut session = Session::new(server, chat_options());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.1);
    for data_model in [session.server(), session.client(index).unwrap()] {
        let w = data_model.runtime().world();
        let chat = w.dom.find_service("TextChatService").unwrap();
        assert!(
            w.dom
                .find_first_child(chat, "TextChannels", false)
                .is_none()
        );
    }
}

/// A game colors names in `OnIncomingMessage`. The sender's own copy is
/// colored before `SendAsync` returns, the chat window's first look at it,
/// with the service's callback before the channel's, as in Studio 0.747.
#[test]
fn the_senders_own_message_is_restyled_before_it_shows() {
    let server = text_chat_server();
    let sp = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        sp,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "Colors",
        r#"
        local chat = game:GetService("TextChatService")
        local general = chat:WaitForChild("TextChannels"):WaitForChild("RBXGeneral")
        while not general:FindFirstChildOfClass("TextSource") do task.wait() end
        chat.OnIncomingMessage = function(m)
            print("service", m.Status.Name, m.PrefixText)
            local p = Instance.new("TextChatMessageProperties")
            p.PrefixText = "<font color='#ff0000'>" .. m.PrefixText .. "</font>"
            return p
        end
        general.OnIncomingMessage = function(m)
            print("channel", m.Status.Name, m.PrefixText)
        end
        print("returned", general:SendAsync("hi").PrefixText)
        "#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, chat_options());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.0);
    let colored = "<font color='#ff0000'>Player1:</font>";
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "service Sending Player1:".to_owned(),
            format!("channel Sending {colored}"),
            format!("returned {colored}"),
            "service Success Player1:".to_owned(),
            format!("channel Success {colored}"),
        ]
    );
}

/// Roblox's chat window shows its input bar only when the local player's
/// `ChatAvailabilityStatus` reads `Enabled`; the property isn't
/// replicated, so the client gives its own player that.
#[test]
fn the_local_player_may_chat() {
    let mut server = Server::new(&chat_options()).unwrap();
    server.start();
    let mut session = Session::new(server, chat_options());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(0.1);
    let client = session.client(index).unwrap();
    let w = client.runtime().world();
    let players = w.dom.find_service("Players").unwrap();
    let local = w.dom.ref_property(players, "LocalPlayer").unwrap();
    assert_eq!(
        w.dom
            .string_property(local, "ChatAvailabilityStatus")
            .as_deref(),
        Some("Enabled")
    );
    let chat = w.dom.find_service("TextChatService").unwrap();
    assert_eq!(
        w.dom.bool_property(chat, "ChatTranslationEnabled"),
        Some(true)
    );
}

/// A whisper channel takes only the TextSources the server put in it: all
/// three players are in the server, but the third was never added, so only
/// the first two see either message.
#[test]
fn a_whisper_channel_delivers_only_to_its_sources() {
    let server = text_chat_server();
    add_under(
        &server,
        service(&server, "ServerScriptService"),
        "Script",
        "Whisper",
        r#"
        local chat = game:GetService("TextChatService")
        local players = game:GetService("Players")
        local channel = Instance.new("TextChannel")
        channel.Name = "Whisper"
        channel.Parent = chat
        players.PlayerAdded:Connect(function(player)
            if player.Name == "Player1" then
                channel:SetDirectChatRequester(player)
            end
            if player.Name ~= "Player3" then
                channel:AddUserAsync(player.UserId)
            end
        end)
        "#,
    );
    add_local_script(
        &server,
        "Talk",
        r#"
        local chat = game:GetService("TextChatService")
        local players = game:GetService("Players")
        local channel = chat:WaitForChild("Whisper")
        while not channel:FindFirstChildOfClass("TextSource") do task.wait() end
        channel.MessageReceived:Connect(function(m)
            print("got", m.Text)
        end)
        task.delay(0.5, function()
            channel:SendAsync("from " .. players.LocalPlayer.Name)
        end)
        "#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, chat_options());
    let first = session.join("Player1", 1).unwrap();
    let second = session.join("Player2", 2).unwrap();
    let third = session.join("Player3", 3).unwrap();
    session.run_for(1.0);
    let got = |index: usize| {
        let mut lines = lines(session.client(index).unwrap());
        lines.sort();
        lines
    };
    let expected = ["got from Player1".to_owned(), "got from Player2".to_owned()];
    assert_eq!(got(first), expected);
    assert_eq!(got(second), expected);
    assert!(got(third).is_empty());
}

/// `AddPlayersOnJoin` makes a channel take every joining player; a channel
/// without it takes none.
#[test]
fn add_players_on_join_adds_each_joining_player() {
    let server = text_chat_server();
    add_under(
        &server,
        service(&server, "ServerScriptService"),
        "Script",
        "OptIn",
        r#"
        local chat = game:GetService("TextChatService")
        local channel = Instance.new("TextChannel")
        channel.Name = "OptIn"
        channel.AddPlayersOnJoin = true
        channel.Parent = chat
        local off = Instance.new("TextChannel")
        off.Name = "OptOut"
        off.Parent = chat
        "#,
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, chat_options());
    session.join("Player1", 1).unwrap();
    session.run_for(0.2);
    session.join("Player2", 2).unwrap();
    session.run_for(0.2);
    let dom = &session.server().runtime.world().dom;
    let chat = dom.find_service("TextChatService").unwrap();
    let sources = |name: &str| {
        let channel = dom.find_first_child(chat, name, false).unwrap();
        dom.children(channel)
            .iter()
            .filter(|&&id| dom.is_a(id, "TextSource"))
            .count()
    };
    assert_eq!(sources("OptIn"), 2);
    assert_eq!(sources("OptOut"), 0);
}

const COMMANDS: &str = r#"
    local chat = game:GetService("TextChatService")
    local general = chat:WaitForChild("TextChannels"):WaitForChild("RBXGeneral")
    local function command(name, alias, mode, deliver, second)
        local c = Instance.new("TextChatCommand")
        c.Name, c.PrimaryAlias, c.SecondaryAlias = name, alias, second or ""
        c.MatchMode, c.DeliverMessage = Enum.TextChatCommandMatchMode[mode], deliver
        c.Parent = chat
        return c
    end
    command("Wave", "/wave", "StartsWith", false, "/W")
    command("Exact", "exactly", "Exact", false)
    command("Word", "GoOd", "WholeWord", true, "nice")
    command("Short", "!", "WholeWord", false)
    command("One", "?", "StartsWith", false)
    command("Off", "/off", "StartsWith", false).Enabled = false
    command("Loud", "sunk", "WholeWord", true)
    command("Sink", "sunk", "Exact", false)
    local other = Instance.new("TextChannel")
    other.Name = "Other"
    other.Parent = chat
    local scoped = command("Scoped", "/scoped", "StartsWith", false)
    scoped.Parent = other
    local function listen(c)
        c.Triggered:Connect(function(source, text) print("server", c.Name, source.Name, text) end)
    end
    for _, c in chat:GetDescendants() do
        if c:IsA("TextChatCommand") then listen(c) end
    end
    game:GetService("Players").PlayerAdded:Connect(function(player) other:AddUserAsync(player.UserId) end)
"#;

fn say(messages: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let server = text_chat_server();
    add_under(
        &server,
        service(&server, "ServerScriptService"),
        "Script",
        "Commands",
        COMMANDS,
    );
    add_local_script(
        &server,
        "Talk",
        &format!(
            r#"
        local chat = game:GetService("TextChatService")
        local me = game:GetService("Players").LocalPlayer
        local general = chat:WaitForChild("TextChannels"):WaitForChild("RBXGeneral")
        local other = chat:WaitForChild("Other")
        other:WaitForChild("Scoped")
        while not (general:FindFirstChild(me.Name) and other:FindFirstChild(me.Name)) do task.wait() end
        for _, c in chat:GetDescendants() do
            if c:IsA("TextChatCommand") then
                c.Triggered:Connect(function(source, text) print("command", c.Name, source.Name, text) end)
            end
        end
        chat.SendingMessage:Connect(function(m) print("sending", m.Text) end)
        chat.MessageReceived:Connect(function(m) print("got", m.Text) end)
        if me.Name == "Player1" then
            task.wait(0.3)
            {messages}
        end
        "#
        ),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, chat_options());
    let first = session.join("Player1", 1).unwrap();
    let second = session.join("Player2", 2).unwrap();
    session.run_for(1.5);
    (
        lines(session.client(first).unwrap()),
        lines(session.client(second).unwrap()),
        lines(session.server()),
    )
}

#[test]
fn a_command_message_reaches_the_sender_and_the_server_only() {
    let (sender, other, server) = say(r#"
        task.spawn(general.SendAsync, general, "/WAVE hello")
        task.spawn(general.SendAsync, general, "/w")
        task.spawn(general.SendAsync, general, "/waves")
        "#);
    assert_eq!(
        sender,
        [
            "command Wave Player1 /WAVE hello",
            "command Wave Player1 /w",
            "sending /waves",
            "got /waves"
        ]
    );
    assert_eq!(other, ["got /waves"]);
    assert_eq!(
        server,
        ["server Wave Player1 /WAVE hello", "server Wave Player1 /w"]
    );
}

#[test]
fn match_modes_decide_what_triggers_a_command() {
    let (sender, _, server) = say(r#"
        for _, text in {
            "Exactly", "exactly so", "Not exactly", "a GOOD day", "good!", "goods", "nice good", "no! no", "?", "? what",
            "/off", "hi /wave",
        } do
            task.spawn(general.SendAsync, general, text)
        end
        "#);
    let commands = |lines: &[String], side: &str| -> Vec<String> {
        lines
            .iter()
            .filter_map(|l| l.strip_prefix(side).map(str::to_owned))
            .collect()
    };
    let expected = [
        "Exact Player1 Exactly",
        "Word Player1 GoOd",
        "Word Player1 GoOd",
        "Word Player1 GoOd",
        "One Player1 ?",
        "One Player1 ? what",
    ];
    assert_eq!(commands(&sender, "command "), expected);
    assert_eq!(commands(&server, "server "), expected);
    assert_eq!(
        commands(&sender, "got "),
        [
            "exactly so",
            "Not exactly",
            "a GOOD day",
            "good!",
            "goods",
            "nice good",
            "no! no",
            "/off",
            "hi /wave"
        ]
    );
}

#[test]
fn a_command_that_sinks_the_message_silences_those_that_deliver_it() {
    let (sender, other, server) = say(r#"
        task.spawn(general.SendAsync, general, "sunk")
        task.spawn(general.SendAsync, general, "now sunk")
        "#);
    assert_eq!(
        sender,
        [
            "command Sink Player1 sunk",
            "command Loud Player1 sunk",
            "sending now sunk",
            "got now sunk"
        ]
    );
    assert_eq!(other, ["got now sunk"]);
    assert_eq!(
        server,
        ["server Sink Player1 sunk", "server Loud Player1 sunk"]
    );
}

#[test]
fn a_command_in_a_channel_hears_only_that_channel() {
    let (sender, _, server) = say(r#"
        task.spawn(general.SendAsync, general, "/scoped")
        task.spawn(other.SendAsync, other, "/scoped")
        task.spawn(other.SendAsync, other, "/wave")
        "#);
    assert_eq!(
        sender,
        [
            "sending /scoped",
            "command Scoped Player1 /scoped",
            "command Wave Player1 /wave",
            "got /scoped"
        ]
    );
    assert_eq!(
        server,
        ["server Scoped Player1 /scoped", "server Wave Player1 /wave"]
    );
}
