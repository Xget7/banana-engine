use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_types::Value;

const OFFLINE: &str = "requires Roblox web services and is not available offline";

pub(super) fn run_as(client: bool, source: &str) -> Vec<String> {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let mut ids = Vec::new();
    for (name, user_id) in [("Alice", 1), ("Bob", 2)] {
        let id = dom.create_by_name("Player").unwrap();
        dom.set_name(id, name.to_owned()).unwrap();
        dom.set_property_by_name(id, "UserId", Value::Int64(user_id))
            .unwrap();
        dom.set_parent(id, Some(players)).unwrap();
        ids.push(id);
    }
    if client {
        dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(ids[0].to_ref())))
            .unwrap();
    }
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = client;
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, 0)
}

const AVATARS: &str = r#"
    local service = game:GetService("AvatarCreationService")
    local player = game:GetService("Players").Alice
    local model, description = Instance.new("Model"), Instance.new("HumanoidDescription")
    Instance.new("Humanoid", model)
    local root = Instance.new("Part", model)
    root.Name = "HumanoidRootPart"
    local function show(name, ...)
        local ok, message = pcall(service[name], service, ...)
        print(ok, (string.gsub(tostring(message), "^AvatarCreationService:", "")))
    end
    show("AutoSetupAvatarAsync", player, { Body = model, Accessories = {} })
    show("GenerateAvatar2DPreviewAsync", { SessionId = "a", FileId = "b" })
    show("GenerateAvatarAsync", { SessionId = "a", PreviewId = "b" })
    show("GetBatchTokenDetailsAsync", { "a" })
    show("GetValidationRules")
    show("LoadAvatar2DPreviewAsync", "a")
    show("LoadGeneratedAvatarAsync", "a")
    show("PrepareAvatarForPreviewAsync", model)
    show("PromptCreateAvatarAssetAsync", "a", player, model, Enum.AvatarAssetType.HairAccessory)
    show("PromptCreateAvatarAsync", "a", player, description)
    show("PromptCreateMakeupAsync", player, { {}, {} })
    show("PromptSelectAvatarGenerationImageAsync", player)
    show("RequestAvatarGenerationSessionAsync", player, function() print("called") end)
    show("ValidateUGCAccessoryAsync", player, model, Enum.AccessoryType.Hat)
    show("ValidateUGCBodyPartAsync", player, model, Enum.BodyPart.Head)
    show("ValidateUGCFullBodyAsync", player, description)
"#;

#[test]
fn avatar_creation_fails_instead_of_inventing_an_avatar() {
    let offline = |name: &str| format!("false {name} {OFFLINE}");
    let server = |name: &str| format!("false {name} can only be called on the server");
    let rows = |client: bool| -> Vec<String> {
        [
            ("AutoSetupAvatarAsync", ""),
            ("GenerateAvatar2DPreviewAsync", "server"),
            ("GenerateAvatarAsync", "server"),
            ("GetBatchTokenDetailsAsync", ""),
            ("GetValidationRules", ""),
            ("LoadAvatar2DPreviewAsync", "client"),
            ("LoadGeneratedAvatarAsync", ""),
            ("PrepareAvatarForPreviewAsync", "prepared"),
            ("PromptCreateAvatarAssetAsync", ""),
            ("PromptCreateAvatarAsync", ""),
            ("PromptCreateMakeupAsync", "server"),
            ("PromptSelectAvatarGenerationImageAsync", "server"),
            ("RequestAvatarGenerationSessionAsync", "server"),
            ("ValidateUGCAccessoryAsync", ""),
            ("ValidateUGCBodyPartAsync", ""),
            ("ValidateUGCFullBodyAsync", ""),
        ]
        .into_iter()
        .map(|(name, side)| match side {
            "server" if client => server(name),
            "client" if !client => {
                "false LoadAvatarPreviewImageAsync should only be called on the client.".to_owned()
            }
            "prepared" => "true nil".to_owned(),
            _ if client && name.starts_with("Load") => "false Unexpected Error.".to_owned(),
            _ if name == "LoadGeneratedAvatarAsync" => "false Unable to find id.".to_owned(),
            _ => offline(name),
        })
        .collect()
    };
    assert_eq!(run_as(false, AVATARS), rows(false));
    assert_eq!(run_as(true, AVATARS), rows(true));
}

#[test]
fn avatar_creation_checks_its_arguments_first() {
    let out = run_as(
        false,
        r#"
        local service = game:GetService("AvatarCreationService")
        local player = game:GetService("Players").Alice
        print(pcall(function() service:AutoSetupAvatarAsync() end))
        print(pcall(function() service:AutoSetupAvatarAsync(player) end))
        print(pcall(function() service:GenerateAvatarAsync("x") end))
        print(pcall(function() service:LoadGeneratedAvatarAsync() end))
        print(pcall(function() service:RequestAvatarGenerationSessionAsync(player) end))
        print(pcall(function() service:ValidateUGCBodyPartAsync() end))
        print(pcall(function() service:ValidateUGCBodyPartAsync(true) end))
        "#,
    );
    assert_eq!(
        out,
        [
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Unable to cast string to Dictionary",
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Argument 2 missing or nil",
            "false Unable to cast value to Object",
        ]
    );
}

