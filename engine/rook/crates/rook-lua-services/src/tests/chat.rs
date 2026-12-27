//! The legacy Chat service's scriptable members: `Chat:Chat` firing
//! `Chatted`, callback registration and invocation, bubble settings and
//! the deprecated per-player filter (docs/behavior/gui/chat-api.md).

use crate::tests::*;

/// [`run`] on a client.
fn run_client(source: &str, frames: u32) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source("Workspace.LocalScript", source, None)
        .unwrap();
    finish(&rt, frames)
}

#[track_caller]
fn expect_client(source: &str, frames: u32, lines: &[&str]) {
    let out = run_client(source, frames);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn chat_fires_chatted_on_every_connection() {
    expect(
        r##"
        local chat = game:GetService("Chat")
        local part = Instance.new("Part")
        local firsts, seconds = {}, {}
        local first = chat.Chatted:Connect(function(p, m, c)
            firsts[#firsts + 1] = tostring(p == part) .. " " .. m .. " " .. tostring(c)
        end)
        chat.Chatted:Connect(function(_, m)
            seconds[#seconds + 1] = m
        end)
        print(select("#", chat:Chat(part, "hello")))
        chat:Chat(part, "red", Enum.ChatColor.Red)
        print(firsts[1], firsts[2], seconds[1], seconds[2])
        first:Disconnect()
        chat:Chat(part, "after")
        print(#firsts, seconds[3])
        "##,
        0,
        &[
            "0",
            "true hello Enum.ChatColor.Blue true red Enum.ChatColor.Red hello red",
            "2 after",
        ],
    );
}

#[test]
fn chat_argument_errors_keep_the_event_from_firing() {
    expect(
        r#"
        local chat = game:GetService("Chat")
        local part = Instance.new("Part")
        local fired = 0
        chat.Chatted:Connect(function() fired += 1 end)
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() chat:Chat(nil, "x") end)
        check(function() chat:Chat(part) end)
        check(function() chat:Chat(part, "x", "Nope") end)
        check(function() chat:Chat(part, "x", Enum.Material.Wood) end)
        check(function() chat:Chat(part, "x", 99) end)
        check(function() chat:Chat(5, "x") end)
        print("fired", fired)
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Unable to cast string to ChatColor",
            "false Unable to cast Material to ChatColor",
            "false Unable to cast double to ChatColor",
            "false Unable to cast value to Object",
            "fired 0",
        ],
    );
}

#[test]
fn chat_callbacks_round_trip_and_replace() {
    expect(
        r##"
        local chat = game:GetService("Chat")
        chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, function(a, b)
            return a + b, "sum"
        end)
        local x, y = chat:InvokeChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, 2, 3)
        print(x, y)
        chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, function()
            return "replaced"
        end)
        print(chat:InvokeChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage))
        print(select("#", chat:InvokeChatCallback(Enum.ChatCallbackType.OnCreatingChatWindow, {})))
        "##,
        0,
        &["5 sum", "replaced", "0"],
    );
}

#[test]
fn chat_callback_arguments_are_checked() {
    expect(
        r#"
        local chat = game:GetService("Chat")
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage) end)
        check(function() chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, 5) end)
        check(function() chat:RegisterChatCallback("Nope", function() end) end)
        check(function() chat:InvokeChatCallback("Nope") end)
        "#,
        0,
        &[
            "false Argument 2 missing or nil",
            "false Unable to cast double to Function",
            "false Unable to cast string to ChatCallbackType",
            "false Unable to cast string to ChatCallbackType",
        ],
    );
}

#[test]
fn chat_callbacks_registered_on_a_server_are_server_side() {
    expect(
        r#"
        local chat = game:GetService("Chat")
        local function check(t) local ok, err = pcall(function()
            chat:RegisterChatCallback(t, function() end)
        end) print(ok, err) end
        check(Enum.ChatCallbackType.OnCreatingChatWindow)
        check(Enum.ChatCallbackType.OnClientFormattingMessage)
        check(Enum.ChatCallbackType.OnClientSendingMessage)
        check(Enum.ChatCallbackType.OnServerReceivingMessage)
        "#,
        0,
        &[
            "false Chat client callbacks can only be set from a local script.",
            "false Chat client callbacks can only be set from a local script.",
            "false Chat client callbacks can only be set from a local script.",
            "true nil",
        ],
    );
}

#[test]
fn chat_callbacks_registered_on_a_client_are_client_side() {
    expect_client(
        r#"
        local chat = game:GetService("Chat")
        local function check(t) local ok, err = pcall(function()
            chat:RegisterChatCallback(t, function() end)
        end) print(ok, err) end
        check(Enum.ChatCallbackType.OnCreatingChatWindow)
        check(Enum.ChatCallbackType.OnServerReceivingMessage)
        chat:RegisterChatCallback(Enum.ChatCallbackType.OnClientSendingMessage, function(v)
            return v * 2
        end)
        print(chat:InvokeChatCallback(Enum.ChatCallbackType.OnClientSendingMessage, 4))
        "#,
        0,
        &[
            "true nil",
            "false Chat:RegisterChatCallback: OnServerReceivingMessage can only be registered on the server",
            "8",
        ],
    );
}

