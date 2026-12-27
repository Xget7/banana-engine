//! Characters wearing their players' avatars: the first spawn waiting on
//! the avatar's answer, and never for good, and the assets the avatar
//! wears coming through the content loader and going on
//! (docs/behavior/characters/looks.md).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Mutex;

use rook_platform::endpoints::Endpoints;

use crate::session::host::ServerHost;
use crate::tests::content::assets::asset_options_with;
use crate::tests::*;

/// An R6 avatar painted Bright red (BrickColor 21) all over.
const RED_R6: &str = r#"{"playerAvatarType":"R6","bodyColors":{"headColorId":21,"torsoColorId":21,"leftArmColorId":21,"rightArmColorId":21,"leftLegColorId":21,"rightLegColorId":21},"scales":{},"assets":[]}"#;

/// A web server on a free local port answering every request with `body`
/// after `delay` of real time.
pub(super) fn answer_after(delay: Duration, body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let accept = move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
            }
            std::thread::sleep(delay);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    };
    rook_platform::get()
        .threads
        .spawn("test-avatar", Box::new(accept))
        .unwrap();
    base
}

fn avatar_options(base: &str) -> Options {
    Options {
        endpoints: Some(Arc::new(Endpoints::new(Some("off"), [("avatar", base)]))),
        // As rook-player runs: content and web answers aren't waited on.
        wait_for_sounds: false,
        ..Options::default()
    }
}

fn head_color(server: &DataModel, name: &str) -> Option<rook_types::Color3> {
    let w = server.runtime.world();
    let players = w.dom.find_service("Players")?;
    let player = w.dom.find_first_child(players, name, false)?;
    let model = w.dom.ref_property(player, "Character")?;
    let head = w.dom.find_first_child(model, "Head", false)?;
    w.dom.color3_property(head, "Color")
}

fn brick(number: u16) -> rook_types::Color3 {
    rook_types::Color3::from(rook_types::BrickColor::from_number(number).unwrap())
}

/// A run stepped when told (headless runs, screenshots) waits for the
/// avatar's answer however long its host takes, so it repeats exactly:
/// the first character wears the look that came, not the default.
#[test]
fn lockstep_runs_wait_for_the_avatar() {
    let base = answer_after(Duration::from_millis(400), RED_R6);
    let session = session_with("", &["A"], 0.25, &avatar_options(&base));
    assert_eq!(head_color(session.server(), "A"), Some(brick(21)));
}

/// A server running by itself spawns a player whose avatar hasn't come
/// within [`crate::session::host::LOOK_WAIT`] seconds with the default
/// look, saying so once, rather than leaving them without a character.
#[test]
fn a_spawn_never_waits_for_good_on_the_avatar() {
    // A host that takes connections and never answers.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", silent.local_addr().unwrap());
    let options = avatar_options(&base);
    let mut server = Server::new(&options).unwrap();
    use_r6(&server);
    server.start();
    let mut host = ServerHost::new(server);
    host.set_lockstep(false);
    host.join("A", 1).unwrap();
    let mut log = Vec::new();
    let steps = ((crate::session::host::LOOK_WAIT + 1.0) * 60.0) as usize;
    for _ in 0..steps {
        host.step();
        log.extend(host.server().take_log());
    }
    assert_eq!(head_color(host.server(), "A"), Some(brick(24)), "default");
    let said: Vec<&str> = log
        .iter()
        .map(|e| e.message.as_str())
        .filter(|m| m.contains("avatar"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    drop(silent);
}

/// An R6 avatar wearing a hat (9001), a shirt (9002), a face (9003) and
/// pants (9004) that the content loader can't find.
const DRESSED_R6: &str = r#"{"playerAvatarType":"R6","bodyColors":{},"scales":{},"assets":[
    {"id":9004,"assetType":{"id":12,"name":"Pants"}},
    {"id":9001,"assetType":{"id":8,"name":"Hat"}},
    {"id":9002,"assetType":{"id":11,"name":"Shirt"}},
    {"id":9003,"assetType":{"id":18,"name":"Face"}},
    {"id":9005,"assetType":{"id":61,"name":"EmoteAnimation"}}]}"#;

/// A model file of the instances `build` makes in a fresh DOM.
pub(super) fn model_of(build: impl FnOnce(&mut rook_dom::Dom) -> InstanceId) -> Vec<u8> {
    let mut dom = rook_dom::Dom::new();
    let root = build(&mut dom);
    let weak = rook_formats::from_dom(&dom, &[root]);
    rook_formats::save(&weak, rook_formats::Format::Binary).unwrap()
}

pub(super) fn child(
    dom: &mut rook_dom::Dom,
    parent: InstanceId,
    class: &str,
    name: &str,
) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_name(id, name.into()).unwrap();
    dom.set_parent(id, Some(parent)).unwrap();
    id
}

fn content(url: &str) -> Value {
    Value::Content(rook_types::Content::from_uri(url.to_owned()))
}

/// The avatar's assets as published models: an Accessory whose Handle's
/// HatAttachment is 0.25 below its center, a Shirt and a face Decal.
pub(super) fn dressed_assets() -> Vec<(u64, Vec<u8>)> {
    let hat = model_of(|dom| {
        let hat = dom.create_by_name("Accessory").unwrap();
        dom.set_name(hat, "TestHat".into()).unwrap();
        let handle = child(dom, hat, "Part", "Handle");
        let a = child(dom, handle, "Attachment", "HatAttachment");
        let at = rook_types::CFrame::from_position(glam::Vec3::new(0.0, -0.25, 0.0));
        dom.set_property_by_name(a, "CFrame", Value::CFrame(at))
            .unwrap();
        hat
    });
    let shirt = model_of(|dom| {
        let shirt = dom.create_by_name("Shirt").unwrap();
        dom.set_name(shirt, "Shirt".into()).unwrap();
        dom.set_property_by_name(shirt, "ShirtTemplateContent", content("rbxassetid://5"))
            .unwrap();
        shirt
    });
    let face = model_of(|dom| {
        let face = dom.create_by_name("Decal").unwrap();
        dom.set_name(face, "face".into()).unwrap();
        dom.set_property_by_name(face, "TextureContent", content("rbxassetid://6"))
            .unwrap();
        face
    });
    vec![(9001, hat), (9002, shirt), (9003, face)]
}

/// A server and session whose one player, A, wears [`DRESSED_R6`], with a
/// script printing `loaded` when its look is all on.
fn dressed_session(name: &str) -> Session {
    dressed_session_with(name, None)
}

/// [`dressed_session`], with `local` as a LocalScript every client runs.
fn dressed_session_with(name: &str, local: Option<&str>) -> Session {
    let base = answer_after(Duration::ZERO, DRESSED_R6);
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        wait_for_sounds: false,
        ..asset_options_with(name, dressed_assets())
    };
    let mut server = Server::new(&options).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        game.Players.PlayerAdded:Connect(function(p)
            p.CharacterAppearanceLoaded:Connect(function(c)
                local hat = c:FindFirstChildOfClass("Accessory")
                print("loaded", c == p.Character, hat and hat.Name, p:HasAppearanceLoaded())
            end)
        end)
        "#,
    );
    if let Some(local) = local {
        add_local_script(&server, "Local", local);
    }
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session
}

