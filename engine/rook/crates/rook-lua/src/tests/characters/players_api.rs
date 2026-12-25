//! Players members outside sessions: model creation, outfits, appearance,
//! friends, profile configuration and the ban API.

use crate::tests::*;
use rook_types::Value;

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
        print(pcall(fp.AdvanceToNextPageAsync, fp))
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
            "badDesc false Argument 1 is invalid: expected 'HumanoidDescription' instance type",
            "badRig false Unable to cast double to HumanoidRigType",
            "badRigMissing false Argument 2 missing or nil",
            "badAssetVerify false Unable to cast double to AssetTypeVerification",
            "missingDesc false Argument 1 missing or nil",
            "user Model true Model",
            "badUser false Unable to cast string to User",
            "missingUser false Argument 1 missing or nil",
            "outfit false HttpError: ConnectFail",
            "outfitDep false HttpError: ConnectFail",
            "badOutfit false Unable to cast string to int64",
            "missingOutfit false Argument 1 missing or nil",
            "appearance Model true",
            "badAppearance false Argument 1 missing or nil",
            "wrongAppearance false Unable to cast Array to User",
            "friends FriendPages true true 0",
            "false No pages to advance to",
            "friends2 0 true",
            "badFriends false Unable to cast Array to User",
            "missingFriends false Argument 1 missing or nil",
            "profile table true",
            "badProfile false Unable to cast string to User",
            "missingProfile false Argument 1 missing or nil",
            "banNil false Argument 1 missing or nil",
            "banMissing false Config must contain field UserIds with type array",
            "banIds false UserIds must be an array of 1 to 50 positive user ids",
            "banDuration false Duration must be -1 or a positive integer",
            "banReason false DisplayReason must be a string of at most 400 characters",
            "banPrivate false PrivateReason must be a string of at most 1000 characters",
            "banCount false UserIds must be an array of 1 to 50 positive user ids",
            "banDurationFrac false Duration must be -1 or a positive integer",
            "banBool false ApplyToUniverse must be a boolean",
            "banDisabled false HttpError: ConnectFail",
            "unbanBad false Config must contain field ApplyToUniverse with type boolean",
            "unbanDisabled false HttpError: ConnectFail",
            "unbanBool false Config must contain field ApplyToUniverse with type boolean",
            "unbanMissing false Argument 1 missing or nil",
            "historyBad false Unable to cast string to User",
            "historyMissing false Argument 1 missing or nil",
            "historyDisabled false HttpError: ConnectFail",
            "props false false The current thread cannot read 'UseStrafingAnimations' (lacking capability PluginOrOpenCloud)",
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
        print("unban", pcall(function() return Players:UnbanAsync({UserIds = {1}, ApplyToUniverse = true}) end))
        print("history", pcall(function() return Players:GetBanHistoryAsync(1) end))
        print("historyText", pcall(function() return Players:GetBanHistoryAsync("x") end))
        print("unbanText", pcall(function() return Players:UnbanAsync("x") end))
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
            "historyText false Unable to cast string to User",
            "unbanText false Unable to cast string to Dictionary",
            "profileMissing false Argument 1 missing or nil",
            "profileNil false Argument 1 missing or nil",
            "profileBad false Unable to cast string to User",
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
            "bad false Unable to cast string to User",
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
        print("unban", pcall(function() return Players:UnbanAsync({UserIds = {1}, ApplyToUniverse = true}) end))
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

fn camera_client_runtime(
    authority_server: bool,
    viewport: (f32, f32),
    with_camera: bool,
) -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let dom = &mut w.dom;
        let ws = dom.find_service("Workspace").unwrap();
        dom.set_property_by_name(
            ws,
            "AuthorityMode",
            Value::Enum(if authority_server { 0 } else { 1 }),
        )
        .unwrap();
        if with_camera {
            let camera = dom.create_by_name("Camera").unwrap();
            dom.set_parent(camera, Some(ws)).unwrap();
            dom.set_property_by_name(ws, "CurrentCamera", Value::Ref(Some(camera.to_ref())))
                .unwrap();
            dom.set_property_by_name(
                camera,
                "ViewportSize",
                Value::Vector2(rook_types::Vector2::new(viewport.0, viewport.1)),
            )
            .unwrap();
        } else {
            dom.set_property_by_name(ws, "CurrentCamera", Value::Ref(None))
                .unwrap();
        }
        let players = dom.find_service("Players").unwrap();
        let player = dom.create_by_name("Player").unwrap();
        dom.set_name(player, "Me".into()).unwrap();
        dom.set_parent(player, Some(players)).unwrap();
        let other = dom.create_by_name("Player").unwrap();
        dom.set_name(other, "Other".into()).unwrap();
        dom.set_parent(other, Some(players)).unwrap();
        dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt
}

