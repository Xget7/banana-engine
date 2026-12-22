use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use rook_content::resolver::cache::Cache;
use rook_content::{Config, ContentRef, FailureKind, Loader, ProviderKind, Resolver, Want};
use rook_platform::endpoints::Endpoints;

use super::assets::model_file;
use super::web::host;
use crate::tests::*;

const NOTHING_LISTENS: &str = "http://127.0.0.1:1";
const MODULE: &str = "return { name = 'kit' }";
const TRIANGLE: &str =
    "version 1.00\n1\n[2,0,0][0,1,0][0,0,0][0,2,0][0,1,0][0,0,0][0,0,2][0,1,0][0,0,0]\n";

#[derive(Clone, Copy, PartialEq)]
enum Link {
    Off,
    Down,
}

struct Warm {
    dir: PathBuf,
    base: String,
    requests: Receiver<String>,
}

fn delivery(base: &str, path: &str) -> (u16, Vec<u8>) {
    let refusal = |code: u16, message: &str| {
        let body = format!(r#"{{"errors":[{{"code":{code},"message":"{message}"}}]}}"#);
        (200, body.into_bytes())
    };
    if let Some(id) = path.strip_prefix("/v2/assetId/") {
        return match id {
            "403" => refusal(409, "User is not authorized to access Asset."),
            "404" => refusal(404, "Request asset was not found"),
            _ => (200, format!(r#"{{"location":"{base}/cdn/{id}"}}"#).into()),
        };
    }
    match path {
        "/cdn/100" => (
            200,
            model_file(&[
                ("ModuleScript", "MainModule", MODULE),
                ("Part", "Extra", ""),
            ]),
        ),
        "/cdn/101" => (200, model_file(&[("Part", "Brick", "")])),
        "/cdn/200" => (200, PNG.to_vec()),
        "/cdn/201" => (200, TRIANGLE.into()),
        _ => (404, b"{}".to_vec()),
    }
}

impl Warm {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join("rook-engine-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (base, requests) = host(delivery);
        let warm = Self {
            dir,
            base,
            requests,
        };
        assert_eq!(warm.server(&warm.online()), SERVER_SAID);
        assert_eq!(warm.client(&warm.online()), CLIENT_SAID);
        assert!(warm.asked() > 0);
        warm
    }

    fn resolver(&self, network: bool, base: &str) -> Arc<Resolver> {
        let mut config = Config::empty();
        config.order = vec![ProviderKind::Delivery];
        config.cache_dir = Some(self.dir.join("cache"));
        config.network = network;
        config.endpoints = Endpoints::new(Some("off"), [("assetdelivery", base)]);
        Arc::new(Resolver::new(config))
    }

    fn online(&self) -> Arc<Resolver> {
        self.resolver(true, &self.base)
    }

    fn offline(&self, link: Link) -> Arc<Resolver> {
        match link {
            Link::Off => self.resolver(false, &self.base),
            Link::Down => self.resolver(true, NOTHING_LISTENS),
        }
    }

    fn server(&self, content: &Arc<Resolver>) -> Vec<String> {
        let mut server = Server::new(&with(content)).unwrap();
        server.run_extra_script(SERVER).unwrap();
        step_until(&mut server, |out| out.iter().any(|l| l == "done"))
    }

    fn client(&self, content: &Arc<Resolver>) -> Vec<String> {
        let mut client = DataModel::new_client(&with(content)).unwrap();
        client.run_extra_script(CLIENT).unwrap();
        step_until(&mut client, |out| out.iter().any(|l| l == "done"))
    }

    fn asked(&self) -> usize {
        self.requests.try_iter().count()
    }

    fn blob(&self, id: u64) -> PathBuf {
        let cache = Cache::open(self.dir.join("cache")).unwrap();
        let line = std::fs::read_to_string(self.dir.join(format!("cache/refs/asset-{id}")));
        let hash = line.unwrap().split(' ').nth(1).unwrap().to_owned();
        cache.dir().join("blobs").join(&hash[..2]).join(hash)
    }
}

impl Drop for Warm {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn with(content: &Arc<Resolver>) -> Options {
    Options {
        content: Some(content.clone()),
        ..Options::default()
    }
}

const SERVER: &str = r#"
    local Insert = game:GetService("InsertService")
    local function load(id)
        local ok, got = pcall(Insert.LoadAsset, Insert, id)
        return ok and got:GetChildren()[1].Name or got
    end
    print(load(101))
    print(select(2, pcall(function() return require(100).name end)))
    print(load(403))
    print(load(404))
    print(select(2, pcall(require, 404)))
    print("done")
"#;

const SERVER_SAID: [&str; 6] = [
    "Brick",
    "kit",
    "User is not authorized to access Asset.",
    "Request asset was not found",
    "Downloading asset failed for asset id 404.  Is the asset id correct and is the asset type \"Model\"?",
    "done",
];

const CLIENT: &str = r#"
    local Content = game:GetService("ContentProvider")
    local model = Instance.new("Model")
    for _, id in { 200, 201, 403, 404 } do
        Instance.new("Decal", model).Texture = "rbxassetid://" .. id
        Instance.new("SpecialMesh", Instance.new("Part", model)).MeshId = "rbxassetid://" .. id
    end
    local results = {}
    Content:PreloadAsync({ model }, function(id, status)
        table.insert(results, id:match("%d+") .. " " .. status.Name)
    end)
    table.sort(results)
    for _, line in results do print(line) end
    print("done")
"#;

const CLIENT_SAID: [&str; 9] = [
    "200 Failure",
    "200 Success",
    "201 Failure",
    "201 Success",
    "403 Failure",
    "403 Failure",
    "404 Failure",
    "404 Failure",
    "done",
];

#[test]
fn a_warm_cache_answers_as_the_network_did() {
    let warm = Warm::new("offline-warm");
    for link in [Link::Off, Link::Down] {
        assert_eq!(warm.server(&warm.offline(link)), SERVER_SAID);
        assert_eq!(warm.client(&warm.offline(link)), CLIENT_SAID);
    }
    assert_eq!(warm.asked(), 0);
}

#[test]
fn a_cold_cache_fails_every_asset_and_asks_nobody() {
    let warm = Warm::new("offline-cold");
    std::fs::remove_dir_all(warm.dir.join("cache")).unwrap();
    for link in [Link::Off, Link::Down] {
        let not_found = "Request asset was not found";
        let not_downloaded = |id: u32| SERVER_SAID[4].replace("404", &id.to_string());
        assert_eq!(
            warm.server(&warm.offline(link)),
            [
                not_found,
                &not_downloaded(100),
                not_found,
                not_found,
                &not_downloaded(404),
                "done"
            ]
        );
    }
    assert_eq!(warm.asked(), 0);
}

#[test]
fn a_damaged_file_fails_alone_and_comes_back_with_the_network() {
    let warm = Warm::new("offline-damaged");
    let blob = warm.blob(101);
    let mut bytes = std::fs::read(&blob).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    std::fs::write(&blob, bytes).unwrap();

    let mut said: Vec<&str> = SERVER_SAID.to_vec();
    said[0] = "Request asset was not found";
    assert_eq!(warm.server(&warm.offline(Link::Off)), said);
    assert_eq!(warm.client(&warm.offline(Link::Off)), CLIENT_SAID);
    assert_eq!(warm.asked(), 0);

    assert_eq!(warm.server(&warm.online()), SERVER_SAID);
    assert_eq!(warm.asked(), 2);
    assert_eq!(warm.server(&warm.offline(Link::Off)), SERVER_SAID);
}

#[test]
fn each_failure_says_what_became_of_the_asset() {
    let warm = Warm::new("offline-reasons");
    std::fs::write(warm.blob(101), b"cut").unwrap();
    let content = warm.offline(Link::Off);
    let why = |id| {
        let reference = ContentRef::Asset { id, version: None };
        content.resolve(&reference).unwrap_err()
    };
    assert_eq!(why(403).kind, FailureKind::Forbidden);
    assert_eq!(why(404).kind, FailureKind::NotFound);
    assert_eq!(why(405).kind, FailureKind::Offline);
    assert_eq!(why(101).kind, FailureKind::Offline);
    assert_ne!(why(405).message, why(101).message);
}

#[test]
fn sessions_share_a_warm_cache_and_nothing_else() {
    let warm = Warm::new("offline-shared");
    let content = warm.offline(Link::Off);
    let mut servers: Vec<Server> = (0..2)
        .map(|_| Server::new(&with(&content)).unwrap())
        .collect();
    for (i, server) in servers.iter_mut().enumerate() {
        let source = format!(
            r#"
            local kit = require(100)
            print(kit.owner, kit.name)
            kit.owner = {i}
            local model = game:GetService("InsertService"):LoadAsset(101)
            model.Name = "Model{i}"
            model.Parent = workspace
            task.wait(0.1)
            print(#workspace:QueryDescendants("Part"), workspace:FindFirstChild("Model{}"))
            print("done")
            "#,
            1 - i
        );
        server.run_extra_script(&source).unwrap();
    }
    for server in &mut servers {
        let said = step_until(server, |out| out.iter().any(|l| l == "done"));
        assert_eq!(said, ["nil kit", "1 nil", "done"]);
    }
    assert_eq!(warm.asked(), 0);
}

#[test]
fn a_part_whose_mesh_is_gone_still_stands_as_its_box() {
    let warm = Warm::new("offline-box");
    let mut server = Server::new(&with(&warm.offline(Link::Off))).unwrap();
    let workspace = service(&server, "Workspace");
    for (i, id) in [201, 403, 404, 405].into_iter().enumerate() {
        let floor = add_under(&server, workspace, "Folder", "Group", "");
        let mut w = server.runtime().world_mut();
        let mesh = w.dom.create_by_name("MeshPart").unwrap();
        let url = rook_types::Content::from_uri(format!("rbxassetid://{id}"));
        let at = rook_types::CFrame::from_position(glam::Vec3::new(40.0 * i as f32, 10.0, 0.0));
        for (name, value) in [
            ("MeshContent", Value::Content(url)),
            (
                "Size",
                Value::Vector3(rook_types::Vector3::new(10.0, 2.0, 10.0)),
            ),
            ("CFrame", Value::CFrame(at)),
            ("Anchored", Value::Bool(true)),
        ] {
            w.dom.set_property_by_name(mesh, name, value).unwrap();
        }
        w.dom.set_parent(mesh, Some(floor)).unwrap();
    }
    server
        .run_extra_script(
            r#"
            local dropped = {}
            for i = 0, 3 do
                local part = Instance.new("Part")
                part.Size = Vector3.one
                part.Position = Vector3.new(40 * i + 3, 13, 3)
                part.Parent = workspace
                table.insert(dropped, part)
            end
            task.wait(2)
            for _, part in dropped do print(math.round(part.Position.Y * 10) / 10) end
            print("done")
            "#,
        )
        .unwrap();
    server.run_for(2.5);
    assert_eq!(lines(&server), ["11.5", "11.5", "11.5", "11.5", "done"]);
}

#[test]
fn an_image_over_the_limit_is_refused_and_not_kept() {
    const LIMIT: usize = 16 << 20;
    let (base, requests) = host(|base, path| match path {
        "/large" => (200, vec![7; LIMIT + 1]),
        "/largest" => (200, vec![7; LIMIT]),
        _ => {
            let image = if requested(path) { "largest" } else { "large" };
            let body = format!(
                r#"{{"data":[{{"requestId":"0","state":"Completed","imageUrl":"{base}/{image}"}}]}}"#
            );
            (200, body.into_bytes())
        }
    });
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("offline-large-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ask = |domain: &str, id: u32| {
        let mut config = Config::empty();
        config.order = vec![ProviderKind::Delivery];
        config.cache_dir = Some(dir.clone());
        config.network = true;
        config.endpoints = Endpoints::new(Some("off"), [("thumbnails", domain)]);
        let icon = format!("rbxthumb://type=GroupIcon&id={id}&w=150&h=150");
        Resolver::new(config).resolve(&ContentRef::parse(&icon).unwrap())
    };
    let refused = ask(&base, 9).map(|f| f.bytes.len()).unwrap_err();
    assert_eq!(refused.kind, FailureKind::Invalid);
    assert_eq!(Cache::open(&dir).unwrap().stats(), (0, 0, 1));
    let whole = ask(&format!("{base}/whole"), 10).unwrap();
    assert_eq!(whole.bytes.len(), LIMIT);
    drop(requests);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn requested(path: &str) -> bool {
    path.starts_with("/whole")
}

#[test]
fn a_warm_cache_loads_a_place_within_its_budget() {
    const FILES: u64 = 500;
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("offline-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Cache::open(&dir).unwrap();
    for id in 0..FILES {
        let bytes: Vec<u8> = (0..100_000u64).map(|i| (i * 31 + id) as u8).collect();
        cache.put(&format!("asset-{id}"), &bytes, "u").unwrap();
    }
    let mut config = Config::empty();
    config.cache_dir = Some(dir.clone());
    config.network = true;
    config.endpoints = Endpoints::new(Some("off"), [("assetdelivery", NOTHING_LISTENS)]);
    let mut loader = Loader::new(Arc::new(Resolver::new(config)));
    let started = Instant::now();
    for id in 0..FILES {
        loader.request_as(ContentRef::Asset { id, version: None }, Want::Bytes);
    }
    let loaded = loader.wait_all();
    let took = started.elapsed();
    println!("{FILES} files of 100 kB in {took:?}");
    assert_eq!(loaded.len() as u64, FILES);
    assert!(loaded.iter().all(|(_, outcome)| outcome.is_ok()));
    assert!(took < Duration::from_secs(1), "{took:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
