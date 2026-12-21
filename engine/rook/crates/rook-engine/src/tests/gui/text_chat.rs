//! TextChatService messages as a client sees them.

use crate::tests::*;

/// A game colors names in `OnIncomingMessage`. The sender's own copy is
/// colored before `SendAsync` returns, the chat window's first look at it,
/// with the service's callback before the channel's, as in Studio 0.747.
#[test]
fn the_senders_own_message_is_restyled_before_it_shows() {
    let server = Server::new(&Options::default()).unwrap();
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
    let mut session = Session::new(server, Options::default());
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
    let mut server = Server::new(&Options::default()).unwrap();
    server.start();
    let mut session = Session::new(server, Options::default());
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
}

/// A whisper channel takes only the TextSources the server put in it: all
/// three players are in the server, but the third was never added, so only
/// the first two see either message.
#[test]
fn a_whisper_channel_delivers_only_to_its_sources() {
    let server = Server::new(&Options::default()).unwrap();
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
            if not channel.DirectChatRequester then
                channel:SetDirectChatRequester(player)
            elseif player.Name ~= "Player3" then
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
    let mut session = Session::new(server, Options::default());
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
    let server = Server::new(&Options::default()).unwrap();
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
    let mut session = Session::new(server, Options::default());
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