/// A client hears its player's look go on once the look has replicated to
/// it: `CharacterAppearanceLoaded` fires there with the dressed character,
/// and `HasAppearanceLoaded` is true from then. A client that joins later
/// finds the looks already on as loaded.
#[test]
fn clients_hear_looks_go_on() {
    let local = r#"
        local Players = game:GetService("Players")
        local p = Players.LocalPlayer
        print(p.Name, "starts", p:HasAppearanceLoaded())
        p.CharacterAppearanceLoaded:Connect(function(c)
            local worn = c:FindFirstChild("TestHat") ~= nil
            print(p.Name, "loaded", c == p.Character, worn, p:HasAppearanceLoaded())
        end)
        for _, other in Players:GetPlayers() do
            if other ~= p then
                print(p.Name, "sees", other.Name, other:HasAppearanceLoaded())
            end
        end
    "#;
    let mut session = dressed_session_with("looks-client", Some(local));
    session.run_for(0.5);
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["A starts false", "A loaded true true true"]
    );
    let b = session.join("B", 2).unwrap();
    session.run_for(0.5);
    assert_eq!(
        lines(session.client(b).unwrap()),
        ["B starts false", "B sees A true", "B loaded true true true"]
    );
    assert_eq!(lines(session.client(0).unwrap()), [] as [&str; 0]);
}

/// A run stepped when told waits for the look's assets as for the
/// avatar's answer, so the look goes on in the same frame every run: the
/// first, where the character spawns.
#[test]
fn lockstep_runs_put_the_look_on_in_the_spawn_frame() {
    for run in 0..3 {
        let mut session = dressed_session(&format!("looks-frame-{run}"));
        session.run_for(1.0 / 60.0);
        let log = lines(session.server());
        assert!(
            log.iter().any(|l| l.starts_with("loaded")),
            "run {run}: {log:?}"
        );
    }
}

/// A spawned character wears its avatar's hat welded to its head where
/// the attachments meet, its shirt and its face; the pants that didn't
/// load leave one warning and the plain legs. `CharacterAppearanceLoaded`
/// fires once, after everything is on.
#[test]
fn a_spawned_character_wears_its_avatars_assets() {
    let mut session = dressed_session("looks");
    session.run_for(0.5);
    let log = lines(session.server());
    assert!(
        log.contains(&"loaded true TestHat true".to_owned()),
        "{log:?}"
    );
    let pants: Vec<&String> = log.iter().filter(|l| l.contains("9004")).collect();
    assert_eq!(pants.len(), 1, "{log:?}");
    let w = session.server().runtime.world();
    let dom = &w.dom;
    let players = dom.find_service("Players").unwrap();
    let player = dom.find_first_child(players, "A", false).unwrap();
    let model = dom.ref_property(player, "Character").unwrap();
    let head = dom.find_first_child(model, "Head", false).unwrap();
    let hat = dom.find_first_child(model, "TestHat", false).unwrap();
    assert_eq!(dom.enum_item_property(hat, "AccessoryType"), Some("Hat"));
    let handle = dom.find_first_child(hat, "Handle", false).unwrap();
    let weld = dom
        .find_first_child(handle, "AccessoryWeld", false)
        .unwrap();
    assert_eq!(dom.ref_property(weld, "Part1"), Some(head));
    let head_at = dom.cframe_property(head, "CFrame").unwrap();
    let handle_at = dom.cframe_property(handle, "CFrame").unwrap();
    // R6's HatAttachment is 0.6 above the head's center.
    let up = head_at.inverse() * handle_at;
    assert!(
        (up.position - glam::Vec3::new(0.0, 0.85, 0.0)).length() < 1e-3,
        "{up:?}"
    );
    let shirt = dom.find_first_child_of_class(model, "Shirt").unwrap();
    assert_eq!(
        dom.content_property(shirt, "ShirtTemplateContent")
            .as_deref(),
        Some("rbxassetid://5")
    );
    let face = dom.find_first_child(head, "face", false).unwrap();
    assert_eq!(
        dom.content_property(face, "TextureContent").as_deref(),
        Some("rbxassetid://6")
    );
    assert!(dom.find_first_child_of_class(model, "Pants").is_none());
}

/// With StarterPlayer.LoadCharacterAppearance off, players join with
/// CanLoadCharacterAppearance off and spawn in the default look without
/// asking for their avatar; their CharacterAppearanceId is their UserId.
#[test]
fn load_character_appearance_off_keeps_the_default_look() {
    let base = answer_after(Duration::ZERO, RED_R6);
    let setup = r#"
        game.StarterPlayer.LoadCharacterAppearance = false
        game.Players.PlayerAdded:Connect(function(p)
            print(p.CanLoadCharacterAppearance, p.CharacterAppearanceId)
        end)
    "#;
    let session = session_with(setup, &["A"], 0.25, &avatar_options(&base));
    assert_eq!(lines(session.server()), ["false 1"]);
    assert_eq!(head_color(session.server(), "A"), Some(brick(24)));
}

/// A description from the avatar API lists what the avatar wears, and
/// ApplyDescription puts it on before returning, and takes off what a
/// later description no longer lists; GetCharacterAppearanceInfoAsync
/// gives the API's answer as a table.
#[test]
fn descriptions_carry_and_apply_what_is_worn() {
    let mut session = dressed_session("looks-apply");
    let setup = r#"
        local Players = game:GetService("Players")
        local p = Players:WaitForChild("A")
        local c = p.Character or p.CharacterAdded:Wait()
        if not p:HasAppearanceLoaded() then p.CharacterAppearanceLoaded:Wait() end
        local h = c:WaitForChild("Humanoid")
        local d = Players:GetHumanoidDescriptionFromUserIdAsync(1)
        print("from api", d.HatAccessory, d.Shirt, d.Pants, d.Face, d.GraphicTShirt)
        local info = Players:GetCharacterAppearanceInfoAsync(1)
        print("info", info.playerAvatarType, #info.assets, info.assets[2].assetType.name)
        local bare = d:Clone()
        bare.HatAccessory = ""
        bare.Shirt = 0
        h:ApplyDescription(bare)
        print("bare", c:FindFirstChild("TestHat"), c:FindFirstChildOfClass("Shirt"))
        h:ApplyDescriptionAsync(d)
        print("dressed", c:FindFirstChild("TestHat") ~= nil, c:FindFirstChildOfClass("Shirt") ~= nil)
        print("applied", h:GetAppliedDescription().HatAccessory)
        local hat = c:FindFirstChild("TestHat")
        h:ApplyDescription(d)
        print("unchanged", c:FindFirstChild("TestHat") == hat)
        h:ApplyDescriptionReset(d)
        print("reset", c:FindFirstChild("TestHat") ~= hat, c:FindFirstChild("TestHat") ~= nil)
    "#;
    add_script(session.server(), "ServerScriptService", "Apply", setup);
    session.run_for(1.0);
    let log: Vec<String> = lines(session.server())
        .into_iter()
        .filter(|l| !l.contains("asset 9004") && !l.starts_with("loaded"))
        .collect();
    assert_eq!(
        log,
        [
            "from api 9001 9002 9004 9003 0",
            "info R6 5 Hat",
            "bare nil nil",
            "dressed true true",
            "applied 9001",
            "unchanged true",
            "reset true true",
        ]
    );
}

const CLEAR_AVATAR_ASSETS: &str = r#"
    {"id":9101,"assetType":{"id":8,"name":"Hat"}},
    {"id":9106,"assetType":{"id":8,"name":"Hat"}},
    {"id":9102,"assetType":{"id":11,"name":"Shirt"}},
    {"id":9103,"assetType":{"id":12,"name":"Pants"}},
    {"id":9104,"assetType":{"id":2,"name":"TShirt"}},
    {"id":9105,"assetType":{"id":27,"name":"Torso"}}
"#;

fn r6_avatar(color: u16, assets: &str) -> String {
    format!(
        r#"{{"playerAvatarType":"R6","bodyColors":{{"headColorId":{color},"torsoColorId":{color},"leftArmColorId":{color},"rightArmColorId":{color},"leftLegColorId":{color},"rightLegColorId":{color}}},"scales":{{}},"assets":[{assets}]}}"#
    )
}

fn serve_avatar(
    answer: impl Fn(&str, usize) -> String + Send + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = seen.clone();
    let accept = move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            if reader.read_line(&mut request).unwrap_or(0) == 0 {
                continue;
            }
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                    break;
                }
            }
            let path = request.split_whitespace().nth(1).unwrap_or("").to_owned();
            let count = {
                let mut seen = recorded.lock().unwrap();
                let count = seen.iter().filter(|p| **p == path).count();
                seen.push(path.clone());
                count
            };
            let body = answer(&path, count);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    };
    rook_platform::get()
        .threads
        .spawn("test-avatar-sequence", Box::new(accept))
        .unwrap();
    (base, seen)
}