#[test]
fn a_text_generator_keeps_its_ranges_and_generates_nothing() {
    expect(
        r#"
        local g = Instance.new("TextGenerator")
        print(g.Seed, g.SystemPrompt == "", math.round(g.Temperature * 10), math.round(g.TopP * 10))
        for _, value in { 0, 5, 0.5 } do
            g.Temperature, g.TopP = value, value
            print(math.round(g.Temperature * 100), math.round(g.TopP * 100))
        end
        g.Seed, g.SystemPrompt = 7, "You are a beaver."
        print(g.Seed, g.SystemPrompt)
        print(pcall(function() return g:GenerateTextAsync({ UserPrompt = "Hello" }) end))
        print(pcall(function() return g:GenerateTextAsync() end))
        print(pcall(function() return g:GenerateTextAsync("Hello") end))
        "#,
        0,
        &[
            "0 true 7 9",
            "40 50",
            "100 100",
            "50 50",
            "7 You are a beaver.",
            "false TextGenerator:GenerateTextAsync requires Roblox web services and is not available offline",
            "false Argument 1 missing or nil",
            "false Unable to cast string to Dictionary",
        ],
    );
}

const VOICE: &str = r#"
    local service = game:GetService("VoiceChatService")
    local players = game:GetService("Players")
    local function show(f) print(select(2, pcall(f))) end
    show(function() return service:GetChatGroupsAsync({ players.Alice }) end)
    show(function() return service:GetChatGroupsAsync("x") end)
    show(function() return service:IsVoiceEnabledForUserIdAsync(1) end)
    show(function() return service:IsVoiceEnabledForUserIdAsync(2) end)
    show(function() return service:IsVoiceEnabledForUserIdAsync(99) end)
    show(function() return service:IsVoiceEnabledForUserIdAsync() end)
"#;

#[test]
fn voice_chat_answers_nothing_it_cannot_know() {
    let disabled = "VoiceChatService:GetChatGroupsAsync is disabled.".to_owned();
    let groups = "Unable to cast value to Objects".to_owned();
    let enabled = format!("VoiceChatService:IsVoiceEnabledForUserIdAsync {OFFLINE}");
    let missing = "Argument 1 missing or nil".to_owned();
    assert_eq!(
        run_as(false, VOICE),
        [
            disabled.clone(),
            groups.clone(),
            enabled.clone(),
            enabled.clone(),
            "VoiceChatService:IsVoiceEnabledForUserIdAsync() the player must be connected to the current server".into(),
            missing.clone(),
        ]
    );
    let other = "VoiceChatService:IsVoiceEnabledForUserIdAsync() cannot access eligibility info for other users".to_owned();
    assert_eq!(
        run_as(true, VOICE),
        [disabled, groups, enabled, other.clone(), other, missing,]
    );
}

#[test]
fn a_video_sampler_is_never_made_without_a_video() {
    expect(
        r#"
        local service = game:GetService("VideoService")
        local content = Content.fromUri("rbxassetid://1")
        local function show(...) print(select(2, pcall(service.CreateVideoSamplerAsync, service, ...))) end
        show(content)
        show(content, { Size = Enum.VideoSampleSize.Large })
        show(content, { Size = "Huge" })
        show("video")
        show()
        show(5)
        show(content, 5)
        print(pcall(function() Instance.new("VideoSampler") end))
        "#,
        0,
        &[
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "Argument 1 missing or nil",
            "Unable to cast double to Content",
            "Unable to cast double to Dictionary",
            "false Unable to create an Instance of type \"VideoSampler\"",
        ],
    );
}

#[test]
fn a_video_sampler_with_no_video_has_no_samples() {
    let mut dom = Dom::new();
    let sampler = dom.create_by_name("VideoSampler").unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let handle = crate::api::instance::push_instance(rt.lua(), sampler).unwrap();
    rt.lua().globals().set("sampler", handle).unwrap();
    rt.lua()
        .load(
            r#"
            local samples = sampler:GetSamplesAtTimesAsync({ 0, 0.5, 100 })
            assert(sampler.TimeLength == 0)
            assert(type(samples) == "table" and next(samples) == nil)
            local ok, message = pcall(function() sampler:GetSamplesAtTimesAsync() end)
            assert(not ok and message == "Argument 1 missing or nil", message)
            ok, message = pcall(function() sampler:GetSamplesAtTimesAsync({ "soon" }) end)
            assert(not ok and message == "Unable to cast string to double", message)
            "#,
        )
        .exec()
        .unwrap();
}

#[test]
fn voice_switches_name_the_open_cloud_capability() {
    expect(
        r#"
        local voice = game:GetService("VoiceChatService")
        for _, name in { "EnableDefaultVoice", "UseAudioApi" } do
            print(select(2, pcall(function() return voice[name] end)))
            print(select(2, pcall(function() voice[name] = {} end)))
        end
        "#,
        0,
        &[
            "The current thread cannot read 'EnableDefaultVoice' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'EnableDefaultVoice' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot read 'UseAudioApi' (lacking capability PluginOrOpenCloud)",
            "The current thread cannot write 'UseAudioApi' (lacking capability PluginOrOpenCloud)",
        ],
    );
}

#[test]
fn a_server_binds_no_actions_and_every_side_wants_a_name() {
    expect(
        r#"
        local service = game:GetService("ContextActionService")
        local function show(name, ...) print(select(2, pcall(service[name], service, ...))) end
        local function handler() end
        show("BindAction")
        show("BindAction", "a", handler, false, Enum.KeyCode.T)
        show("BindActionAtPriority", "a", handler, false, 2000, Enum.KeyCode.T)
        show("BindActionToInputTypes", "a", handler, false, Enum.KeyCode.T)
        show("BindActivate", Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonR2)
        show("UnbindActivate", Enum.UserInputType.Gamepad1)
        print(next(service:GetAllBoundActionInfo()))
        "#,
        0,
        &[
            "Argument 1 missing or nil",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindActivate can only be called from a local script",
            "ContextActionService:UnbindActivate can only be called from a local script",
            "nil",
        ],
    );
}