#[test]
fn player_get_camera_state_returns_local_camera_state_and_denies_other_players() {
    let rt = camera_client_runtime(true, (800.0, 600.0), true);
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local other = Players:FindFirstChild("Other")
        local cam = workspace.CurrentCamera
        cam.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.rad(90), 0)
        cam.FieldOfView = 65
        local state = me:GetCameraState()
        print("state", typeof(state), state.CFrame == cam.CFrame, state.FieldOfView == 65, state.ViewportSize == Vector2.new(800, 600))
        print("keys", state.CFrame ~= nil, state.FieldOfView ~= nil, state.ViewportSize ~= nil)
        state.FieldOfView = 10
        state.CFrame = CFrame.new(9, 9, 9)
        print("copy", me:GetCameraState().FieldOfView == 65, me:GetCameraState().CFrame == cam.CFrame)
        cam.FieldOfView = 80
        cam.CFrame = CFrame.new(4, 5, 6)
        print("changed", me:GetCameraState().FieldOfView == 80, me:GetCameraState().CFrame == cam.CFrame)
        local okOther, errOther = pcall(function() return other:GetCameraState() end)
        print("other", okOther, errOther)
        local okPart, errPart = pcall(function() return workspace:GetCameraState() end)
        print("part", okPart, string.find(tostring(errPart), "GetCameraState", 1, true) ~= nil)
        local okDot, errDot = pcall(function() return me.GetCameraState(workspace) end)
        print("dot", okDot, string.find(tostring(errDot), "Expected ':' not '.' calling member function GetCameraState", 1, true) ~= nil)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "state table true true true",
            "keys true true true",
            "copy true true",
            "changed true true",
            "other false GetCameraState can only be called on the local player from the client",
            "part false true",
            "dot false true",
        ]
    );
}

