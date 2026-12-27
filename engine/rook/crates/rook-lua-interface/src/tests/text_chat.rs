use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

fn player(dom: &mut Dom, players: InstanceId, name: &str, user_id: i64) -> InstanceId {
    let id = dom.create_by_name("Player").unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    dom.set_property_by_name(id, "UserId", Value::Int64(user_id))
        .unwrap();
    dom.set_property_by_name(id, "DisplayName", Value::String(name.to_owned()))
        .unwrap();
    dom.set_parent(id, Some(players)).unwrap();
    id
}

fn runtime(client: bool, names: &[(&str, i64)]) -> (Runtime, Vec<InstanceId>) {
    let mut dom = Dom::new();
    let service = dom.get_service("Players").unwrap();
    let ids = names
        .iter()
        .map(|(name, user_id)| player(&mut dom, service, name, *user_id))
        .collect::<Vec<_>>();
    if client && let Some(first) = ids.first() {
        dom.set_property_by_name(service, "LocalPlayer", Value::Ref(Some(first.to_ref())))
            .unwrap();
    }
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = client;
    (rt, ids)
}

fn run_in(rt: &Runtime, source: &str) -> Vec<String> {
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(rt, 0)
}

#[test]
fn add_user_async_is_server_only() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local channel = Instance.new("TextChannel")
        local ok, err = pcall(function() channel:AddUserAsync(1) end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false TextChannel:AddUserAsync can only be called on the server"]
    );
}

fn use_text_chat(rt: &Runtime) {
    let mut world = rt.world_mut();
    let chat = world.dom.get_service("TextChatService").unwrap();
    let version = rook_reflection::database()
        .enum_by_name("ChatVersion")
        .unwrap()
        .items
        .iter()
        .find(|item| item.0 == "TextChatService")
        .unwrap()
        .1;
    world
        .dom
        .set_property_by_name(chat, "ChatVersion", Value::Enum(version))
        .unwrap();
}

#[test]
fn a_channel_outside_the_service_and_a_legacy_place_are_refused() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local channel = Instance.new("TextChannel")
        print(select(2, pcall(function() channel:SendAsync("hi") end)))
        print(select(2, pcall(function() channel:DisplaySystemMessage("hi") end)))
        channel.Parent = game:GetService("TextChatService")
        print(select(2, pcall(function() channel:DisplaySystemMessage("hi") end)))
        "##,
    );
    assert_eq!(
        out,
        [
            "SendAsync error: TextChannel not a descendant of TextChatService",
            "DisplaySystemMessage error: TextChannel not a descendant of TextChatService",
            "TextChatService is not enabled. Check TextChatService.ChatVersion and make sure it is not set as ChatVersion.LegacyChatService.",
        ]
    );
}

#[test]
fn display_system_message_is_local_to_the_client() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    use_text_chat(&rt);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local channel = Instance.new("TextChannel")
        channel.Parent = chat
        local channelMessages, serviceMessages = {}, {}
        channel.MessageReceived:Connect(function(m) channelMessages[#channelMessages + 1] = m end)
        chat.MessageReceived:Connect(function(m) serviceMessages[#serviceMessages + 1] = m end)
        local m = channel:DisplaySystemMessage("hello", "meta")
        print(m.Text, m.Metadata, m.TextSource, m.TextChannel == channel, m.Status.Name, "[" .. m.PrefixText .. "]")
        print(#channelMessages, #serviceMessages, channelMessages[1] == m, serviceMessages[1] == m)
        "##,
    );
    assert_eq!(out, ["hello meta nil true Success []", "1 1 true true"]);
}

#[test]
fn display_system_message_is_client_only() {
    let (rt, _) = runtime(false, &[]);
    let out = run_in(
        &rt,
        r##"
        local channel = Instance.new("TextChannel")
        channel.Parent = game:GetService("TextChatService")
        local ok, err = pcall(function() channel:DisplaySystemMessage("hello") end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false TextChannel:DisplaySystemMessage can only be called on the client"]
    );
}

#[test]
fn send_async_is_client_only() {
    let (rt, _) = runtime(false, &[]);
    let out = run_in(
        &rt,
        r##"
        local channel = Instance.new("TextChannel")
        channel.Parent = game:GetService("TextChatService")
        local ok, err = pcall(function() channel:SendAsync("hi") end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false TextChannel:SendAsync can only be called on the client"]
    );
}

#[test]
fn a_message_keeps_when_it_was_sent() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    use_text_chat(&rt);
    let out = run_in(
        &rt,
        r##"
        local channel = Instance.new("TextChannel")
        channel.Parent = game:GetService("TextChatService")
        local before = DateTime.now().UnixTimestampMillis
        local m = channel:DisplaySystemMessage("hello")
        print(typeof(m.Timestamp), m.Timestamp.UnixTimestampMillis >= before)
        m.Timestamp = DateTime.fromUnixTimestamp(5)
        print(m.Timestamp.UnixTimestamp)
        print(pcall(function() m.Timestamp = 5 end))
        print(pcall(function() m.Timestamp = nil end))
        print(m.Timestamp.UnixTimestamp)
        "##,
    );
    assert_eq!(
        out,
        [
            "DateTime true",
            "5",
            "false Unable to assign property Timestamp. DateTime expected, got number",
            "false Unable to assign property Timestamp. DateTime expected, got nil",
            "5",
        ]
    );
}