fn named_accessory(name: &str) -> Vec<u8> {
    model_of(|dom| {
        let hat = dom.create_by_name("Accessory").unwrap();
        dom.set_name(hat, name.into()).unwrap();
        let handle = child(dom, hat, "Part", "Handle");
        let a = child(dom, handle, "Attachment", "HatAttachment");
        let at = rook_types::CFrame::from_position(glam::Vec3::new(0.0, -0.25, 0.0));
        dom.set_property_by_name(a, "CFrame", Value::CFrame(at))
            .unwrap();
        hat
    })
}

fn clothing_model(class: &str, property: &str, url: &str) -> Vec<u8> {
    model_of(|dom| {
        let item = dom.create_by_name(class).unwrap();
        dom.set_name(item, format!("Clear{class}")).unwrap();
        dom.set_property_by_name(item, property, content(url))
            .unwrap();
        item
    })
}

fn clear_avatar_assets() -> Vec<(u64, Vec<u8>)> {
    let body = model_of(|dom| {
        let root = dom.create_by_name("Model").unwrap();
        dom.set_name(root, "ClearTorso".into()).unwrap();
        child(dom, root, "CharacterMesh", "ClearCharacterMesh");
        root
    });
    vec![
        (9101, named_accessory("ClearHat")),
        (9106, named_accessory("ClearHair")),
        (
            9102,
            clothing_model("Shirt", "ShirtTemplateContent", "rbxassetid://52"),
        ),
        (
            9103,
            clothing_model("Pants", "PantsTemplateContent", "rbxassetid://53"),
        ),
        (
            9104,
            clothing_model("ShirtGraphic", "TextureContent", "rbxassetid://54"),
        ),
        (9105, body),
    ]
}

fn child_classes(dm: &DataModel, player: &str) -> Vec<String> {
    let w = dm.runtime().world();
    let players = w.dom.find_service("Players").unwrap();
    let player = w.dom.find_first_child(players, player, false).unwrap();
    let model = w.dom.ref_property(player, "Character").unwrap();
    let mut classes: Vec<String> = w
        .dom
        .children(model)
        .iter()
        .map(|&c| w.dom.class_name(c).to_owned())
        .collect();
    classes.sort();
    classes
}

fn count_class(dm: &DataModel, player: &str, class: &str) -> usize {
    child_classes(dm, player)
        .iter()
        .filter(|c| c.as_str() == class)
        .count()
}

#[test]
fn clear_character_appearance_clears_only_that_players_worn_look() {
    let (base, seen) = serve_avatar(|_, _| r6_avatar(21, CLEAR_AVATAR_ASSETS));
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        ..asset_options_with("looks-clear", clear_avatar_assets())
    };
    let setup = r#"
        local Players = game:GetService("Players")
        local a, b
        Players.PlayerAdded:Connect(function(p)
            if p.Name == "A" then a = p else b = p end
        end)
        task.spawn(function()
            repeat task.wait() until a and b and a.Character and b.Character
                and a:HasAppearanceLoaded() and b:HasAppearanceLoaded()
            local ac, bc = a.Character, b.Character
            for _, c in {ac, bc} do
                local tee = Instance.new("Decal")
                tee.Name = "Shirt Graphic"
                tee.Parent = c.Torso
            end
            local function counts(c)
                local out = {}
                for _, child in c:GetChildren() do
                    local n = child.ClassName
                    out[n] = (out[n] or 0) + 1
                end
                return out
            end
            local before = counts(ac)
            print("before", before.Accessory, before.Shirt, before.Pants,
                before.ShirtGraphic, before.CharacterMesh, before.BodyColors)
            local removed = {}
            ac.ChildRemoved:Connect(function(c)
                local n = c.ClassName
                removed[n] = (removed[n] or 0) + 1
            end)
            local ok, err = pcall(function() a:ClearCharacterAppearance() end)
            print("clear", ok, err)
            local afterA, afterB = counts(ac), counts(bc)
            print("after", afterA.Accessory or 0, afterA.Shirt or 0,
                afterA.Pants or 0, afterA.ShirtGraphic or 0,
                afterA.CharacterMesh or 0, afterA.BodyColors or 0)
            print("removed", removed.Accessory or 0, removed.Shirt or 0,
                removed.Pants or 0, removed.ShirtGraphic or 0,
                removed.CharacterMesh or 0, removed.BodyColors or 0)
            print("other", afterB.Accessory or 0, afterB.Shirt or 0,
                afterB.Pants or 0, afterB.ShirtGraphic or 0,
                afterB.CharacterMesh or 0, afterB.BodyColors or 0)
            print("legacy", ac.Torso:FindFirstChild("Shirt Graphic") == nil,
                ac.Torso:FindFirstChild("roblox") ~= nil,
                bc.Torso:FindFirstChild("Shirt Graphic") ~= nil)
            print("face", ac.Head:FindFirstChild("face") ~= nil,
                a:HasAppearanceLoaded(), ac.Head.Color == ac.Torso.Color)
            local ok2, err2 = pcall(function() a:ClearCharacterAppearance() end)
            local again = counts(ac)
            print("repeat", ok2, err2, again.Accessory or 0, again.Shirt or 0,
                again.Pants or 0, again.ShirtGraphic or 0,
                again.CharacterMesh or 0, again.BodyColors or 0)
            local badOk, badErr = pcall(function() workspace:ClearCharacterAppearance() end)
            print("invalid", badOk,
                string.find(tostring(badErr), "ClearCharacterAppearance", 1, true) ~= nil)
            print("done")
        end)
    "#;
    let session = r6_session_with(setup, &["A", "B"], 0.6, &options);
    let log = lines(session.server());
    for expected in [
        "before 2 1 1 1 1 1",
        "clear true nil",
        "after 0 0 0 0 0 0",
        "removed 2 1 1 1 1 1",
        "other 2 1 1 1 1 1",
        "legacy true true true",
        "face true true true",
        "repeat true nil 0 0 0 0 0 0",
        "invalid false true",
        "done",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    assert_eq!(seen.lock().unwrap().len(), 2, "{seen:?}");

    for dm in [
        session.server(),
        session.client(0).unwrap(),
        session.client(1).unwrap(),
    ] {
        for class in [
            "Accessory",
            "Shirt",
            "Pants",
            "CharacterMesh",
            "BodyColors",
            "ShirtGraphic",
        ] {
            assert_eq!(count_class(dm, "A", class), 0, "A {class}");
        }
        assert_eq!(count_class(dm, "A", "Accessory"), 0);
        assert_eq!(count_class(dm, "B", "Accessory"), 2);
        assert_eq!(count_class(dm, "B", "Shirt"), 1);
        assert_eq!(count_class(dm, "B", "Pants"), 1);
        assert_eq!(count_class(dm, "B", "CharacterMesh"), 1);
        assert_eq!(count_class(dm, "B", "BodyColors"), 1);
        assert_eq!(count_class(dm, "B", "ShirtGraphic"), 1);

        let (a_model, _) = character(dm, "A");
        let (b_model, _) = character(dm, "B");
        let w = dm.runtime().world();
        let dom = &w.dom;
        for part in [
            "Head",
            "Torso",
            "Left Arm",
            "Right Arm",
            "Left Leg",
            "Right Leg",
        ] {
            let id = dom.find_first_child(a_model, part, false).unwrap();
            assert_eq!(
                dom.color3_property(id, "Color"),
                Some(brick(21)),
                "A {part}"
            );
        }
        let head_a = dom.find_first_child(a_model, "Head", false).unwrap();
        let face = dom.find_first_child(head_a, "face", false).unwrap();
        assert!(dom.is_a(face, "Decal"));
        assert_eq!(
            dom.content_property(face, "TextureContent").as_deref(),
            Some("rbxasset://textures/face.png")
        );
        let torso_a = dom.find_first_child(a_model, "Torso", false).unwrap();
        let torso_b = dom.find_first_child(b_model, "Torso", false).unwrap();
        assert!(
            dom.find_first_child(torso_a, "Shirt Graphic", false)
                .is_none()
        );
        assert!(dom.find_first_child(torso_a, "roblox", false).is_some());
        assert!(
            dom.find_first_child(torso_b, "Shirt Graphic", false)
                .is_some()
        );
        let head_b = dom.find_first_child(b_model, "Head", false).unwrap();
        assert_eq!(dom.color3_property(head_b, "Color"), Some(brick(21)));
    }
}

