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
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = client;
    (rt, ids)
}

fn run_in(rt: &Runtime, source: &str) -> Vec<String> {
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(rt, 0)
}

#[test]
fn direct_chat_lists_only_users_in_the_server() {
    let (rt, _) = runtime(false, &[("Alice", 1), ("Bob", 2), ("Carol", 3)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local function show(ids)
            local parts = {}
            for i = 1, #ids do parts[i] = tostring(ids[i]) end
            print(table.concat(parts, " "))
        end
        show(chat:CanUsersDirectChatAsync(1, {2, 99, 3}))
        show(chat:CanUsersDirectChatAsync(2, {1, 1}))
        show(chat:CanUsersDirectChatAsync(1, {}))
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() chat:CanUsersDirectChatAsync(99, {1}) end)
        check(function() chat:CanUsersDirectChatAsync(nil, {1}) end)
        check(function() chat:CanUsersDirectChatAsync(1, "nope") end)
        check(function() chat:CanUsersDirectChatAsync(1, {true}) end)
        show(chat:CanUsersDirectChatAsync(1, {2, nil, 3}))
        check(function() chat:CanUsersDirectChatAsync(1, {a = 2}) end)
        "##,
    );
    assert_eq!(
        out,
        [
            "2 3",
            "1 1",
            "",
            "false TextChatService:CanUsersDirectChatAsync: user 99 is not in this server",
            "false Argument 1 missing or nil",
            "false Unable to cast string to Array",
            "false Unable to cast bool to int64",
            "2",
            "false Unable to cast Dictionary to Array",
        ]
    );
}

#[test]
fn direct_chat_is_server_only() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local ok, err = pcall(function() return chat:CanUsersDirectChatAsync(1, {1}) end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false TextChatService:CanUsersDirectChatAsync can only be called on the server"]
    );
}

#[test]
fn display_bubble_reports_its_message() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local part = Instance.new("Part", workspace)
        local order = {}
        chat.OnBubbleAdded = function(m, adornee)
            order[#order + 1] = "callback " .. m.Text .. " " .. tostring(adornee == part)
        end
        chat.BubbleDisplayed:Connect(function(p, m)
            order[#order + 1] = "event " .. m.Text .. " " .. tostring(p == part)
            print(m.Status.Name, #m.MessageId > 0, typeof(m.Timestamp), m.TextSource, m.TextChannel, m.PrefixText == "")
        end)
        print(select("#", chat:DisplayBubble(part, "hello")))
        print(order[1], order[2])
        chat:DisplayBubble(part, "again")
        print(order[3], order[4])
        "##,
    );
    assert_eq!(
        out,
        [
            "Success true DateTime nil nil true",
            "0",
            "callback hello true event hello true",
            "Success true DateTime nil nil true",
            "callback again true event again true",
        ]
    );
}

#[test]
fn display_bubble_takes_a_placed_part_or_character_on_either_side() {
    let (rt, _) = runtime(false, &[]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local part = Instance.new("Part", workspace)
        local model = Instance.new("Model", workspace)
        chat.BubbleDisplayed:Connect(function() print("shown") end)
        local function show(target, text) print(pcall(function() chat:DisplayBubble(target, text) end)) end
        show(part, "hi")
        show(model, "hi")
        show(part, "")
        show(Instance.new("Folder", workspace), "hi")
        show(Instance.new("Part"), "hi")
        Instance.new("Humanoid", model)
        show(model, "hi")
        "##,
    );
    assert_eq!(
        out,
        [
            "shown",
            "true",
            "false partOrCharacter is not a legal character",
            "false message must be non-empty",
            "false partOrCharacter must be a Part or a Character",
            "false partOrCharacter must be in the Workspace",
            "shown",
            "true",
        ]
    );
}

#[test]
fn display_bubble_argument_errors() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() chat:DisplayBubble(nil, "x") end)
        check(function() chat:DisplayBubble(workspace) end)
        check(function() chat:DisplayBubble(Instance.new("Part", workspace), {}) end)
        check(function() chat:DisplayBubble(5, "x") end)
        "##,
    );
    assert_eq!(
        out,
        [
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "true nil",
            "false Unable to cast value to Object",
        ]
    );
}

#[test]
fn chat_groups_are_unavailable_offline() {
    let (rt, _) = runtime(false, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local alice = game:GetService("Players"):FindFirstChild("Alice")
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() return chat:GetChatGroupsAsync({alice}) end)
        check(function() return chat:GetChatGroupsAsync({}) end)
        check(function() return chat:GetChatGroupsAsync("nope") end)
        check(function() return chat:GetChatGroupsAsync({5}) end)
        "##,
    );
    assert_eq!(
        out,
        [
            "false TextChatService:GetChatGroupsAsync requires Roblox web services and is not available offline",
            "false TextChatService:GetChatGroupsAsync requires Roblox web services and is not available offline",
            "false Expected table argument, got string",
            "false Unable to cast value to Object",
        ]
    );
}

