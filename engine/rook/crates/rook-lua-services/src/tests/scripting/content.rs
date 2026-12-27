use crate::SERVICES;
use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn fetch_status_and_signal_follow_preload_delivery() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "StarterPlayerScripts.Test",
        r#"
        local cp = game:GetService("ContentProvider")
        local id = "rbxasset://textures/face.png"
        local sig = cp:GetAssetFetchStatusChangedSignal(id)
        print("same", sig == cp:GetAssetFetchStatusChangedSignal(id))
        print("other", sig == cp:GetAssetFetchStatusChangedSignal("rbxasset://other.png"))
        print("signal", tostring(sig))
        sig:Connect(function(status) print("change", status.Name) end)
        print("before", cp:GetAssetFetchStatus(id).Name)
        print("unknown", cp:GetAssetFetchStatus("never requested").Name)
        task.spawn(function()
            cp:PreloadAsync({ id })
            print("after", cp:GetAssetFetchStatus(id).Name)
        end)
        print("queued", cp.RequestQueueSize)
        "#,
        None,
    )
    .unwrap();
    let requests = rt.take_content_requests();
    assert_eq!(requests.len(), 1);
    rt.deliver_content(&[(requests[0].0, true)]);
    assert_eq!(
        finish(&rt, 1),
        [
            "same true",
            "other false",
            "signal Signal AssetFetchStatusChanged",
            "before None",
            "unknown None",
            "change Loading",
            "queued 1",
            "change Success",
            "after Success",
        ]
    );
}

#[test]
fn encryption_keys_are_accepted_and_never_listed() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local cp = game:GetService("ContentProvider")
        print("empty", #cp:ListEncryptedAssets())
        cp:RegisterEncryptedAsset("rbxassetid://100", "k1")
        cp:RegisterEncryptedAsset("http://www.roblox.com/asset/?id=50", "k2")
        cp:RegisterEncryptedAsset("rbxassetid://100", "k3")
        print("list", #cp:ListEncryptedAssets())
        cp:UnregisterEncryptedAsset("rbxassetid://100")
        cp:UnregisterEncryptedAsset("rbxassetid://999")
        cp:RegisterDefaultEncryptionKey("default")
        print("local path", pcall(cp.RegisterEncryptedAsset, cp, "rbxasset://textures/face.png", "k"))
        print("number key", pcall(cp.RegisterEncryptedAsset, cp, "rbxassetid://1", 5))
        print("bad type", pcall(cp.RegisterEncryptedAsset, cp, 5, "k"))
        print("missing key", pcall(cp.RegisterEncryptedAsset, cp, "rbxassetid://1"))
        print("bad unregister", pcall(cp.UnregisterEncryptedAsset, cp, {}))
        print("bad status", pcall(cp.GetAssetFetchStatus, cp, {}))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "empty 0",
            "list 0",
            "local path true",
            "number key true",
            "bad type false Unable to cast double to ContentId",
            "missing key false Argument 2 missing or nil",
            "bad unregister false Unable to cast Array to ContentId",
            "bad status false Unable to cast Array to ContentId",
        ]
    );
    {
        let w = rt.world();
        let keys = &w.area[SERVICES].content.encrypted;
        assert_eq!(
            keys.get("http://www.roblox.com/asset/?id=50")
                .map(String::as_str),
            Some("k2")
        );
        assert!(!keys.contains_key("rbxassetid://100"));
    }
    assert_eq!(
        rt.world().area[SERVICES].content.default_key.as_deref(),
        Some("default")
    );
    rt.run_source(
        "ServerScriptService.Test",
        "game:GetService(\"ContentProvider\"):UnregisterDefaultEncryptionKey() print(\"cleared\")",
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["cleared"]);
    assert_eq!(rt.world().area[SERVICES].content.default_key, None);
}