#[test]
fn clear_character_appearance_without_a_character_is_a_noop() {
    let setup = r#"
        game.Players.CharacterAutoLoads = false
        game.Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            task.spawn(function()
                task.wait(0.1)
                local ok, err = pcall(function() p:ClearCharacterAppearance() end)
                print("none", p.Character == nil, ok, err)
                local badOk, badErr = pcall(function() workspace:ClearCharacterAppearance() end)
                print("invalid", badOk,
                    string.find(tostring(badErr), "ClearCharacterAppearance", 1, true) ~= nil)
                print("done")
            end)
        end)
    "#;
    let session = session_with(setup, &["A"], 0.4, &Options::default());
    let log = lines(session.server());
    for expected in ["none true true nil", "invalid false true", "done"] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    let w = session.server().runtime().world();
    let players = w.dom.find_service("Players").unwrap();
    let a = w.dom.find_first_child(players, "A", false).unwrap();
    assert!(w.dom.ref_property(a, "Character").is_none());
}

#[test]
fn clear_cached_avatar_appearance_refetches_only_that_players_look() {
    let (base, seen) = serve_avatar(|path, count| {
        if path.ends_with("/users/1/avatar") {
            r6_avatar(if count == 0 { 21 } else { 23 }, "")
        } else if path.ends_with("/users/2/avatar") {
            r6_avatar(if count == 0 { 37 } else { 21 }, "")
        } else {
            r6_avatar(24, "")
        }
    });
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        ..Options::default()
    };
    let setup = r#"
        local Players = game:GetService("Players")
        local a, b
        Players.PlayerAdded:Connect(function(p)
            if p.Name == "A" then a = p else b = p end
        end)
        task.spawn(function()
            repeat task.wait() until a and b
            if not a.Character then a.CharacterAdded:Wait() end
            if not a:HasAppearanceLoaded() then a.CharacterAppearanceLoaded:Wait() end
            if not b.Character then b.CharacterAdded:Wait() end
            if not b:HasAppearanceLoaded() then b.CharacterAppearanceLoaded:Wait() end
            local a1, b1 = a.Character, b.Character
            local ac, bc = a1.Head.Color, b1.Head.Color
            local ok, err = pcall(function()
                a:ClearCachedAvatarAppearance()
                a:ClearCachedAvatarAppearance()
            end)
            print("clear", ok, err, a.Character == a1, a1.Head.Color == ac)
            local badOk, badErr = pcall(function() workspace:ClearCachedAvatarAppearance() end)
            print("invalid", badOk,
                string.find(tostring(badErr), "ClearCachedAvatarAppearance", 1, true) ~= nil)
            b:LoadCharacter()
            print("cached", b.Character ~= b1, b.Character.Head.Color == bc, a.Character == a1)
            a:LoadCharacterAsync()
            local a2 = a.Character
            print("fresh", a2 ~= a1, a2.Head.Color ~= ac,
                b.Character ~= b1, b.Character.Head.Color == bc)
            local a2c = a2.Head.Color
            a:LoadCharacterAsync()
            print("again", a.Character ~= a2, a.Character.Head.Color == a2c,
                b.Character.Head.Color == bc)
            print("done")
        end)
    "#;
    let session = session_with(setup, &["A", "B"], 1.0, &options);
    let log = lines(session.server());
    for expected in [
        "clear true nil true true",
        "invalid false true",
        "cached true true true",
        "fresh true true true true",
        "again true true true",
        "done",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    {
        let seen = seen.lock().unwrap();
        assert_eq!(
            seen.iter()
                .filter(|p| p.ends_with("/users/1/avatar"))
                .count(),
            2,
            "{seen:?}"
        );
        assert_eq!(
            seen.iter()
                .filter(|p| p.ends_with("/users/2/avatar"))
                .count(),
            1,
            "{seen:?}"
        );
        assert_eq!(seen.len(), 3, "{seen:?}");
    }
    for dm in [
        session.server(),
        session.client(0).unwrap(),
        session.client(1).unwrap(),
    ] {
        assert_eq!(head_color(dm, "A"), Some(brick(23)));
        assert_eq!(head_color(dm, "B"), Some(brick(37)));
    }
}

#[test]
fn clear_cached_avatar_appearance_without_a_cached_look_keeps_default() {
    let setup = r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            task.spawn(function()
                if not p.Character then p.CharacterAdded:Wait() end
                if not p:HasAppearanceLoaded() then p.CharacterAppearanceLoaded:Wait() end
                local old = p.Character
                local oldColor = old.Head.Color
                local ok, err = pcall(function()
                    p:ClearCachedAvatarAppearance()
                    p:ClearCachedAvatarAppearance()
                    p:LoadCharacterAsync()
                end)
                print("default", ok, err, p.Character ~= old,
                    p.Character.Head.Color == oldColor)
                print("done")
            end)
        end)
    "#;
    let session = session_with(setup, &["A"], 0.5, &Options::default());
    let log = lines(session.server());
    for expected in ["default true nil true true", "done"] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    assert_eq!(head_color(session.server(), "A"), Some(brick(24)));
}

