//! Players members outside sessions: model creation, outfits, appearance,
//! friends, profile configuration and the ban API.

use crate::tests::*;

#[test]
fn players_model_and_web_members_validate_and_answer_offline() {
    expect(
        r#"
        local Players = game:GetService("Players")
        local desc = Instance.new("HumanoidDescription")
        desc.HeadColor = Color3.new(1, 0, 0)
        desc.HeightScale = 1.1
        local m6 = Players:CreateHumanoidModelFromDescriptionAsync(desc, Enum.HumanoidRigType.R6)
        print("model", m6.ClassName, m6.Parent == nil, m6:FindFirstChildOfClass("Humanoid") ~= nil,
            m6:FindFirstChild("Torso") ~= nil, m6.PrimaryPart and m6.PrimaryPart.Name,
            m6:FindFirstChild("Head").Color == Color3.new(1, 0, 0),
            m6:FindFirstChildOfClass("HumanoidDescription") ~= nil)
        local md = Players:CreateHumanoidModelFromDescription(desc, Enum.HumanoidRigType.R6)
        print("deprecated", md.ClassName, md:FindFirstChildOfClass("Humanoid") ~= nil)
        local m15 = Players:CreateHumanoidModelFromDescriptionAsync(desc, Enum.HumanoidRigType.R15, Enum.AssetTypeVerification.Default)
        print("model15", m15.ClassName, m15:FindFirstChildOfClass("Humanoid") ~= nil)
        print("badDesc", pcall(function() return Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("Part"), Enum.HumanoidRigType.R6) end))
        print("badRig", pcall(function() return Players:CreateHumanoidModelFromDescriptionAsync(desc, 99) end))
        print("badRigMissing", pcall(function() return Players:CreateHumanoidModelFromDescriptionAsync(desc) end))
        print("badAssetVerify", pcall(function() return Players:CreateHumanoidModelFromDescriptionAsync(desc, Enum.HumanoidRigType.R6, 99) end))
        print("missingDesc", pcall(function() return Players:CreateHumanoidModelFromDescriptionAsync(nil, Enum.HumanoidRigType.R6) end))

        local mu = Players:CreateHumanoidModelFromUserIdAsync(1)
        local mu2 = Players:CreateHumanoidModelFromUserId(2)
        print("user", mu.ClassName, mu:FindFirstChildOfClass("Humanoid") ~= nil, mu2.ClassName)
        print("badUser", pcall(function() return Players:CreateHumanoidModelFromUserIdAsync("x") end))
        print("missingUser", pcall(function() return Players:CreateHumanoidModelFromUserIdAsync() end))

        print("outfit", pcall(function() return Players:GetHumanoidDescriptionFromOutfitIdAsync(1) end))
        print("outfitDep", pcall(function() return Players:GetHumanoidDescriptionFromOutfitId(1) end))
        print("badOutfit", pcall(function() return Players:GetHumanoidDescriptionFromOutfitIdAsync("x") end))
        print("missingOutfit", pcall(function() return Players:GetHumanoidDescriptionFromOutfitIdAsync() end))

        local ap = Players:GetCharacterAppearanceAsync(1)
        print("appearance", ap.ClassName, ap.Parent == nil)
        print("badAppearance", pcall(function() return Players:GetCharacterAppearanceAsync() end))
        print("wrongAppearance", pcall(function() return Players:GetCharacterAppearanceAsync({}) end))

        local fp = Players:GetFriendsAsync(1)
        print("friends", fp.ClassName, fp:IsA("Pages"), fp.IsFinished, #fp:GetCurrentPage())
        fp:AdvanceToNextPageAsync()
        print("friends2", #fp:GetCurrentPage(), fp.IsFinished)
        print("badFriends", pcall(function() return Players:GetFriendsAsync({}) end))
        print("missingFriends", pcall(function() return Players:GetFriendsAsync() end))

        local pc = Players:GetProfileConfigurationFromUserIdAsync(1)
        print("profile", type(pc), next(pc) == nil)
        print("badProfile", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync("x") end))
        print("missingProfile", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync() end))

        print("banNil", pcall(function() return Players:BanAsync() end))
        print("banMissing", pcall(function() return Players:BanAsync({}) end))
        print("banIds", pcall(function() return Players:BanAsync({UserIds = {0}, Duration = 5, DisplayReason = "x", PrivateReason = "y"}) end))
        print("banDuration", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 0, DisplayReason = "x", PrivateReason = "y"}) end))
        print("banReason", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = string.rep("x", 401), PrivateReason = "y"}) end))
        print("banPrivate", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = "x", PrivateReason = string.rep("x", 1001)}) end))
        print("banCount", pcall(function() local ids = {} for i = 1, 51 do ids[i] = i end return Players:BanAsync({UserIds = ids, Duration = -1, DisplayReason = "x", PrivateReason = "y"}) end))
        print("banDurationFrac", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5.5, DisplayReason = "x", PrivateReason = "y"}) end))
        print("banBool", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = "x", PrivateReason = "y", ApplyToUniverse = "x"}) end))
        print("banDisabled", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = "x", PrivateReason = "y"}) end))
        print("unbanBad", pcall(function() return Players:UnbanAsync({UserIds = {}}) end))
        print("unbanDisabled", pcall(function() return Players:UnbanAsync({UserIds = {1}, ApplyToUniverse = true}) end))
        print("unbanBool", pcall(function() return Players:UnbanAsync({UserIds = {1}, ApplyToUniverse = "x"}) end))
        print("unbanMissing", pcall(function() return Players:UnbanAsync() end))
        print("historyBad", pcall(function() return Players:GetBanHistoryAsync("x") end))
        print("historyMissing", pcall(function() return Players:GetBanHistoryAsync() end))
        print("historyDisabled", pcall(function() return Players:GetBanHistoryAsync(1) end))
        print("props", pcall(function() return Players.BanningEnabled end), pcall(function() return Players.UseStrafingAnimations end))
        "#,
        0,
        &[
            "model Model true true true HumanoidRootPart true false",
            "deprecated Model true",
            "model15 Model true",
            "badDesc false invalid argument #1 to 'CreateHumanoidModelFromDescriptionAsync' (HumanoidDescription expected, got Instance)",
            "badRig false Unable to cast double to HumanoidRigType",
            "badRigMissing false Argument 2 missing or nil",
            "badAssetVerify false Unable to cast double to AssetTypeVerification",
            "missingDesc false Argument 1 missing or nil",
            "user Model true Model",
            "badUser false invalid argument #1 to 'CreateHumanoidModelFromUserIdAsync' (number expected, got string)",
            "missingUser false Argument 1 missing or nil",
            "outfit false HttpError: ConnectFail",
            "outfitDep false HttpError: ConnectFail",
            "badOutfit false invalid argument #1 to 'GetHumanoidDescriptionFromOutfitIdAsync' (number expected, got string)",
            "missingOutfit false Argument 1 missing or nil",
            "appearance Model true",
            "badAppearance false Argument 1 missing or nil",
            "wrongAppearance false invalid argument #1 to 'GetCharacterAppearanceAsync' (number expected, got table)",
            "friends FriendPages true true 0",
            "friends2 0 true",
            "badFriends false invalid argument #1 to 'GetFriendsAsync' (number expected, got table)",
            "missingFriends false Argument 1 missing or nil",
            "profile table true",
            "badProfile false invalid argument #1 to 'GetProfileConfigurationFromUserIdAsync' (number expected, got string)",
            "missingProfile false Argument 1 missing or nil",
            "banNil false Argument 1 missing or nil",
            "banMissing false UserIds must be an array of 1 to 50 positive user ids",
            "banIds false UserIds must be an array of 1 to 50 positive user ids",
            "banDuration false Duration must be -1 or a positive integer",
            "banReason false DisplayReason must be a string of at most 400 characters",
            "banPrivate false PrivateReason must be a string of at most 1000 characters",
            "banCount false UserIds must be an array of 1 to 50 positive user ids",
            "banDurationFrac false Duration must be -1 or a positive integer",
            "banBool false ApplyToUniverse must be a boolean",
            "banDisabled false HttpError: ConnectFail",
            "unbanBad false UserIds must be an array of 1 to 50 positive user ids",
            "unbanDisabled false HttpError: ConnectFail",
            "unbanBool false ApplyToUniverse must be a boolean",
            "unbanMissing false Argument 1 missing or nil",
            "historyBad false invalid argument #1 to 'GetBanHistoryAsync' (number expected, got string)",
            "historyMissing false Argument 1 missing or nil",
            "historyDisabled false HttpError: ConnectFail",
            "props false false UseStrafingAnimations is not a valid member of Players \"Players\"",
        ],
    );
}

