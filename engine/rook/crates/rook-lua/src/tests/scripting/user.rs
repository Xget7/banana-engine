use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;
use rook_types::Value;

const UNIVERSE: i64 = 7_001;

fn runtime(is_client: bool, universe: i64) -> Runtime {
    let mut dom = Dom::new();
    let root = dom.root();
    dom.set_property_by_name(root, "GameId", Value::Int64(universe))
        .unwrap();
    let players = dom.get_service("Players").unwrap();
    for (name, id) in [("Local", 42), ("Other", 43)] {
        let player = dom.create_by_name("Player").unwrap();
        dom.set_name(player, name.to_owned()).unwrap();
        dom.set_property_by_name(player, "UserId", Value::Int64(id))
            .unwrap();
        dom.set_parent(player, Some(players)).unwrap();
        if is_client && name == "Local" {
            dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
                .unwrap();
        }
    }
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = is_client;
    rt
}

fn check(is_client: bool, universe: i64, source: &str, lines: &[&str]) {
    let rt = runtime(is_client, universe);
    rt.run_source("Script", source, None).unwrap();
    assert_eq!(finish(&rt, 1), lines, "client {is_client}");
}

#[test]
fn player_user_matches_the_player_on_both_sides() {
    for is_client in [false, true] {
        check(
            is_client,
            UNIVERSE,
            r#"
            for _, player in game.Players:GetPlayers() do
                local user = player.User
                print(typeof(user), user.Id == player.UserId, user.Id, user.DomainId, user.DomainType.Value)
                print(user == User.fromId(player.UserId), user == player.User, player.user == user)
            end
            print(game.Players.Local.User == game.Players.Other.User, typeof(User))
            "#,
            &[
                "User true 42 7001 1",
                "true true true",
                "User true 43 7001 1",
                "true true true",
                "false table",
            ],
        );
    }
}

#[test]
fn from_id_builds_offline_users_in_the_current_experience() {
    for (universe, domain) in [(UNIVERSE, "7001"), (0, "0")] {
        check(
            false,
            universe,
            r#"
            for _, id in {0, 42, 123, -1, 1.5, "42", 9007199254740991} do
                local user = User.fromId(id)
                print(string.format("%.0f", user.Id), user.DomainId, user.DomainType.EnumType == Enum.DomainType)
            end
            "#,
            &["0", "42", "123", "-1", "1", "42", "9007199254740991"]
                .map(|id| format!("{id} {domain} true"))
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn from_id_rejects_what_is_not_an_id() {
    check(
        false,
        UNIVERSE,
        r#"
        local function failure(label, ...)
            local ok, message = pcall(User.fromId, ...)
            print(label, ok, message)
        end
        failure("missing")
        failure("nil", nil)
        failure("text", "x")
        failure("boolean", true)
        failure("table", {})
        failure("player", game.Players.Local)
        failure("user", game.Players.Local.User)
        failure("nan", 0 / 0)
        failure("infinite", math.huge)
        failure("negative infinite", -math.huge)
        failure("wide", 2 ^ 63)
        "#,
        &[
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "text false invalid argument #1 to 'fromId' (number expected, got string)",
            "boolean false invalid argument #1 to 'fromId' (number expected, got boolean)",
            "table false invalid argument #1 to 'fromId' (number expected, got table)",
            "player false invalid argument #1 to 'fromId' (number expected, got Instance)",
            "user false invalid argument #1 to 'fromId' (number expected, got User)",
            "nan false User.fromId expects a finite int64 user ID",
            "infinite false User.fromId expects a finite int64 user ID",
            "negative infinite false User.fromId expects a finite int64 user ID",
            "wide false User.fromId expects a finite int64 user ID",
        ],
    );
}

#[test]
fn player_user_is_read_only_and_only_on_players() {
    for is_client in [false, true] {
        check(
            is_client,
            UNIVERSE,
            r#"
            local player = game.Players.Local
            local child = Instance.new("Folder")
            child.Name = "User"
            child.Parent = player
            print("child", typeof(player.User), player:FindFirstChild("User") == child)
            print("write", pcall(function() player.User = User.fromId(1) end))
            print("clear", pcall(function() player.User = nil end))
            local user = player.User
            print("field", (pcall(function() user.Id = 1 end)), user.Id, player.UserId)
            print("folder", pcall(function() return Instance.new("Folder").User end))
            print("players", pcall(function() return game.Players.User end))
            print("attribute", pcall(function() player:SetAttribute("Identity", user) end))
            "#,
            &[
                "child User true",
                "write false The current thread cannot write 'User' (lacking capability RobloxEngine)",
                "clear false The current thread cannot write 'User' (lacking capability RobloxEngine)",
                "field false 42 42",
                "folder false User is not a valid member of Folder \"Folder\"",
                "players false User is not a valid member of Players \"Players\"",
                "attribute false User is not a supported attribute type",
            ],
        );
    }
}

#[test]
fn users_encode_the_domain_and_report_missing_members() {
    check(
        false,
        UNIVERSE,
        r#"
        local user = game.Players.Local.User
        print("text", user, tostring(user))
        print("key", pcall(function() return user.Name end))
        print("global", pcall(function() return user.GlobalUserId end))
        print("serialize", pcall(function() return user:ToString() end))
        print("deserialize", pcall(function() return User.fromString("42") end))
        print("compare", user == 42, user == game.Players.Local)
        "#,
        &[
            "text U1.AQAAAAAAABtZAAAAAAAAACo U1.AQAAAAAAABtZAAAAAAAAACo",
            "key false Name is not a valid member of User",
            "global false GlobalUserId is not a valid member of User",
            "serialize true U1.AQAAAAAAABtZAAAAAAAAACo",
            "deserialize false User string is missing required prefix",
            "compare false false",
        ],
    );
}

#[test]
fn user_strings_round_trip_across_domains() {
    check(
        false,
        0,
        r#"
        local u = User.fromString("U1.AQAAAAAAABtZAAAAAAAAACo")
        print(u.DomainId, u.Id, u == User.fromId(42), u.DomainType == Enum.DomainType.Experience)
        print(User.fromString("U1.AQAAAAAAAAAAAAAAAAAAACo=") == User.fromId(42))
        print(User.fromString("U1.AwAAAAAAAAAAAAAAAAAAACo").DomainType.Name)
        print(User.fromString(tostring(User.fromId(-1))).Id)
        for _,s in {"U1.x","U1.AgAAAAAAAAAAAAAAAAAAACo","U1.BAAAAAAAAAAAAAAAAAAAACo"} do
            print((pcall(User.fromString,s)))
        end
    "#,
        &[
            "7001 42 false true",
            "true",
            "OAuth",
            "-1",
            "false",
            "false",
            "false",
        ],
    );
}