fn description_assets() -> Vec<(u64, Vec<u8>)> {
    let face = model_of(|dom| {
        let face = dom.create_by_name("Decal").unwrap();
        dom.set_name(face, "face".into()).unwrap();
        dom.set_property_by_name(face, "TextureContent", content("rbxassetid://64"))
            .unwrap();
        face
    });
    vec![
        (9201, named_accessory("DescriptionHat")),
        (
            9202,
            clothing_model("Shirt", "ShirtTemplateContent", "rbxassetid://62"),
        ),
        (
            9203,
            clothing_model("Pants", "PantsTemplateContent", "rbxassetid://63"),
        ),
        (9204, face),
        (9205, named_accessory("DeprecatedHat")),
    ]
}

#[test]
fn load_character_with_humanoid_description_applies_look_and_repeats() {
    let (base, seen) = serve_avatar(|path, _| {
        if path.ends_with("/users/1/avatar") {
            r6_avatar(21, "")
        } else {
            r6_avatar(37, "")
        }
    });
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        ..asset_options_with("looks-description", description_assets())
    };
    let mut server = Server::new(&options).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.CharacterAutoLoads = false
        local a, b
        Players.PlayerAdded:Connect(function(p)
            if p.Name == "A" then a = p else b = p end
            p.CharacterAdded:Connect(function(c)
                print("server +", p.Name, c.Name, p.Character == c)
            end)
            p.CharacterRemoving:Connect(function(c)
                print("server -", p.Name, c.Name, p.Character == c)
            end)
            p.CharacterAppearanceLoaded:Connect(function(c)
                print("server look", p.Name, c.Name, p:HasAppearanceLoaded())
            end)
        end)
        task.spawn(function()
            repeat task.wait() until a and b
            a:LoadCharacterAsync()
            b:LoadCharacterAsync()
            print("initial", a.Character ~= nil, b.Character ~= nil,
                a:HasAppearanceLoaded(), b:HasAppearanceLoaded())
            task.wait(0.1)
            local function makeDesc(head, torso, hat, shirt, pants)
                local d = Instance.new("HumanoidDescription")
                d.HeadColor = head
                d.TorsoColor = torso
                d.LeftArmColor = Color3.new(0, 0, 1)
                d.RightArmColor = Color3.new(1, 1, 0)
                d.LeftLegColor = Color3.new(0, 1, 1)
                d.RightLegColor = Color3.new(1, 0, 1)
                d.HeightScale = 1.25
                d.WidthScale = 1.1
                d.DepthScale = 0.9
                d.HeadScale = 1.2
                d.BodyTypeScale = 0.4
                d.ProportionScale = 0.6
                d.HatAccessory = tostring(hat)
                d.BackAccessory = "9299"
                d.Shirt = shirt
                d.Pants = pants
                d.Face = 9204
                return d
            end
            local a0, b0 = a.Character, b.Character
            local a0c, b0c = a0.Head.Color, b0.Head.Color
            local d1 = makeDesc(Color3.new(0, 1, 0), Color3.new(1, 0, 0), 9201, 9202, 9203)
            local ok1, err1 = pcall(function()
                a:LoadCharacterWithHumanoidDescriptionAsync(d1, Enum.AssetTypeVerification.Default)
            end)
            local c1 = a.Character
            print("first ok", ok1, err1, c1 ~= nil, a:HasAppearanceLoaded())
            if c1 then
                print("first colors", c1.Head.Color == d1.HeadColor,
                    c1.Torso.Color == d1.TorsoColor,
                    c1["Left Arm"].Color == d1.LeftArmColor,
                    c1["Right Arm"].Color == d1.RightArmColor)
                print("first assets", c1:FindFirstChild("DescriptionHat") ~= nil,
                    c1:FindFirstChildOfClass("Shirt") ~= nil,
                    c1:FindFirstChildOfClass("Pants") ~= nil,
                    c1.Head:FindFirstChild("face").Texture == "rbxassetid://64")
                local ad1 = c1:FindFirstChildOfClass("Humanoid"):GetAppliedDescription()
                print("first applied", ad1 ~= d1, ad1.HeadColor == d1.HeadColor,
                    ad1.HatAccessory, ad1.Shirt,
                    math.abs(ad1.HeightScale - 1.25) < 1e-4,
                    math.abs(ad1.BodyTypeScale - 0.4) < 1e-4)
                print("first isolated", b.Character == b0, b0.Head.Color == b0c)
            end
            task.wait(0.1)
            local c1 = a.Character
            local d2 = makeDesc(Color3.new(0, 0, 1), Color3.new(0, 1, 0), 9205, 0, 0)
            d2.Face = 0
            d2.BackAccessory = ""
            local ok2, err2 = pcall(function()
                a:LoadCharacterWithHumanoidDescription(d2)
            end)
            local c2 = a.Character
            print("second ok", ok2, err2, c2 ~= c1, c1.Parent == nil,
                c2 ~= nil, a:HasAppearanceLoaded())
            if c2 then
                local ad2 = c2:FindFirstChildOfClass("Humanoid"):GetAppliedDescription()
                print("second colors", c2.Head.Color == d2.HeadColor,
                    c2.Torso.Color == d2.TorsoColor)
                print("second assets", c2:FindFirstChild("DeprecatedHat") ~= nil,
                    c2:FindFirstChild("DescriptionHat") == nil,
                    c2:FindFirstChildOfClass("Shirt") == nil,
                    c2:FindFirstChildOfClass("Pants") == nil)
                print("second applied", ad2.HatAccessory, ad2.Shirt,
                    math.abs(ad2.WidthScale - 1.1) < 1e-4)
                print("second isolated", b.Character == b0, b0.Head.Color == b0c)
            end
            task.wait(0.1)
            local c2 = a.Character
            a:LoadCharacterAsync()
            print("cached", a.Character ~= c2, a.Character.Head.Color == a0c,
                b.Character == b0, b.Character.Head.Color == b0c)
            task.wait(0.1)
            print("done")
        end)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local me = game:GetService("Players").LocalPlayer
        local look = 0
        me.CharacterAdded:Connect(function(c)
            print("client +", me.Name, c.Name, c == me.Character)
        end)
        me.CharacterRemoving:Connect(function(c)
            print("client -", me.Name, c.Name)
        end)
        me.CharacterAppearanceLoaded:Connect(function(c)
            look += 1
            print("client look", me.Name, look,
                c.Head.Color == BrickColor.new(21).Color,
                c.Head.Color == BrickColor.new(37).Color,
                c.Head.Color == Color3.new(0, 1, 0),
                c.Head.Color == Color3.new(0, 0, 1),
                c:FindFirstChild("DescriptionHat") ~= nil,
                c:FindFirstChild("DeprecatedHat") ~= nil,
                me:HasAppearanceLoaded())
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(2.0);

    let log = lines(session.server());
    for expected in [
        "initial true true true true",
        "first ok true nil true true",
        "first colors true true true true",
        "first assets true true true true",
        "first applied true true 9201 9202 true true",
        "first isolated true true",
        "second ok true nil true true true true",
        "second colors true true",
        "second assets true true true true",
        "second applied 9205 0 true",
        "second isolated true true",
        "cached true true true true",
        "done",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    let missing: Vec<&String> = log.iter().filter(|l| l.contains("9299")).collect();
    assert_eq!(missing.len(), 1, "{missing:?}");
    let event_order: Vec<&str> = log
        .iter()
        .map(String::as_str)
        .filter(|l| {
            l.starts_with("server +") || l.starts_with("server -") || l.starts_with("server look")
        })
        .collect();
    assert_eq!(
        event_order,
        [
            "server + A A true",
            "server look A A true",
            "server + B B true",
            "server look B B true",
            "server - A A true",
            "server + A A true",
            "server look A A true",
            "server - A A true",
            "server + A A true",
            "server look A A true",
            "server - A A true",
            "server + A A true",
            "server look A A true",
        ],
        "{log:?}"
    );
    {
        let seen = seen.lock().unwrap();
        assert_eq!(
            seen.iter()
                .filter(|p| p.ends_with("/users/1/avatar"))
                .count(),
            1,
            "{seen:?}"
        );
        assert_eq!(
            seen.iter()
                .filter(|p| p.ends_with("/users/2/avatar"))
                .count(),
            1,
            "{seen:?}"
        );
        assert_eq!(seen.len(), 2, "{seen:?}");
    }

    assert_eq!(
        lines(session.client(0).unwrap()),
        [
            "client + A A true",
            "client look A 1 true false false false false false true",
            "client - A A",
            "client + A A true",
            "client look A 2 false false true false true false true",
            "client - A A",
            "client + A A true",
            "client look A 3 false false false true false true true",
            "client - A A",
            "client + A A true",
            "client look A 4 true false false false false false true",
        ]
    );
    assert_eq!(
        lines(session.client(1).unwrap()),
        [
            "client + B B true",
            "client look B 1 false true false false false false true",
        ]
    );

    {
        let dm = session.server();
        let (a_model, _) = character(dm, "A");
        let w = dm.runtime().world();
        let dom = &w.dom;
        let humanoid = dom.find_first_child_of_class(a_model, "Humanoid").unwrap();
        let applied = dom
            .find_first_child_of_class(humanoid, "HumanoidDescription")
            .unwrap();
        assert_eq!(dom.color3_property(applied, "HeadColor"), Some(brick(21)));
    }
    for dm in [
        session.server(),
        session.client(0).unwrap(),
        session.client(1).unwrap(),
    ] {
        assert_eq!(head_color(dm, "A"), Some(brick(21)));
        assert_eq!(head_color(dm, "B"), Some(brick(37)));
        assert_eq!(count_class(dm, "A", "Accessory"), 0);
        assert_eq!(count_class(dm, "B", "Accessory"), 0);
        let (a_model, _) = character(dm, "A");
        let (b_model, _) = character(dm, "B");
        assert_ne!(a_model, b_model);
        let w = dm.runtime().world();
        let dom = &w.dom;
        let humanoid = dom.find_first_child_of_class(a_model, "Humanoid").unwrap();
        assert!(
            dom.find_first_child_of_class(humanoid, "HumanoidDescription")
                .is_some()
        );
        assert!(
            dom.find_first_child(a_model, "DescriptionHat", false)
                .is_none()
        );
        assert!(
            dom.find_first_child(a_model, "DeprecatedHat", false)
                .is_none()
        );
    }
}

#[test]
fn load_character_with_humanoid_description_denies_clients_and_invalid_inputs() {
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::offline())),
        ..Options::default()
    };
    let mut server = Server::new(&options).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        r#"
        local Players = game:GetService("Players")
        Players.CharacterAutoLoads = false
        Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            task.spawn(function()
                p:LoadCharacterAsync()
                local old = p.Character
                local added, removed = 0, 0
                p.CharacterAdded:Connect(function() added += 1 end)
                p.CharacterRemoving:Connect(function() removed += 1 end)
                local desc = Instance.new("HumanoidDescription")
                local function check(label, fn)
                    local ok, err = pcall(fn)
                    print(label, ok, tostring(err))
                end
                check("missingAsync", function()
                    p:LoadCharacterWithHumanoidDescriptionAsync()
                end)
                check("missingDeprecated", function()
                    p:LoadCharacterWithHumanoidDescription()
                end)
                check("nilDesc", function()
                    p:LoadCharacterWithHumanoidDescription(nil)
                end)
                check("partAsync", function()
                    p:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("Part"))
                end)
                check("partDeprecated", function()
                    p:LoadCharacterWithHumanoidDescription(Instance.new("Part"))
                end)
                check("badEnum", function()
                    p:LoadCharacterWithHumanoidDescriptionAsync(desc, 99)
                end)
                check("otherEnum", function()
                    p:LoadCharacterWithHumanoidDescription(desc, Enum.Material.Plastic)
                end)
                check("wrongReceiver", function()
                    workspace:LoadCharacterWithHumanoidDescriptionAsync(desc)
                end)
                print("unchanged", p.Character == old, old.Parent == workspace,
                    added, removed, p:HasAppearanceLoaded())
                print("done")
            end)
        end)
        "#,
    );
    add_local_script(
        &server,
        "Watch",
        r#"
        local p = game:GetService("Players").LocalPlayer
        repeat task.wait() until p.Character
        local old = p.Character
        local desc = Instance.new("HumanoidDescription")
        local ok1, err1 = pcall(function()
            p:LoadCharacterWithHumanoidDescriptionAsync(desc)
        end)
        local ok2, err2 = pcall(function()
            p:LoadCharacterWithHumanoidDescription(desc)
        end)
        print("denied", ok1, tostring(err1))
        print("deniedDeprecated", ok2, tostring(err2))
        print("client unchanged", p.Character == old)
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.run_for(1.0);

    let log = lines(session.server());
    for expected in [
        "missingAsync false Argument 1 missing or nil",
        "missingDeprecated false Argument 1 missing or nil",
        "nilDesc false Argument 1 missing or nil",
        "partAsync false Argument 1 is invalid: expected 'HumanoidDescription' instance type",
        "partDeprecated false Argument 1 is invalid: expected 'HumanoidDescription' instance type",
        "badEnum false Unable to cast double to AssetTypeVerification",
        "otherEnum false Unable to cast Material to AssetTypeVerification",
        "unchanged true true 0 0 true",
        "done",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    assert!(
        log.iter().any(|l| {
            l.starts_with("wrongReceiver false")
                && l.contains("LoadCharacterWithHumanoidDescriptionAsync")
        }),
        "{log:?}"
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        [
            "denied false LoadCharacter can only be called by the backend server",
            "deniedDeprecated false LoadCharacter can only be called by the backend server",
            "client unchanged true",
        ]
    );
}

#[test]
fn load_character_with_humanoid_description_preserves_avatar_cache() {
    let (base, seen) = serve_avatar(|path, count| {
        if path.ends_with("/users/1/avatar") {
            r6_avatar(if count == 0 { 21 } else { 23 }, "")
        } else {
            r6_avatar(37, "")
        }
    });
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        ..asset_options_with("looks-description-cache", Vec::new())
    };
    let setup = r#"
        local Players = game:GetService("Players")
        Players.PlayerAdded:Connect(function(p)
            if p.Name ~= "A" then return end
            task.spawn(function()
                local c0 = p.Character or p.CharacterAdded:Wait()
                if not p:HasAppearanceLoaded() then p.CharacterAppearanceLoaded:Wait() end
                local c0c = c0.Head.Color
                local desc = Instance.new("HumanoidDescription")
                desc.HeadColor = Color3.new(0, 1, 0)
                desc.TorsoColor = desc.HeadColor
                local ok1, err1 = pcall(function()
                    p:LoadCharacterWithHumanoidDescriptionAsync(desc)
                end)
                local c1 = p.Character
                print("desc", ok1, err1, c1 ~= c0, c1.Head.Color == desc.HeadColor)
                p:LoadCharacterAsync()
                local c2 = p.Character
                print("kept", c2 ~= c1, c2.Head.Color == c0c)
                p:ClearCachedAvatarAppearance()
                local blue = Instance.new("HumanoidDescription")
                blue.HeadColor = Color3.new(0, 0, 1)
                blue.TorsoColor = blue.HeadColor
                local ok2, err2 = pcall(function()
                    p:LoadCharacterWithHumanoidDescriptionAsync(blue)
                end)
                local c3 = p.Character
                print("empty", ok2, err2, c3 ~= c2, c3.Head.Color == blue.HeadColor)
                local c3c = c3.Head.Color
                p:LoadCharacterAsync()
                local c4 = p.Character
                print("refetched", c4 ~= c3, c4.Head.Color ~= c3c)
                print("done")
            end)
        end)
    "#;
    let session = session_with(setup, &["A"], 1.5, &options);
    let log = lines(session.server());
    for expected in [
        "desc true nil true true",
        "kept true true",
        "empty true nil true true",
        "refetched true true",
        "done",
    ] {
        assert!(
            log.iter().any(|l| l == expected),
            "missing {expected:?} in {log:?}"
        );
    }
    {
        let seen = seen.lock().unwrap();
        assert_eq!(
            seen.iter()
                .filter(|p| p.ends_with("/users/1/avatar"))
                .count(),
            2,
            "{seen:?}"
        );
        assert_eq!(seen.len(), 2, "{seen:?}");
    }
    assert_eq!(head_color(session.server(), "A"), Some(brick(23)));
}