#[test]
fn players_server_only_members_error_on_a_client() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.ClientScript",
        r#"
        local Players = game:GetService("Players")
        print("ban", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = "x", PrivateReason = "y"}) end))
        print("unban", pcall(function() return Players:UnbanAsync({UserIds = {1}}) end))
        print("history", pcall(function() return Players:GetBanHistoryAsync(1) end))
        print("profileMissing", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync() end))
        print("profileNil", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync(nil) end))
        print("profileBad", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync("x") end))
        print("profile", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync(1) end))
        local fp = Players:GetFriendsAsync(1)
        print("friends", fp.ClassName, fp.IsFinished, #fp:GetCurrentPage())
        local m = Players:CreateHumanoidModelFromUserIdAsync(1)
        print("model", m.ClassName)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "ban false Players:BanAsync() can only be called by the backend server",
            "unban false Players:UnbanAsync() can only be called by the backend server",
            "history false Players:GetBanHistoryAsync() can only be called by the backend server",
            "profileMissing false Argument 1 missing or nil",
            "profileNil false Argument 1 missing or nil",
            "profileBad false invalid argument #1 to 'GetProfileConfigurationFromUserIdAsync' (number expected, got string)",
            "profile false Players:GetProfileConfigurationFromUserIdAsync() can only be called by the backend server",
            "friends FriendPages true 0",
            "model Model",
        ]
    );
}