#[test]
fn chat_groups_are_server_only() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local ok, err = pcall(function() return chat:GetChatGroupsAsync({}) end)
        print(ok, err)
        "##,
    );
    assert_eq!(
        out,
        ["false TextChatService:GetChatGroupsAsync can only be called on the server"]
    );
}

#[test]
fn add_user_async_creates_once_and_refuses_absent_users() {
    let (rt, _) = runtime(false, &[("Alice", 1), ("Bob", 2)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local channel = Instance.new("TextChannel")
        channel.Parent = chat
        local source, created = channel:AddUserAsync(1)
        print(source.Name, source.UserId, source.CanSend, source.Parent == channel, created)
        local again, made = channel:AddUserAsync(1)
        print(again == source, made, #channel:GetChildren())
        local none, ok = channel:AddUserAsync(99)
        print(none, ok)
        source:Destroy()
        local fresh, made2 = channel:AddUserAsync(1)
        print(fresh ~= source, made2, #channel:GetChildren())
        local function check(f) local ok, err = pcall(f); print(ok, err) end
        check(function() channel:AddUserAsync("x") end)
        check(function() channel:AddUserAsync(nil) end)
        "##,
    );
    assert_eq!(
        out,
        [
            "Alice 1 true true true",
            "true false 1",
            "nil false",
            "true true 1",
            "false Unable to cast string to User",
            "false Argument 1 missing or nil",
        ]
    );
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

#[test]
fn a_direct_chat_request_is_taken_once_and_leaves_the_channel_as_it_was() {
    let (rt, _) = runtime(false, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local alice = game:GetService("Players"):FindFirstChild("Alice")
        for _, parent in { chat, false } do
            local channel = Instance.new("TextChannel")
            channel.Parent = parent or nil
            local function set(requester)
                print(pcall(function() channel:SetDirectChatRequester(requester) end))
                print(channel.DirectChatRequester, #channel:GetChildren())
            end
            set(nil)
            set(workspace)
            set(alice)
            set(alice)
            set(nil)
        end
        "##,
    );
    let present = "false TextChannel:SetDirectChatRequester: Cannot setDirectChatRequest when it is already present";
    let none = "false TextChannel:SetDirectChatRequester: Player object must not be nil";
    let once = [
        none, "nil 0", none, "nil 0", "true", "nil 0", present, "nil 0", present, "nil 0",
    ];
    assert_eq!(out, [once, once].concat());
}

#[test]
fn a_client_cannot_set_the_requester_of_a_placed_channel() {
    let (rt, _) = runtime(true, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local alice = game:GetService("Players"):FindFirstChild("Alice")
        local placed = Instance.new("TextChannel", game:GetService("TextChatService"))
        for _, channel in { placed, Instance.new("TextChannel") } do
            print(pcall(function() channel:SetDirectChatRequester(alice) end))
        end
        "##,
    );
    assert_eq!(
        out,
        [
            "false TextChannel:SetDirectChatRequester can only be called on the server",
            "true",
        ]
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

fn channel_with_source(dom: &mut Dom) -> InstanceId {
    let chat = dom.get_service("TextChatService").unwrap();
    let channel = dom.create_by_name("TextChannel").unwrap();
    dom.set_name(channel, "TestChannel".into()).unwrap();
    dom.set_parent(channel, Some(chat)).unwrap();
    let source = dom.create_by_name("TextSource").unwrap();
    dom.set_property_by_name(source, "UserId", Value::Int64(1))
        .unwrap();
    dom.set_property_by_name(source, "CanSend", Value::Bool(true))
        .unwrap();
    dom.set_parent(source, Some(channel)).unwrap();
    channel
}

#[test]
fn send_async_checks_metadata_length() {
    let mut dom = Dom::new();
    let service = dom.get_service("Players").unwrap();
    let alice = player(&mut dom, service, "Alice", 1);
    dom.set_property_by_name(service, "LocalPlayer", Value::Ref(Some(alice.to_ref())))
        .unwrap();
    channel_with_source(&mut dom);
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let out = run_in(
        &rt,
        r##"
        local chat = game:GetService("TextChatService")
        local channel = chat:FindFirstChild("TestChannel")
        local sending = 0
        chat.SendingMessage:Connect(function() sending += 1 end)
        local m = channel:SendAsync("hi", string.rep("x", 201))
        print(m.Text == "", m.Metadata == "", m.Status.Name, sending)
        local ok = channel:SendAsync("hi", string.rep("x", 200))
        print(ok.Status.Name, #ok.Metadata, sending)
        "##,
    );
    assert_eq!(out, ["true true Success 0", "Sending 200 1"]);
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
fn text_sources_belong_to_their_channel() {
    let (rt, _) = runtime(false, &[("Alice", 1)]);
    let out = run_in(
        &rt,
        r##"
        local first, second = Instance.new("TextChannel"), Instance.new("TextChannel")
        local a = first:AddUserAsync(1)
        local b = second:AddUserAsync(1)
        print(a ~= b, a.Parent == first, b.Parent == second, #first:GetChildren(), #second:GetChildren())
        b:Destroy()
        print(#first:GetChildren(), #second:GetChildren())
        "##,
    );
    assert_eq!(out, ["true true true 1 1", "1 0"]);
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