#[test]
fn load_character_with_humanoid_description_matches_studio_fixture() {
    const FIXTURE: &str = r#"local players=game:GetService("Players")
local p=players.LocalPlayer or players:GetPlayers()[1] or players.PlayerAdded:Wait()
if not p.Character then p.CharacterAdded:Wait() end
if not p:HasAppearanceLoaded() then p.CharacterAppearanceLoaded:Wait() end
local d=Instance.new("HumanoidDescription")
d.HeadColor=Color3.fromRGB(255,0,0)
local rows={}
local function probe(label,fn)
 local old=p.Character
 local events={}
 local a=p.CharacterRemoving:Connect(function() table.insert(events,"remove") end)
 local b=p.CharacterAdded:Connect(function() table.insert(events,"add") end)
 local c=p.CharacterAppearanceLoaded:Connect(function() table.insert(events,"appearance") end)
 local ok,msg=pcall(fn)
 table.insert(events,"return")
 task.wait(0.35)
 a:Disconnect() b:Disconnect() c:Disconnect()
 local head=p.Character and p.Character:FindFirstChild("Head")
 table.insert(rows,table.concat({label,tostring(ok),tostring(old==p.Character),table.concat(events,","),tostring(head and head.Color==d.HeadColor),tostring(p:HasAppearanceLoaded()),ok and "ok" or (tostring(msg):gsub("^.-:%d+: ",""))}," "))
end
probe("missing",function() p:LoadCharacterWithHumanoidDescriptionAsync() end)
probe("wrong",function() p:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("Part")) end)
probe("async",function() p:LoadCharacterWithHumanoidDescriptionAsync(d) end)
d.HeadColor=Color3.fromRGB(0,0,255)
probe("legacy",function() p:LoadCharacterWithHumanoidDescription(d) end)
d:Destroy()
script:SetAttribute("Trace",table.concat(rows,"\n"))"#;
    let options = || Options {
        endpoints: Some(Arc::new(Endpoints::offline())),
        ..Options::default()
    };
    let server_session = {
        let options = options();
        let mut server = Server::new(&options).unwrap();
        use_r6(&server);
        add_script(&server, "ServerScriptService", "AvatarPlay", FIXTURE);
        server.start();
        let mut session = Session::new(server, options);
        session.join("A", 1).unwrap();
        session.run_for(3.0);
        session
    };
    let client_session = {
        let options = options();
        let mut server = Server::new(&options).unwrap();
        use_r6(&server);
        add_local_script(&server, "AvatarPlay", FIXTURE);
        server.start();
        let mut session = Session::new(server, options);
        session.join("A", 1).unwrap();
        session.run_for(3.0);
        session
    };
    let trace = |dm: &DataModel, server_side: bool| -> Vec<String> {
        let w = dm.runtime().world();
        let dom = &w.dom;
        let script = if server_side {
            dom.find_service("ServerScriptService")
                .and_then(|s| dom.find_first_child(s, "AvatarPlay", false))
        } else {
            dom.local_player()
                .and_then(|p| dom.find_first_child(p, "PlayerScripts", false))
                .and_then(|s| dom.find_first_child(s, "AvatarPlay", false))
        };
        match script.and_then(|s| dom.attribute(s, "Trace")) {
            Some(Value::String(s)) => s.lines().map(str::to_owned).collect(),
            _ => Vec::new(),
        }
    };
    let server_trace = trace(server_session.server(), true);
    let client_trace = trace(client_session.client(0).unwrap(), false);
    assert_eq!(
        server_trace,
        [
            "missing false true return false true Argument 1 missing or nil",
            "wrong false true return false true Argument 1 is invalid: expected 'HumanoidDescription' instance type",
            "async true false remove,add,appearance,return true true ok",
            "legacy true false remove,add,appearance,return true true ok",
        ],
        "server {server_trace:?} client {client_trace:?}"
    );
    assert_eq!(
        client_trace,
        [
            "missing false true return false true Argument 1 missing or nil",
            "wrong false true return false true Argument 1 is invalid: expected 'HumanoidDescription' instance type",
            "async false true return false true LoadCharacter can only be called by the backend server",
            "legacy false true return false true LoadCharacter can only be called by the backend server",
        ],
        "server {server_trace:?} client {client_trace:?}"
    );
}

