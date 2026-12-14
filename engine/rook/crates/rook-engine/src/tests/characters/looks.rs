//! Characters wearing their players' avatars: the first spawn waiting on
//! the avatar's answer, and never for good, and the assets the avatar
//! wears coming through the content loader and going on
//! (docs/behavior/characters/looks.md).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use rook_platform::endpoints::Endpoints;

use crate::session::host::ServerHost;
use crate::tests::content::assets::asset_options_with;
use crate::tests::*;

/// An R6 avatar painted Bright red (BrickColor 21) all over.
const RED_R6: &str = r#"{"playerAvatarType":"R6","bodyColors":{"headColorId":21,"torsoColorId":21,"leftArmColorId":21,"rightArmColorId":21,"leftLegColorId":21,"rightLegColorId":21},"scales":{},"assets":[]}"#;

/// A web server on a free local port answering every request with `body`
/// after `delay` of real time.
fn answer_after(delay: Duration, body: &'static str) -> String {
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
fn model_of(build: impl FnOnce(&mut rook_dom::Dom) -> InstanceId) -> Vec<u8> {
    let mut dom = rook_dom::Dom::new();
    let root = build(&mut dom);
    let weak = rook_formats::from_dom(&dom, &[root]);
    rook_formats::save(&weak, rook_formats::Format::Binary).unwrap()
}

fn child(dom: &mut rook_dom::Dom, parent: InstanceId, class: &str, name: &str) -> InstanceId {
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
fn dressed_assets() -> Vec<(u64, Vec<u8>)> {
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