#[test]
fn player_get_camera_state_requires_server_authority_and_a_server_reads_a_table() {
    let automatic = camera_client_runtime(false, (800.0, 600.0), true);
    automatic
        .run_source(
            "Workspace.LocalScript",
            r#"
            local me = game:GetService("Players").LocalPlayer
            print("automatic", pcall(function() return me:GetCameraState() end))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(
        finish(&automatic, 0),
        ["automatic false GetCameraState requires Server Authority to be enabled"]
    );

    let no_camera = camera_client_runtime(true, (800.0, 600.0), false);
    no_camera
        .run_source(
            "Workspace.LocalScript",
            r#"
            local me = game:GetService("Players").LocalPlayer
            print("noCamera", pcall(function() return me:GetCameraState() end))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(
        finish(&no_camera, 0),
        ["noCamera false Workspace.CurrentCamera is not available"]
    );

    let server = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = server.world_mut();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom
            .set_property_by_name(ws, "AuthorityMode", Value::Enum(0))
            .unwrap();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
    }
    server
        .run_source(
            "Workspace.Script",
            r#"
            local p = game:GetService("Players"):GetPlayers()[1]
            print("server", pcall(function() return typeof(p:GetCameraState()) end))
            "#,
            None,
        )
        .unwrap();
    assert_eq!(finish(&server, 0), ["server true table"]);
}

#[test]
fn player_load_character_with_avatar_rules_validates_tables_instances_and_denies_clients() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    {
        let mut w = rt.world_mut();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        w.dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local Players = game:GetService("Players")
        local me = Players.LocalPlayer
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        probe("missing", function() return me:LoadCharacterWithAvatarRulesAsync() end)
        probe("nil", function() return me:LoadCharacterWithAvatarRulesAsync(nil) end)
        probe("number", function() return me:LoadCharacterWithAvatarRulesAsync(5) end)
        local part = Instance.new("Part")
        probe("part", function() return me:LoadCharacterWithAvatarRulesAsync(part) end)
        part:Destroy()
        probe("rootMissing", function() return me:LoadCharacterWithAvatarRulesAsync({}) end)
        probe("rootWrong", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = 5}) end)
        probe("empty", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {}}) end)
        probe("unknown", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {Bogus = {}}}) end)
        probe("bodyBad", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarBodyRules = {AvatarType = "Bogus"}}}) end)
        probe("bodyProp", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarBodyRules = {BuildMode = Enum.AvatarSettingsBuildMode.CustomBuild}}}) end)
        probe("anim", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarAnimationRules = {}}}) end)
        probe("validTable", function() return me:LoadCharacterWithAvatarRulesAsync({AvatarRules = {AvatarCollisionRules = {CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider}}}) end)
        local emptyTree = Instance.new("AvatarRules")
        probe("emptyInstance", function() return me:LoadCharacterWithAvatarRulesAsync(emptyTree) end)
        emptyTree:Destroy()
        local tree = Instance.new("AvatarRules")
        local category = Instance.new("AvatarCollisionRules", tree)
        category.CollisionMode = Enum.AvatarSettingsCollisionMode.SingleCollider
        probe("validInstance", function() return me:LoadCharacterWithAvatarRulesAsync(tree) end)
        local duplicate = Instance.new("AvatarCollisionRules", tree)
        probe("duplicate", function() return me:LoadCharacterWithAvatarRulesAsync(tree) end)
        duplicate:Destroy()
        local child = Instance.new("Folder", category)
        probe("categoryChild", function() return me:LoadCharacterWithAvatarRulesAsync(tree) end)
        child:Destroy()
        tree:Destroy()
        local bodyTree = Instance.new("AvatarRules")
        local body = Instance.new("AvatarBodyRules", bodyTree)
        body.AvatarType = Enum.GameAvatarType.R6
        probe("bodyInstance", function() return me:LoadCharacterWithAvatarRulesAsync(bodyTree) end)
        body.ScaleMode = Enum.AvatarSettingsScaleMode.CustomScale
        probe("bodyInstanceProp", function() return me:LoadCharacterWithAvatarRulesAsync(bodyTree) end)
        bodyTree:Destroy()
        local folder = Instance.new("Folder")
        probe("folder", function() return me:LoadCharacterWithAvatarRulesAsync(folder) end)
        folder:Destroy()
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "number false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
            "part false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
            "rootMissing false Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table expected a table with an 'AvatarRules' key naming at least one rules category",
            "rootWrong false Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category",
            "empty false Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table 'AvatarRules' must be a table naming at least one rules category",
            "unknown false Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table 'Bogus' is not a rules category; AvatarRules accepts only AvatarAbilityRules, AvatarAccessoryRules, AvatarAnimationRules, AvatarBodyRules, AvatarClothingRules, AvatarCollisionRules",
            "bodyBad false Player::LoadCharacterWithAvatarRulesAsync(): avatarRules table AvatarBodyRules.AvatarType expects an Enum.GameAvatarType value, got the unknown name \"Bogus\"",
            "bodyProp false Invalid or unsupported AvatarBodyRules.BuildMode",
            "anim false Unsupported AvatarRules category AvatarAnimationRules",
            "validTable false LoadCharacter can only be called by the backend server",
            "emptyInstance false Player::LoadCharacterWithAvatarRulesAsync() got invalid avatarRules: AvatarRules carries no sub-rules children, so it would apply nothing",
            "validInstance false LoadCharacter can only be called by the backend server",
            "duplicate false Duplicate AvatarRules category AvatarCollisionRules",
            "categoryChild false AvatarRules category AvatarCollisionRules cannot have children",
            "bodyInstance false LoadCharacter can only be called by the backend server",
            "bodyInstanceProp false Invalid or unsupported AvatarBodyRules.ScaleMode",
            "folder false Argument 1 is invalid: expected an 'AvatarRules' instance or a table describing one",
        ]
    );
}