const R15_JOINTS: [(&str, &str, &str, [f32; 3]); 15] = [
    ("Root", "HumanoidRootPart", "LowerTorso", [0.0, -1.0, 0.0]),
    ("Waist", "LowerTorso", "UpperTorso", [0.0, 1.0, 0.0]),
    ("Neck", "UpperTorso", "Head", [0.0, 1.5, 0.0]),
    (
        "LeftShoulder",
        "UpperTorso",
        "LeftUpperArm",
        [-1.5, 0.5, 0.0],
    ),
    (
        "LeftElbow",
        "LeftUpperArm",
        "LeftLowerArm",
        [0.0, -1.0, 0.0],
    ),
    ("LeftWrist", "LeftLowerArm", "LeftHand", [0.0, -1.0, 0.0]),
    (
        "RightShoulder",
        "UpperTorso",
        "RightUpperArm",
        [1.5, 0.5, 0.0],
    ),
    (
        "RightElbow",
        "RightUpperArm",
        "RightLowerArm",
        [0.0, -1.0, 0.0],
    ),
    ("RightWrist", "RightLowerArm", "RightHand", [0.0, -1.0, 0.0]),
    ("LeftHip", "LowerTorso", "LeftUpperLeg", [-0.5, -1.0, 0.0]),
    ("LeftKnee", "LeftUpperLeg", "LeftLowerLeg", [0.0, -1.0, 0.0]),
    ("LeftAnkle", "LeftLowerLeg", "LeftFoot", [0.0, -1.0, 0.0]),
    ("RightHip", "LowerTorso", "RightUpperLeg", [0.5, -1.0, 0.0]),
    (
        "RightKnee",
        "RightUpperLeg",
        "RightLowerLeg",
        [0.0, -1.0, 0.0],
    ),
    ("RightAnkle", "RightLowerLeg", "RightFoot", [0.0, -1.0, 0.0]),
];