#[test]
fn undecryptable_session_keys_are_dropped_silently() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let key = crate::new_session_key(7);
    rt.world_mut().session_key = Some(key);
    let asset_key = crate::encrypt_session_string(&key, 1, "asset-key");
    let fallback = crate::encrypt_session_string(&key, 2, "fallback");
    let other = crate::encrypt_session_string(&crate::new_session_key(8), 3, "wrong");
    rt.run_source(
        "StarterPlayerScripts.Test",
        &format!(
            r#"
            local cp = game:GetService("ContentProvider")
            cp:RegisterEncryptedAsset("rbxassetid://7", "plain")
            cp:RegisterSessionEncryptedAsset("rbxassetid://8", "{asset_key}")
            cp:RegisterDefaultSessionKey("{fallback}")
            print("list", #cp:ListEncryptedAssets())
            print("wrong key", pcall(cp.RegisterDefaultSessionKey, cp, "{other}"))
            print("bad session", pcall(cp.RegisterDefaultSessionKey, cp, "not base64!"))
            print("bad type", pcall(cp.RegisterDefaultSessionKey, cp, {{}}))
            print("asset", pcall(cp.RegisterSessionEncryptedAsset, cp, "rbxassetid://9", 5))
            "#,
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "list 0",
            "wrong key true",
            "bad session true",
            "bad type true",
            "asset true",
        ]
    );
    assert!(
        !rt.world().area[SERVICES]
            .content
            .encrypted
            .contains_key("rbxassetid://9")
    );
    assert_eq!(
        rt.world().area[SERVICES]
            .content
            .encrypted
            .get("rbxassetid://8")
            .map(String::as_str),
        Some("asset-key")
    );
    assert_eq!(
        rt.world().area[SERVICES].content.default_key.as_deref(),
        Some("fallback")
    );

    let server = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    server
        .run_source(
            "ServerScriptService.Test",
            r#"print("no session", pcall(game:GetService("ContentProvider").RegisterDefaultSessionKey, game:GetService("ContentProvider"), "key"))"#,
            None,
        )
        .unwrap();
    assert_eq!(finish(&server, 0), ["no session true"]);
}

#[test]
fn the_fetch_status_of_an_empty_string_is_failure() {
    for is_client in [false, true] {
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source(
            "Workspace.Test",
            r#"print(game:GetService("ContentProvider"):GetAssetFetchStatus("").Name)"#,
            None,
        )
        .unwrap();
        assert_eq!(finish(&rt, 0), ["Failure"]);
    }
}

#[test]
fn a_server_preload_loads_its_sounds_and_leaves_the_rest_pending() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "ServerScriptService.Test",
        r#"
        local cp = game:GetService("ContentProvider")
        local FACE, HIT = "rbxasset://textures/face.png", "rbxasset://sounds/hit.wav"
        local folder = Instance.new("Folder")
        Instance.new("Decal", folder).Texture = FACE
        local sound = Instance.new("Sound", folder)
        sound.SoundId = HIT
        local function preload(label, list)
            task.spawn(function()
                cp:PreloadAsync(list, function(id, status)
                    print(label, id, status.Name, cp:GetAssetFetchStatus(FACE).Name, cp:GetAssetFetchStatus(HIT).Name)
                end)
                print(label, "returned")
            end)
        end
        preload("mixed", { folder })
        preload("sound", { sound })
        preload("string", { HIT })
        "#,
        None,
    )
    .unwrap();
    let requests = rt.take_content_requests();
    assert_eq!(requests.len(), 3);
    let results: Vec<_> = requests.iter().map(|r| (r.0, true)).collect();
    rt.deliver_content(&results);
    assert_eq!(
        finish(&rt, 1),
        [
            "mixed rbxasset://sounds/hit.wav Success None Loading",
            "sound rbxasset://sounds/hit.wav Success None Success",
            "sound returned",
        ]
    );
}

fn answer(rt: &Runtime, loads: impl Fn(&str, rook_content::Want) -> bool) {
    let results: Vec<_> = rt
        .take_content_requests()
        .into_iter()
        .map(|(id, content, want)| (id, loads(&content.to_string(), want)))
        .collect();
    rt.deliver_content(&results);
}

