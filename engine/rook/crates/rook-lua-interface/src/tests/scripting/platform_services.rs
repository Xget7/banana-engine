use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_types::Value;

fn server_with_two_players() -> Runtime {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    for (name, id) in [("Here", 42), ("There", 43)] {
        let player = dom.create_by_name("Player").unwrap();
        dom.set_name(player, name.to_owned()).unwrap();
        dom.set_property_by_name(player, "UserId", Value::Int64(id))
            .unwrap();
        dom.set_parent(player, Some(players)).unwrap();
    }
    crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

const ASK: &str = r#"
    local function ask(label, service, name, ...)
        local target = game:GetService(service)
        local ok, problem = pcall(target[name], target, ...)
        print(label, if ok then "answered" elseif string.find(problem, "lookup unavailable") then "unavailable" else "refused")
    end
"#;

#[test]
fn chat_permission_is_unavailable_only_where_it_may_be_asked() {
    let rt = server_with_two_players();
    rt.run_source(
        "Script",
        &format!(
            r#"{ASK}
        local players = game:GetService("Players")
        local here, there, gone = players.Here.User, players.There.User, User.fromId(999)
        ask("one present", "TextChatService", "CanUserChatAsync", here)
        ask("one absent", "TextChatService", "CanUserChatAsync", gone)
        ask("one missing", "TextChatService", "CanUserChatAsync")
        ask("one invalid", "TextChatService", "CanUserChatAsync", "x")
        ask("both present", "TextChatService", "CanUsersChatAsync", here, there)
        ask("sender absent", "TextChatService", "CanUsersChatAsync", gone, there)
        ask("receiver absent", "TextChatService", "CanUsersChatAsync", here, gone)
        ask("receiver missing", "TextChatService", "CanUsersChatAsync", here)
        ask("legacy one present", "Chat", "CanUserChatAsync", 42)
        ask("legacy one absent", "Chat", "CanUserChatAsync", 999)
        ask("legacy both present", "Chat", "CanUsersChatAsync", 42, 43)
        ask("legacy receiver absent", "Chat", "CanUsersChatAsync", 42, 999)
        "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "one present unavailable",
            "one absent refused",
            "one missing refused",
            "one invalid refused",
            "both present unavailable",
            "sender absent refused",
            "receiver absent refused",
            "receiver missing refused",
            "legacy one present unavailable",
            "legacy one absent refused",
            "legacy both present unavailable",
            "legacy receiver absent refused",
        ]
    );
}

#[test]
fn a_client_is_refused_permission_questions_about_other_players() {
    let rt = server_with_two_players();
    {
        let mut world = rt.world_mut();
        let players = world.dom.find_service("Players").unwrap();
        let here = world.dom.children(players)[0];
        world
            .dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(here.to_ref())))
            .unwrap();
        world.is_client = true;
    }
    rt.run_source(
        "Script",
        &format!(
            r#"{ASK}
        local players = game:GetService("Players")
        local here, there = players.Here, players.There
        ask("own", "TextChatService", "CanUserChatAsync", here.User)
        ask("other", "TextChatService", "CanUserChatAsync", there.User)
        ask("pair", "TextChatService", "CanUsersChatAsync", here.User, there.User)
        ask("legacy own", "Chat", "CanUserChatAsync", 42)
        ask("legacy other", "Chat", "CanUserChatAsync", 43)
        ask("legacy pair", "Chat", "CanUsersChatAsync", 42, 43)
        ask("own policy", "PolicyService", "GetPolicyInfoForPlayerAsync", here)
        ask("other policy", "PolicyService", "GetPolicyInfoForPlayerAsync", there)
        "#
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 1),
        [
            "own unavailable",
            "other refused",
            "pair refused",
            "legacy own unavailable",
            "legacy other refused",
            "legacy pair refused",
            "own policy unavailable",
            "other policy refused",
        ]
    );
}
