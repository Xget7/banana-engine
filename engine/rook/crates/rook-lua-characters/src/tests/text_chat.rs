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
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.world_mut().chat_permissions = Some(crate::runtime::world::ChatPermissions {
        groups: [(1, 0)].into(),
        direct: Default::default(),
    });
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