const PRELOAD_KINDS: &str = r#"
    local cp = game:GetService("ContentProvider")
    local FACE = "rbxasset://textures/face.png"
    local SOUND = "rbxasset://sounds/impact_explosion_03.mp3"
    local LOST = "rbxasset://sounds/relay-probe-missing.mp3"
    local MESH = "rbxasset://fonts/head.mesh"
    local function make(class, property, content)
        local object = Instance.new(class)
        object[property] = content
        return object
    end
    local function preload(label, list, content)
        local calls, finished = {}, false
        task.spawn(function()
            cp:PreloadAsync(list, function(id, fetched)
                table.insert(calls, id:match("[^/]+$") .. " " .. fetched.Name)
            end)
            finished = true
        end)
        for _ = 1, 3 do task.wait() end
        table.sort(calls)
        print(label, if finished then "returned" else "pending", table.concat(calls, " | "), cp:GetAssetFetchStatus(content).Name)
    end
    preload("sound", { make("Sound", "SoundId", SOUND) }, SOUND)
    preload("sound as a string", { SOUND }, SOUND)
    preload("missing sound", { make("Sound", "SoundId", LOST) }, LOST)
    preload("sound holding an image", { make("Sound", "SoundId", FACE) }, FACE)
    preload("audio player", { make("AudioPlayer", "Asset", SOUND) }, SOUND)
    preload("mesh", { make("SpecialMesh", "MeshId", MESH) }, MESH)
    preload("image and sound", { make("Decal", "Texture", FACE), make("Sound", "SoundId", SOUND) }, FACE)
"#;

fn preload_kinds(is_client: bool) -> Vec<String> {
    use rook_content::Want;
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = is_client;
    rt.run_source("Workspace.Test", PRELOAD_KINDS, None)
        .unwrap();
    for _ in 0..60 {
        answer(&rt, |content, want| match want {
            Want::Audio => content.ends_with("impact_explosion_03.mp3"),
            Want::Mesh => content.ends_with(".mesh"),
            _ => content.ends_with(".png"),
        });
        step(&rt);
    }
    finish(&rt, 0)
}

#[test]
fn each_kind_of_content_preloads_on_a_client_as_in_studio() {
    assert_eq!(
        preload_kinds(true),
        [
            "sound returned impact_explosion_03.mp3 Success Success",
            "sound as a string returned impact_explosion_03.mp3 Failure Failure",
            "missing sound returned relay-probe-missing.mp3 Success Success",
            "sound holding an image returned face.png Success Success",
            "audio player returned  Failure",
            "mesh returned head.mesh Success Success",
            "image and sound returned face.png Success | impact_explosion_03.mp3 Failure Success",
        ]
    );
}

#[test]
fn each_kind_of_content_preloads_on_a_server_as_in_studio() {
    assert_eq!(
        preload_kinds(false),
        [
            "sound returned impact_explosion_03.mp3 Success Success",
            "sound as a string pending  Success",
            "missing sound returned relay-probe-missing.mp3 Success Success",
            "sound holding an image returned face.png Success Success",
            "audio player returned  Success",
            "mesh returned head.mesh Success Success",
            "image and sound pending impact_explosion_03.mp3 Failure Success",
        ]
    );
}

#[test]
fn a_sound_holding_content_that_no_sound_loaded_before_succeeds() {
    use rook_content::Want;
    for is_client in [false, true] {
        let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source(
            "Workspace.Test",
            r#"
            local cp = game:GetService("ContentProvider")
            local function make(class, property, content)
                local object = Instance.new(class)
                object[property] = content
                return object
            end
            local function preload(label, list, content)
                task.spawn(function()
                    cp:PreloadAsync(list, function(_, fetched)
                        print(label, fetched.Name, cp:GetAssetFetchStatus(content).Name)
                    end)
                end)
                for _ = 1, 3 do task.wait() end
            end
            local SWIM, LAND = "rbxasset://sounds/action_swim.mp3", "rbxasset://sounds/action_jump_land.mp3"
            preload("string", { SWIM }, SWIM)
            preload("sound after its string", { make("Sound", "SoundId", SWIM) }, SWIM)
            preload("again", { make("Sound", "SoundId", SWIM) }, SWIM)
            preload("decal", { make("Decal", "Texture", LAND) }, LAND)
            preload("sound after its decal", { make("Sound", "SoundId", LAND) }, LAND)
            preload("bad id", { make("Sound", "SoundId", "rbxassetid://1") }, "rbxassetid://1")
            "#,
            None,
        )
        .unwrap();
        for _ in 0..30 {
            answer(&rt, |_, want| !matches!(want, Want::Audio | Want::Image));
            step(&rt);
        }
        let lines = finish(&rt, 0);
        let sounds: Vec<_> = lines
            .iter()
            .filter(|l| !l.starts_with("string") && !l.starts_with("decal"))
            .collect();
        assert_eq!(
            sounds,
            [
                "sound after its string Success Success",
                "again Success Success",
                "sound after its decal Success Success",
                "bad id Success Success",
            ]
        );
    }
}