fn sized(dom: &mut rook_dom::Dom, parent: InstanceId, name: &str) -> InstanceId {
    let part = child(dom, parent, "Part", name);
    let size = rook_types::Vector3(glam::Vec3::ONE);
    dom.set_property_by_name(part, "Size", Value::Vector3(size))
        .unwrap();
    part
}

fn jointed_rig() -> Vec<u8> {
    model_of(|dom| {
        let model = dom.create_by_name("Model").unwrap();
        let humanoid = child(dom, model, "Humanoid", "Humanoid");
        dom.set_property_by_name(humanoid, "RigType", Value::Enum(1))
            .unwrap();
        sized(dom, model, "HumanoidRootPart");
        for (name, from, to, at) in R15_JOINTS {
            let from = dom.find_first_child(model, from, false).unwrap();
            let to = sized(dom, model, to);
            let joint = child(dom, to, "Motor6D", name);
            let at = rook_types::CFrame::from_position(at.into());
            for (property, value) in [
                ("Part0", Value::Ref(Some(from.to_ref()))),
                ("Part1", Value::Ref(Some(to.to_ref()))),
                ("C0", Value::CFrame(at)),
            ] {
                dom.set_property_by_name(joint, property, value).unwrap();
            }
        }
        model
    })
}

fn body_part_asset(names: &[&str]) -> Vec<u8> {
    model_of(|dom| {
        let asset = dom.create_by_name("Model").unwrap();
        let folder = child(dom, asset, "Folder", "R15ArtistIntent");
        for name in names {
            sized(dom, folder, name);
        }
        asset
    })
}

fn joints_and_offsets(dm: &DataModel, player: &str) -> (Vec<String>, Vec<(String, glam::Vec3)>) {
    let w = dm.runtime.world();
    let dom = &w.dom;
    let players = dom.find_service("Players").unwrap();
    let player = dom.find_first_child(players, player, false).unwrap();
    let model = dom.ref_property(player, "Character").unwrap();
    let root = dom
        .find_first_child(model, "HumanoidRootPart", false)
        .unwrap();
    let root = dom.cframe_property(root, "CFrame").unwrap().inverse();
    let named = |id: Option<InstanceId>| {
        id.filter(|&id| dom.parent(id) == Some(model))
            .map_or("missing", |id| dom.name(id))
    };
    let mut joints = Vec::new();
    let mut offsets = Vec::new();
    for id in dom.descendants(model) {
        if dom.is_a(id, "Motor6D") {
            joints.push(format!(
                "{} in {}: {} to {}",
                dom.name(id),
                named(dom.parent(id)),
                named(dom.ref_property(id, "Part0")),
                named(dom.ref_property(id, "Part1")),
            ));
        } else if let Some(at) = dom.cframe_property(id, "CFrame") {
            offsets.push((dom.name(id).to_owned(), (root * at).position));
        }
    }
    joints.sort();
    offsets.sort_by(|a, b| a.0.cmp(&b.0));
    (joints, offsets)
}

#[test]
fn an_r15_body_dressed_in_its_spawn_frame_keeps_its_joints_on_clients() {
    let avatar = r#"{"playerAvatarType":"R15","bodyColors":{},"scales":{},"assets":[
        {"id":9301,"assetType":{"id":27,"name":"Torso"}},
        {"id":9302,"assetType":{"id":28,"name":"RightArm"}},
        {"id":9303,"assetType":{"id":29,"name":"LeftArm"}},
        {"id":9304,"assetType":{"id":30,"name":"LeftLeg"}},
        {"id":9305,"assetType":{"id":31,"name":"RightLeg"}}]}"#;
    let assets = [
        (9301, &["UpperTorso", "LowerTorso"][..]),
        (9302, &["RightUpperArm", "RightLowerArm", "RightHand"]),
        (9303, &["LeftUpperArm", "LeftLowerArm", "LeftHand"]),
        (9304, &["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"]),
        (9305, &["RightUpperLeg", "RightLowerLeg", "RightFoot"]),
    ];
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("looks-r15-joints-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/avatar")).unwrap();
    std::fs::write(
        dir.join("content/avatar/characterR15DynamicHeadV2.rbxm"),
        jointed_rig(),
    )
    .unwrap();
    let cache = rook_content::resolver::cache::Cache::open(dir.join("cache")).unwrap();
    for (id, names) in assets {
        cache
            .put(
                &format!("asset-{id}"),
                &body_part_asset(names),
                &format!("test://{id}"),
            )
            .unwrap();
    }
    let mut config = rook_content::Config::empty();
    config.order = vec![
        rook_content::ProviderKind::Install,
        rook_content::ProviderKind::Delivery,
    ];
    config.install = rook_content::resolver::install::Install::at(
        &dir,
        rook_content::resolver::install::InstallKind::Custom,
    );
    config.cache_dir = Some(dir.join("cache"));
    let base = answer_after(Duration::ZERO, avatar);
    let options = Options {
        content: Some(Arc::new(rook_content::Resolver::new(config))),
        ..avatar_options(&base)
    };
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Respawn",
        "game.Players.PlayerAdded:Connect(function(p) task.wait(1) p:LoadCharacterAsync() end)",
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    let mut expected: Vec<String> = R15_JOINTS
        .iter()
        .map(|(name, from, to, _)| format!("{name} in {to}: {from} to {to}"))
        .collect();
    expected.sort();
    for life in ["first spawn", "respawn"] {
        session.run_for(0.75);
        for player in ["A", "B"] {
            let (joints, standing) = joints_and_offsets(session.server(), player);
            assert_eq!(joints, expected, "{life}: server's {player}");
            for client in 0..2 {
                let (joints, offsets) = joints_and_offsets(session.client(client).unwrap(), player);
                assert_eq!(joints, expected, "{life}: client {client}'s {player}");
                assert_eq!(offsets.len(), standing.len());
                for ((name, at), (_, expected)) in offsets.iter().zip(&standing) {
                    assert!(
                        at.distance(*expected) < 0.5,
                        "{life}: client {client}'s {player} {name} at {at}, server has {expected}"
                    );
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_spawn_hears_its_appearance_before_its_character_is_parented() {
    let setup = r#"
        local Players = game:GetService("Players")
        Players.CharacterAutoLoads = false
        Players.PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                c.Head:GetPropertyChangedSignal("CanCollide"):Connect(function()
                    print("head")
                end)
            end)
            p.CharacterAppearanceLoaded:Connect(function(c)
                print("loaded", c.Parent == nil)
            end)
            p:LoadCharacter()
            p.CanLoadCharacterAppearance = false
            print("without appearance")
            p:LoadCharacter()
            print(p.Character.Parent == workspace)
        end)
    "#;
    let session = session_with(setup, &["A"], 0.5, &Options::default());
    assert_eq!(
        lines(session.server()),
        ["loaded true", "without appearance", "true"]
    );
}
