use rook_platform::endpoints::Endpoints;

use super::looks::{answer_after, child, dressed_assets, model_of};
use super::players::r15_options;
use crate::tests::*;

const WEARING_R15: &str = r#"{"playerAvatarType":"R15","bodyColors":{},"scales":{},"assets":[
    {"id":9001,"assetType":{"id":8,"name":"Hat"}},
    {"id":9002,"assetType":{"id":11,"name":"Shirt"}}]}"#;

const HELPERS: &str = r#"
    local Players = game:GetService("Players")
    local function worn(c)
        local names = {}
        for _, i in c:GetChildren() do
            if i:IsA("Accessory") or i:IsA("Clothing") then table.insert(names, i.Name) end
        end
        table.sort(names)
        return table.concat(names, ",")
    end
    local function loaded(p)
        repeat task.wait() until p.Character and p.Character.Parent and p:HasAppearanceLoaded()
        return p.Character
    end
"#;

fn accessory(name: &str) -> Vec<u8> {
    model_of(|dom| {
        let accessory = dom.create_by_name("Accessory").unwrap();
        dom.set_name(accessory, name.into()).unwrap();
        let handle = child(dom, accessory, "Part", "Handle");
        child(dom, handle, "Sound", "Hum");
        child(dom, handle, "ParticleEmitter", "Glow");
        accessory
    })
}

fn shirt(name: &str) -> Vec<u8> {
    model_of(|dom| {
        let shirt = dom.create_by_name("Shirt").unwrap();
        dom.set_name(shirt, name.into()).unwrap();
        shirt
    })
}

fn rules_session(name: &str, server_source: &str, client_source: Option<&str>) -> Session {
    let base = answer_after(Duration::ZERO, WEARING_R15);
    let (rig, install) = r15_options(name);
    let mut assets = dressed_assets();
    assets.push((9011, accessory("NewHat")));
    assets.push((9012, shirt("NewShirt")));
    assets.push((9013, accessory("Coat")));
    let cache = rook_content::resolver::cache::Cache::open(&install).unwrap();
    for (id, bytes) in assets {
        cache
            .put(&format!("asset-{id}"), &bytes, &format!("test://{id}"))
            .unwrap();
    }
    let mut config = rook_content::Config::empty();
    config.install = rook_content::resolver::install::Install::at(
        &install,
        rook_content::resolver::install::InstallKind::Custom,
    );
    config.order = vec![
        rook_content::ProviderKind::Install,
        rook_content::ProviderKind::Delivery,
    ];
    config.cache_dir = Some(install);
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        wait_for_sounds: false,
        content: Some(Arc::new(rook_content::Resolver::new(config))),
        ..rig
    };
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Rules",
        &format!("{HELPERS}{server_source}"),
    );
    if let Some(source) = client_source {
        add_local_script(&server, "RulesClient", &format!("{HELPERS}{source}"));
    }
    server.start();
    let mut session = Session::new(server, options);
    session.join("A", 1).unwrap();
    session
}

#[test]
fn spawn_rules_override_worn_assets_for_one_spawn() {
    let mut session = rules_session(
        "avatar-rules-spawn",
        r#"
        local p = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        print("own", worn(loaded(p)))
        p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {
            AvatarAccessoryRules = {HeadAccessoryOverride = 9011, EnableSound = false},
            AvatarClothingRules = {ClassicShirtOverride = 0, JacketAccessoryOverride = 9013},
        }})
        local c = loaded(p)
        print("rules", worn(c), c.NewHat.AccessoryType.Name, c.Coat.AccessoryType.Name)
        print("stripped", c.NewHat.Handle:FindFirstChild("Hum"), c.Coat.Handle:FindFirstChild("Hum"),
            c.NewHat.Handle:FindFirstChild("Glow") ~= nil)
        Players.RespawnTime = 0.2
        c.Humanoid.Health = 0
        repeat task.wait() until p.Character ~= c
        print("respawn", worn(loaded(p)))
        p:LoadCharacterWithAvatarRulesAsync({AvatarRules = {
            AvatarAccessoryRules = {HeadAccessoryOverride = 9999},
        }})
        print("missing", worn(loaded(p)))
        "#,
        None,
    );
    session.run_for(2.0);
    let log = lines(session.server());
    let printed: Vec<&str> = log
        .iter()
        .map(String::as_str)
        .filter(|l| !l.contains("9999"))
        .collect();
    assert_eq!(
        printed,
        [
            "own Shirt,TestHat",
            "rules Coat,NewHat Hat Jacket",
            "stripped nil nil true",
            "respawn Shirt,TestHat",
            "missing Shirt",
        ],
        "{log:?}"
    );
    assert_eq!(log.iter().filter(|l| l.contains("9999")).count(), 1);
}

#[test]
fn applied_rules_fetch_overrides_then_reach_two_clients() {
    let mut session = rules_session(
        "avatar-rules-apply",
        r#"
        repeat task.wait() until #Players:GetPlayers() == 2
        local a, b = Players:WaitForChild("A"), Players:WaitForChild("B")
        local c = loaded(a)
        loaded(b)
        local h = c.Humanoid
        h:ApplyAvatarRulesAsync({AvatarRules = {
            AvatarAccessoryRules = {HeadAccessoryOverride = 9011, EnableVFX = false},
            AvatarClothingRules = {ClassicShirtOverride = 9012},
            AvatarCollisionRules = {CollisionMode = "SingleCollider", TouchAndQueryDetectionMode = "UseCollider"},
        }})
        local hat, box = c:FindFirstChild("NewHat"), c.CollisionPart
        print("applied", worn(c), hat.Handle:FindFirstChild("Glow"), hat.Handle:FindFirstChild("Hum") ~= nil)
        print("covered", hat.Handle.CanTouch, hat.Handle.CanQuery, box.CanTouch, box.CanCollide)
        h:ApplyAvatarRulesAsync({AvatarRules = {AvatarAccessoryRules = {HeadAccessoryOverride = 9011}}})
        print("same", c.NewHat == hat, hat.Handle.CanTouch, c:FindFirstChild("CollisionPart"))
        print("other", worn(b.Character))
        task.wait(0.3)
        task.spawn(function()
            h:ApplyAvatarRulesAsync({AvatarRules = {AvatarAccessoryRules = {HeadAccessoryOverride = 9001}}})
            print("resumed", c.Parent)
        end)
        c:Destroy()
        "#,
        Some(
            r#"
            local a = Players:WaitForChild("A")
            repeat task.wait() until a.Character and a.Character:FindFirstChild("NewHat")
                and a.Character:FindFirstChild("NewShirt")
            print(Players.LocalPlayer.Name, "sees", worn(a.Character))
            local ok = pcall(function()
                a.Character.Humanoid:ApplyAvatarRulesAsync({AvatarRules = {AvatarAccessoryRules = {HeadAccessoryOverride = 0}}})
            end)
            print(ok, worn(a.Character))
            "#,
        ),
    );
    let b = session.join("B", 2).unwrap();
    session.run_for(2.0);
    assert_eq!(
        lines(session.server()),
        [
            "applied NewHat,NewShirt nil true",
            "covered false false true true",
            "same true false nil",
            "other Shirt,TestHat",
            "resumed nil",
        ]
    );
    assert_eq!(
        lines(session.client(0).unwrap()),
        ["A sees NewHat,NewShirt", "false NewHat,NewShirt"]
    );
    assert_eq!(
        lines(session.client(b).unwrap()),
        ["B sees NewHat,NewShirt", "false NewHat,NewShirt"]
    );
}