#[test]
fn players_profile_configuration_client_denial_skips_web_requests() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.set_endpoints(std::sync::Arc::new(
        rook_platform::endpoints::Endpoints::new(Some("http://127.0.0.1:9"), []),
    ));
    rt.run_source(
        "Workspace.ClientScript",
        r#"
        local Players = game:GetService("Players")
        print("missing", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync() end))
        print("nilArg", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync(nil) end))
        print("bad", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync("x") end))
        print("valid", pcall(function() return Players:GetProfileConfigurationFromUserIdAsync(1) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "missing false Argument 1 missing or nil",
            "nilArg false Argument 1 missing or nil",
            "bad false invalid argument #1 to 'GetProfileConfigurationFromUserIdAsync' (number expected, got string)",
            "valid false Players:GetProfileConfigurationFromUserIdAsync() can only be called by the backend server",
        ]
    );
    assert!(rt.take_web_requests().is_empty());
}

#[test]
fn players_ban_api_reports_disabled_banning() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let players = rt.world().dom.find_service("Players").unwrap();
    rt.world_mut()
        .dom
        .set_property_by_name(players, "BanningEnabled", rook_types::Value::Bool(false))
        .unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local Players = game:GetService("Players")
        print("ban", pcall(function() return Players:BanAsync({UserIds = {1}, Duration = 5, DisplayReason = "x", PrivateReason = "y"}) end))
        print("unban", pcall(function() return Players:UnbanAsync({UserIds = {1}}) end))
        print("history", pcall(function() return Players:GetBanHistoryAsync(1) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "ban false Banning is not enabled for this experience",
            "unban false Banning is not enabled for this experience",
            "history false Banning is not enabled for this experience",
        ]
    );
}
