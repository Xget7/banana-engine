use crate::tests::*;

#[test]
fn friend_and_age_calls_check_arguments_and_refuse_offline() {
    expect_with_player(
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        for _, case in {
            { "GetFriendsInServerAsync" },
            { "GetFriendsInUniverseAsync" },
            { "GetFriendsOnline" },
            { "GetFriendsOnlineAsync", 10 },
            { "GetFriendsWhoPlayedAsync" },
            { "IsBestFriendsWith", 1 },
            { "PromptAgeCheck" },
            { "GetFriendsOnline", "text" },
            { "IsBestFriendsWith" },
            { "IsBestFriendsWith", "text" },
        } do
            local _, message = pcall(player[case[1]], player, case[2])
            print((string.gsub(tostring(message), "^[^%s]+:%d+: ", "")))
        end
        "#,
        0,
        &[
            "Player:GetFriendsInServerAsync requires Roblox web services and is not available offline",
            "Player:GetFriendsInUniverseAsync requires Roblox web services and is not available offline",
            "Player:GetFriendsOnline requires Roblox web services and is not available offline",
            "Player:GetFriendsOnlineAsync requires Roblox web services and is not available offline",
            "Player:GetFriendsWhoPlayedAsync requires Roblox web services and is not available offline",
            "Player:IsBestFriendsWith requires Roblox web services and is not available offline",
            "Player:PromptAgeCheck requires Roblox web services and is not available offline",
            "Unable to cast string to int",
            "Argument 1 missing or nil",
            "Unable to cast string to User",
        ],
    );
}