#[test]
fn chat_callbacks_and_settings_are_per_lua_state() {
    let first = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    first
        .run_source(
            "Workspace.Script",
            r#"
            local chat = game:GetService("Chat")
            chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, function()
                return "first"
            end)
            "#,
            None,
        )
        .unwrap();
    let second = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    second
        .run_source(
            "Workspace.Script",
            r##"
            local chat = game:GetService("Chat")
            print(select("#", chat:InvokeChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage)))
            "##,
            None,
        )
        .unwrap();
    assert_eq!(finish(&second, 0), &["0"]);
}

#[test]
fn bubble_chat_settings_are_client_only_and_checked() {
    expect(
        r#"
        local chat = game:GetService("Chat")
        for _, settings in { "big", {}, { BubbleDuration = 10 } } do
            print(pcall(function() chat:SetBubbleChatSettings(settings) end))
        end
        print(pcall(function() chat:SetBubbleChatSettings() end))
        "#,
        0,
        &[
            "false SetBubbleChatSettings can only be called from the client",
            "false SetBubbleChatSettings can only be called from the client",
            "false SetBubbleChatSettings can only be called from the client",
            "false Argument 1 missing or nil",
        ],
    );
    expect_client(
        r##"
        local chat = game:GetService("Chat")
        print(select("#", chat:SetBubbleChatSettings({ TextSize = 20 })))
        local function check(v)
            local ok, err = pcall(function() chat:SetBubbleChatSettings(v) end)
            print(ok, err)
        end
        check({})
        check({ Unknown = 1 })
        check(nil)
        check("big")
        "##,
        0,
        &[
            "0",
            "true nil",
            "true nil",
            "false Argument 1 missing or nil",
            "true nil",
        ],
    );
}

#[test]
fn filter_for_player_passes_text_through_on_the_server_only() {
    let out = run_with_player(
        false,
        r#"
        local chat = game:GetService("Chat")
        local player = shared.player
        print(chat:FilterStringForPlayerAsync("hello", player))
        for _, player in { false, Instance.new("Part") } do
            print(pcall(function() chat:FilterStringForPlayerAsync("hello", player or nil) end))
        end
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "hello",
            "false Argument 2 missing or nil",
            "false Argument 2 is invalid: expected 'Player' instance type",
        ]
    );
    let out = run_with_player(
        true,
        r#"
        local chat = game:GetService("Chat")
        local player = shared.player
        print(pcall(function() chat:FilterStringForPlayerAsync("hello", player) end))
        print(pcall(function() chat:FilterStringForPlayerAsync("hello", workspace) end))
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "false Chat:FilterStringForPlayerAsync can only be called on the server",
            "false Argument 2 is invalid: expected 'Player' instance type",
        ]
    );
}

#[test]
fn a_clients_chat_input_bar_keeps_its_key_when_unknown_is_written() {
    let mut dom = Dom::new();
    let chat = dom.get_service("TextChatService").unwrap();
    let bar = dom.create_by_name("ChatInputBarConfiguration").unwrap();
    dom.set_parent(bar, Some(chat)).unwrap();
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local bar = game.TextChatService.ChatInputBarConfiguration
        local seen, answer = {}, nil
        bar.Changed:Connect(function(name)
            if name ~= "KeyboardKeyCode" then
                return
            end
            table.insert(seen, "general-" .. bar.KeyboardKeyCode.Name)
            if answer and bar.KeyboardKeyCode == Enum.KeyCode.Unknown then
                bar.KeyboardKeyCode = answer
            end
        end)
        bar:GetPropertyChangedSignal("KeyboardKeyCode"):Connect(function()
            table.insert(seen, "property-" .. bar.KeyboardKeyCode.Name)
        end)
        local function write(key)
            table.clear(seen)
            bar.KeyboardKeyCode = key
            print(bar.KeyboardKeyCode.Name, table.concat(seen, ","))
        end
        write(Enum.KeyCode.A)
        write(Enum.KeyCode.A)
        write(Enum.KeyCode.Unknown)
        answer = Enum.KeyCode.B
        write(Enum.KeyCode.Unknown)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "A general-A,property-A",
            "A ",
            "A general-None,general-A,property-A,property-A",
            "B general-None,general-B,property-B,property-B",
        ]
    );

    let start = rt.world().dom.journal().end();
    rt.record_dispatches();
    let refused = r#"
        local bar = game.TextChatService.ChatInputBarConfiguration
        bar.Changed:Connect(function() print("general") end)
        bar.KeyboardKeyCode = Enum.KeyCode.Unknown
        "#;
    rt.run_source("Workspace.LocalScript", refused, None)
        .unwrap();
    assert_eq!(finish(&rt, 0), ["general", "general"]);
    rt.dispatch_unrecorded(start);
    assert!(finish(&rt, 0).is_empty(), "nothing fires a second time");
}