#[test]
fn player_request_stream_around_validates_arguments_and_disabled_streaming() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom
            .set_property_by_name(ws, "StreamingEnabled", Value::Bool(false))
            .unwrap();
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local p = game:GetService("Players"):GetPlayers()[1]
        local function probe(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, tostring(err))
        end
        probe("missing", function() return p:RequestStreamAroundAsync() end)
        probe("nil", function() return p:RequestStreamAroundAsync(nil, 0.25) end)
        probe("string", function() return p:RequestStreamAroundAsync("x", 0.25) end)
        probe("table", function() return p:RequestStreamAroundAsync({}, 0.25) end)
        probe("bool", function() return p:RequestStreamAroundAsync(true, 0.25) end)
        probe("badTimeout", function() return p:RequestStreamAroundAsync(Vector3.zero, "x") end)
        probe("badTimeoutTable", function() return p:RequestStreamAroundAsync(Vector3.zero, {}) end)
        probe("boolTimeout", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), true) end)
        probe("valid", function() return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), 0.25) end)
        probe("wrongReceiver", function() return workspace:RequestStreamAroundAsync(Vector3.new(1, 2, 3), 0.25) end)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "missing false Argument 1 missing or nil",
            "nil false Argument 1 missing or nil",
            "string false Unable to cast string to Vector3",
            "table false Unable to cast Array to Vector3",
            "bool false Unable to cast bool to Vector3",
            "badTimeout false Unable to cast string to double",
            "badTimeoutTable false Unable to cast Array to double",
            "boolTimeout false Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync",
            "valid false Workspace.StreamingEnabled is false, cannot RequestStreamAroundAsync",
            "wrongReceiver false RequestStreamAroundAsync is not a valid member of Workspace \"Workspace\"",
        ]
    );
}

#[test]
fn player_request_stream_around_yields_until_timeout_and_clears_pending() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let player;
    {
        let mut w = rt.world_mut();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom
            .set_property_by_name(ws, "StreamingEnabled", Value::Bool(true))
            .unwrap();
        let players = w.dom.find_service("Players").unwrap();
        player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local p = game:GetService("Players"):GetPlayers()[1]
        print("before")
        local started = time()
        local ok, value = pcall(function()
            return p:RequestStreamAroundAsync(Vector3.new(1, 2, 3), 0.1)
        end)
        print("after", ok, value == nil, time() - started >= 0.05)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 3), ["before"]);
    assert_eq!(
        rt.world().pending_stream_requests(player),
        [(rook_types::Vector3::new(1.0, 2.0, 3.0), 0.1)]
    );
    assert_eq!(finish(&rt, 4), ["after true true true"]);
    assert!(rt.world().pending_stream_requests(player).is_empty());
}

#[test]
fn is_verified_refuses_a_bad_level_and_any_client_call() {
    for client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let players = rt.world().dom.find_service("Players").unwrap();
        let player = rt.world_mut().dom.create_by_name("Player").unwrap();
        rt.world_mut().dom.set_name(player, "A".into()).unwrap();
        rt.world_mut()
            .dom
            .set_parent(player, Some(players))
            .unwrap();
        rt.world_mut().is_client = client;
        rt.run_source(
            "Workspace.Script",
            r#"
            local a = game:GetService("Players"):FindFirstChild("A")
            for _, level in { Enum.Font.Arial, "Nope", 999, {} } do
                print(select(2, pcall(function() return a:IsVerified(level) end)))
            end
            if game:GetService("RunService"):IsClient() then
                print(select(2, pcall(function() return a:IsVerified() end)))
                print(select(2, pcall(function() return a:IsVerified(Enum.VerifiedLevel.Low) end)))
            else
                print(typeof(a:IsVerified()))
            end
            "#,
            None,
        )
        .unwrap();
        let mut expected = vec![
            "Unable to cast Font to VerifiedLevel",
            "Unable to cast string to VerifiedLevel",
            "Unable to cast double to VerifiedLevel",
            "Unable to cast Array to VerifiedLevel",
        ];
        if client {
            expected.extend(["isVerified() can only be called by the backend server"; 2]);
        } else {
            expected.push("boolean");
        }
        let out = finish(&rt, 0);
        let out: Vec<&str> = out
            .iter()
            .map(|line| line.rsplit(": ").next().unwrap())
            .collect();
        assert_eq!(out, expected);
    }
}

#[test]
fn a_loaded_character_has_an_animator() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let players = rt.world().dom.find_service("Players").unwrap();
    let player = rt.world_mut().dom.create_by_name("Player").unwrap();
    rt.world_mut().dom.set_name(player, "A".into()).unwrap();
    rt.world_mut()
        .dom
        .set_parent(player, Some(players))
        .unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local a = game:GetService("Players"):FindFirstChild("A")
        a:LoadCharacter()
        local humanoid = a.Character:FindFirstChildOfClass("Humanoid")
        print(humanoid:FindFirstChildOfClass("Animator") ~= nil)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 1), ["true"]);
}

#[test]
fn body_colors_paint_when_parented_into_a_rig_and_when_written() {
    expect(
        r#"
        local model = Instance.new("Model")
        local torso = Instance.new("Part")
        torso.Name = "Torso"
        torso.Color = Color3.new(1, 0, 0)
        torso.Parent = model
        Instance.new("Humanoid").Parent = model
        local colors = Instance.new("BodyColors")
        local function show()
            local c = torso.Color
            print(string.format("%.6f %.6f %.6f", c.R, c.G, c.B))
        end
        colors.Parent = model
        show()
        model.Parent = workspace
        show()
        torso.Color = Color3.new(1, 0, 0)
        show()
        colors.TorsoColor3 = Color3.new(0, 0, 1)
        show()
        torso.Color = Color3.new(1, 0, 0)
        model.Parent = game:GetService("ReplicatedStorage")
        model.Parent = workspace
        show()
        "#,
        0,
        &[
            "0.156863 0.498039 0.278431",
            "0.156863 0.498039 0.278431",
            "1.000000 0.000000 0.000000",
            "0.000000 0.000000 1.000000",
            "1.000000 0.000000 0.000000",
        ],
    );
}

#[test]
fn members_rook_lacks_check_their_arguments_before_they_refuse() {
    expect_with_player(
        r#"
        local Players = game:GetService("Players")
        local player = game:GetService("Players"):GetPlayers()[1]
        local Editor = game:GetService("AvatarEditorService")
        local part = Instance.new("Part")
        for _, call in {
            {player.IsInGroupAsync, player},
            {player.IsInGroupAsync, player, "x"},
            {player.IsFriendsWithAsync, player, {}},
            {player.GetFriendsOnlineAsync, player, "x"},
            {player.LoadCharacterAppearance, player, "x"},
            {Editor.GetItemDetails, Editor, true},
            {Editor.GetOutfits, Editor, true},
            {Editor.GetOutfits, Editor},
            {Editor.ConformToAvatarRules, Editor, true},
            {Players.UnbanAsync, Players, {UserIds = 1}},
            {Players.CreateHumanoidModelFromDescription, Players, part, Enum.HumanoidRigType.R6},
        } do
            print(select(2, pcall(table.unpack(call))))
        end
        "#,
        0,
        &[
            "Argument 1 missing or nil",
            "Unable to cast string to int64",
            "Unable to cast Array to User",
            "Unable to cast string to int",
            "Unable to cast value to Object",
            "Argument 2 missing or nil",
            "Unable to cast bool to OutfitSource",
            "This method can only be called on the client",
            "Unable to cast value to Object",
            "Config must contain field UserIds with type array",
            "Argument 1 is invalid: expected 'HumanoidDescription' instance type",
        ],
    );
}

#[test]
fn num_players_counts_the_players() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let players = w.dom.find_service("Players").unwrap();
        for _ in 0..2 {
            let player = w.dom.create_by_name("Player").unwrap();
            w.dom.set_parent(player, Some(players)).unwrap();
        }
        let other = w.dom.create_by_name("Folder").unwrap();
        w.dom.set_parent(other, Some(players)).unwrap();
    }
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local players = game:GetService("Players")
        print(players.NumPlayers, players.numPlayers)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["2 2"]);
}
