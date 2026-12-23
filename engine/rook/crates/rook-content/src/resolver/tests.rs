use super::*;
use crate::resolver::install::InstallKind;
use rook_platform::endpoints::Endpoints;

fn resolver_with_install(name: &str) -> (Resolver, PathBuf) {
    let dir = crate::tests::temp_dir(name);
    std::fs::create_dir_all(dir.join("content/Textures")).unwrap();
    std::fs::write(dir.join("content/Textures/Face.png"), b"face").unwrap();
    let mut config = Config::empty();
    config.install = Install::at(&dir, InstallKind::Custom);
    config.cache_dir = Some(dir.join("cache"));
    (Resolver::new(config), dir)
}

#[test]
fn files_come_from_the_install_ignoring_case() {
    let (resolver, _dir) = resolver_with_install("resolve-install");
    let face = resolver
        .resolve(&ContentRef::parse("rbxasset://textures/face.png").unwrap())
        .unwrap();
    assert_eq!(&*face.bytes, b"face");
    assert_eq!(face.source.kind, SourceKind::Install);
    let missing = resolver
        .resolve(&ContentRef::parse("rbxasset://textures/none.png").unwrap())
        .unwrap_err();
    assert_eq!(missing.kind, FailureKind::NotFound);
    assert!(
        resolver
            .resolve(&ContentRef::File("../secret".into()))
            .is_err()
    );
}

#[test]
fn folders_come_first_when_ordered_first() {
    let (_, dir) = resolver_with_install("resolve-folders");
    std::fs::create_dir_all(dir.join("override/textures")).unwrap();
    std::fs::write(dir.join("override/textures/face.png"), b"mine").unwrap();
    let mut config = Config::empty();
    config.install = Install::at(&dir, InstallKind::Custom);
    config.folders = vec![dir.join("override")];
    let face = ContentRef::File("textures/face.png".into());
    let resolver = Resolver::new(config.clone());
    assert_eq!(&*resolver.resolve(&face).unwrap().bytes, b"face");
    config.order = vec![ProviderKind::Folders, ProviderKind::Install];
    let resolver = Resolver::new(config);
    let found = resolver.resolve(&face).unwrap();
    assert_eq!(&*found.bytes, b"mine");
    assert_eq!(found.source.kind, SourceKind::Folder);
}

/// A resolver with these files in its overrides folder, and no network.
fn resolver_with_overrides(name: &str, files: &[&str]) -> Resolver {
    let dir = crate::tests::temp_dir(name).join("overrides");
    std::fs::create_dir_all(&dir).unwrap();
    for file in files {
        std::fs::write(dir.join(file), file.as_bytes()).unwrap();
    }
    let mut config = Config::empty();
    config.overrides_dir = Some(dir);
    Resolver::new(config)
}

#[test]
fn an_override_answers_its_asset_id_at_any_version() {
    let resolver = resolver_with_overrides("override-answers", &["5.ogg"]);
    for reference in [
        "rbxassetid://5",
        "rbxassetid://5&version=2",
        "http://www.roblox.com/asset/?id=5",
    ] {
        let found = resolver
            .resolve(&ContentRef::parse(reference).unwrap())
            .unwrap();
        assert_eq!(&*found.bytes, b"5.ogg", "{reference}");
        assert_eq!(found.source.kind, SourceKind::Override);
    }
}

#[test]
fn an_override_beats_a_refusal_the_cache_remembers() {
    let dir = crate::tests::temp_dir("override-refused");
    let key = ContentRef::Asset {
        id: 5,
        version: None,
    };
    let cache = Cache::open(dir.join("cache")).unwrap();
    cache
        .put_failure(
            &key.cache_key().unwrap(),
            &Failure::new(FailureKind::Forbidden, "private"),
        )
        .unwrap();
    std::fs::create_dir_all(dir.join("overrides")).unwrap();
    std::fs::write(dir.join("overrides/5.ogg"), b"mine").unwrap();
    let mut config = Config::empty();
    config.cache_dir = Some(dir.join("cache"));
    config.overrides_dir = Some(dir.join("overrides"));
    assert_eq!(
        &*Resolver::new(config).resolve(&key).unwrap().bytes,
        b"mine"
    );
}

#[test]
fn other_ids_and_names_are_not_overrides() {
    let resolver = resolver_with_overrides("override-others", &["5.ogg", "notes.txt", "5x.ogg"]);
    let other = ContentRef::Asset {
        id: 6,
        version: None,
    };
    assert_eq!(
        resolver.resolve(&other).unwrap_err().kind,
        FailureKind::Offline
    );
    assert_eq!(resolver.overrides.len(), 1);
}

#[test]
fn two_files_for_one_id_give_the_first_by_name() {
    let resolver = resolver_with_overrides("override-twice", &["5.wav", "5.mp3"]);
    let found = resolver
        .resolve(&ContentRef::Asset {
            id: 5,
            version: None,
        })
        .unwrap();
    assert_eq!(&*found.bytes, b"5.mp3");
}

#[test]
fn overrides_left_out_of_the_order_are_not_read() {
    let dir = crate::tests::temp_dir("override-off").join("overrides");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("5.ogg"), b"mine").unwrap();
    let mut config = Config::empty();
    config.order = vec![ProviderKind::Delivery];
    config.overrides_dir = Some(dir);
    assert!(Resolver::new(config).overrides.is_empty());
}

#[test]
fn the_overrides_folder_is_made_for_the_user() {
    let dir = crate::tests::temp_dir("override-made").join("overrides");
    let mut config = Config::empty();
    config.overrides_dir = Some(dir.clone());
    Resolver::new(config);
    assert!(dir.is_dir());
}

#[test]
fn assets_come_from_the_cache_offline() {
    let (resolver, _dir) = resolver_with_install("resolve-cache");
    let asset = ContentRef::Asset {
        id: 5,
        version: None,
    };
    let offline = resolver.resolve(&asset).unwrap_err();
    assert_eq!(offline.kind, FailureKind::Offline);
    resolver
        .cache()
        .unwrap()
        .put("asset-6", b"cached", "https://cdn/x")
        .unwrap();
    let hit = resolver
        .resolve(&ContentRef::Asset {
            id: 6,
            version: None,
        })
        .unwrap();
    assert_eq!(&*hit.bytes, b"cached");
    assert_eq!(hit.source.kind, SourceKind::Cache);
    // A legacy fonts path stands for its asset.
    resolver
        .cache()
        .unwrap()
        .put("asset-12221462", b"head", "u")
        .unwrap();
    let head = resolver
        .resolve(&ContentRef::parse("rbxasset://fonts/head.mesh").unwrap())
        .unwrap();
    assert_eq!(&*head.bytes, b"head");
}

/// A stored thumbnail answers for a day; after that the service is asked
/// again, and the stored one answers only when the service can't be
/// reached.
#[test]
fn stored_thumbnails_answer_while_fresh_or_the_service_is_down() {
    let dir = crate::tests::temp_dir("thumbnail-cache");
    let thumb = ContentRef::parse("rbxthumb://type=AvatarHeadShot&id=156&w=48&h=48").unwrap();
    let key = thumb.cache_key().unwrap();
    let cache = Cache::open(dir.join("cache")).unwrap();
    cache.put(&key, b"headshot", "https://cdn/h").unwrap();
    let resolver = |network: bool, endpoints: Endpoints| {
        let mut config = Config::empty();
        config.cache_dir = Some(dir.join("cache"));
        config.network = network;
        config.endpoints = endpoints;
        Resolver::new(config)
    };
    // Nothing listens on port 1: the service can't be reached.
    let down = || Endpoints::new(Some("off"), [("thumbnails", "http://127.0.0.1:1")]);
    let fresh = resolver(true, down()).resolve(&thumb).unwrap();
    assert_eq!(&*fresh.bytes, b"headshot");
    assert_eq!(fresh.source.kind, SourceKind::Cache);

    // Stored two days ago.
    let refs = dir.join("cache/refs").join(&key);
    let line = std::fs::read_to_string(&refs).unwrap();
    let mut parts: Vec<&str> = line.trim_end().splitn(5, ' ').collect();
    let old = (std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400))
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    parts[3] = &old;
    std::fs::write(&refs, format!("{}\n", parts.join(" "))).unwrap();
    let stale = resolver(true, down()).resolve(&thumb).unwrap();
    assert_eq!(&*stale.bytes, b"headshot");
    // With the service off, the stored one is all there is.
    let off = resolver(false, Endpoints::offline())
        .resolve(&thumb)
        .unwrap();
    assert_eq!(&*off.bytes, b"headshot");

    let unknown = ContentRef::parse("rbxthumb://type=Asset&id=7&w=150&h=150").unwrap();
    assert_eq!(
        resolver(false, Endpoints::offline())
            .resolve(&unknown)
            .unwrap_err()
            .kind,
        FailureKind::Offline
    );
}

#[test]
fn legacy_sounds_use_installed_replacements_only_when_missing() {
    let (resolver, dir) = resolver_with_install("legacy-sound-files");
    let sounds = dir.join("content/sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::write(sounds.join("oof.ogg"), b"oof").unwrap();
    std::fs::write(sounds.join("action_falling.ogg"), b"fall").unwrap();
    let load =
        |name: &str| resolver.resolve_as(&ContentRef::File(format!("sounds/{name}")), Want::Audio);
    assert_eq!(&*load("UUHHH.mp3").unwrap().bytes, b"oof");
    assert_eq!(&*load("action_falling.mp3").unwrap().bytes, b"fall");
    assert_eq!(load("other.mp3").unwrap_err().kind, FailureKind::NotFound);
    std::fs::write(sounds.join("uuhhh.mp3"), b"original").unwrap();
    assert_eq!(&*load("uuhhh.mp3").unwrap().bytes, b"original");
}

#[test]
fn ouch_plays_as_studio_plays_it() {
    let (resolver, dir) = resolver_with_install("ouch-sound");
    let sounds = dir.join("content/sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::write(sounds.join("ouch.ogg"), b"ouch").unwrap();
    let load = |want| resolver.resolve_as(&ContentRef::File("sounds/OUCH.ogg".into()), want);
    assert_eq!(&*load(Want::Audio).unwrap().bytes, b"ouch");
    std::fs::write(sounds.join("oof.ogg"), b"oof").unwrap();
    assert_eq!(&*load(Want::Audio).unwrap().bytes, b"oof");
    assert_eq!(&*load(Want::Bytes).unwrap().bytes, b"ouch");
}

#[test]
fn texture_resolves_the_single_decal_image_without_following_a_chain() {
    let (resolver, _dir) = resolver_with_install("decal-image");
    let cache = resolver.cache().unwrap();
    let decal = |id| {
        format!(
            r#"<roblox version="4"><Item class="Decal" referent="RBX1"><Properties><Content name="Texture"><url>http://www.roblox.com/asset/?id={id}</url></Content></Properties></Item></roblox>"#
        )
    };
    let asset = |id| ContentRef::Asset { id, version: None };
    cache.put("asset-8", b"pixels", "u").unwrap();
    cache.put("asset-7", decal(8).as_bytes(), "u").unwrap();
    cache.put("asset-6", decal(7).as_bytes(), "u").unwrap();
    let hit = resolver.resolve_as(&asset(7), Want::Texture(0)).unwrap();
    assert_eq!(&*hit.bytes, b"pixels");
    assert_eq!(
        &*resolver.resolve(&asset(7)).unwrap().bytes,
        decal(8).as_bytes()
    );
    assert_eq!(
        &*resolver.resolve_as(&asset(6), Want::Image).unwrap().bytes,
        decal(8).as_bytes()
    );
}

#[test]
fn decal_resolution_never_interprets_nested_models_or_local_paths_as_image_assets() {
    let (resolver, _dir) = resolver_with_install("decal-invalid");
    let cache = resolver.cache().unwrap();
    let prefix = r#"<roblox version="4"><Item class="Decal" referent="RBX0"><Properties><Content name="Texture"><url>"#;
    let suffix = "</url></Content></Properties>";
    for (index, (url, children)) in [
        ("rbxasset://textures/face.png", ""),
        (
            "rbxassetid://8",
            r#"<Item class="Part" referent="RBX1"><Properties/></Item>"#,
        ),
        ("rbxassetid://42", ""),
        ("", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let wrapper = format!("{prefix}{url}{suffix}{children}</Item></roblox>");
        let id = if index == 2 { 42 } else { 90 + index as u64 };
        cache
            .put(&format!("asset-{id}"), wrapper.as_bytes(), "u")
            .unwrap();
        let asset = ContentRef::Asset { id, version: None };
        assert_eq!(
            &*resolver.resolve_as(&asset, Want::Texture(0)).unwrap().bytes,
            wrapper.as_bytes()
        );
    }
}

fn asset(id: u64) -> ContentRef {
    ContentRef::Asset { id, version: None }
}

fn cached_only(dir: &Path, network: bool, max: Option<u64>) -> Resolver {
    let mut config = Config::empty();
    config.cache_dir = Some(dir.join("cache"));
    config.cache_max = max;
    config.network = network;
    config.endpoints = Endpoints::new(Some("off"), [("assetdelivery", "http://127.0.0.1:1")]);
    Resolver::new(config)
}

fn age_reference(cache: &Cache, key: &str, field: usize, days: u64) {
    let path = cache.dir().join("refs").join(key);
    let line = std::fs::read_to_string(&path).unwrap();
    let mut parts: Vec<String> = line.trim_end().split(' ').map(str::to_owned).collect();
    let stored: u64 = parts[field].parse().unwrap();
    parts[field] = (stored - days * 86_400).to_string();
    std::fs::write(&path, format!("{}\n", parts.join(" "))).unwrap();
}

#[test]
fn a_refusal_is_still_known_without_a_network_days_later() {
    let dir = crate::tests::temp_dir("old-refusals");
    let cache = Cache::open(dir.join("cache")).unwrap();
    for (id, kind, message) in [
        (1, FailureKind::Forbidden, "not yours"),
        (2, FailureKind::NotFound, "no such asset"),
    ] {
        let key = format!("asset-{id}");
        cache
            .put_failure(&key, &Failure::new(kind, message))
            .unwrap();
        age_reference(&cache, &key, 2, 3);
    }
    cache.trim(u64::MAX);
    let offline = cached_only(&dir, false, None);
    let refused = offline.resolve(&asset(1)).unwrap_err();
    assert_eq!(refused, Failure::new(FailureKind::Forbidden, "not yours"));
    let missing = offline.resolve(&asset(2)).unwrap_err();
    assert_eq!(missing.kind, FailureKind::NotFound);
    assert_eq!(
        offline.resolve(&asset(3)).unwrap_err().kind,
        FailureKind::Offline
    );
    let online = cached_only(&dir, true, None);
    assert_eq!(
        online.resolve(&asset(1)).unwrap_err().kind,
        FailureKind::Network
    );
}

#[test]
fn a_cache_is_not_trimmed_while_nothing_can_be_fetched_again() {
    let dir = crate::tests::temp_dir("offline-trim");
    let cache = Cache::open(dir.join("cache")).unwrap();
    for id in 1..=3u8 {
        cache.put(&format!("asset-{id}"), &[id; 100], "u").unwrap();
    }
    let offline = cached_only(&dir, false, Some(150));
    std::thread::sleep(std::time::Duration::from_millis(300));
    for id in 1..=3 {
        assert!(offline.resolve(&asset(id)).is_ok(), "asset {id}");
    }
    let _online = cached_only(&dir, true, Some(150));
    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while cache.stats().1 > 150 && std::time::Instant::now() < give_up {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(cache.stats().1, 100);
}

#[test]
fn a_damaged_file_is_told_from_one_never_cached() {
    let dir = crate::tests::temp_dir("damaged");
    let cache = Cache::open(dir.join("cache")).unwrap();
    let cut = cache.put("asset-1", b"a whole file", "u").unwrap();
    std::fs::write(&cut, b"a whole").unwrap();
    let changed = cache.put("asset-2", b"another file", "u").unwrap();
    std::fs::write(&changed, b"another FILE").unwrap();
    let offline = cached_only(&dir, false, None);
    for id in [1, 2] {
        let failure = offline.resolve(&asset(id)).unwrap_err();
        assert_eq!(failure.kind, FailureKind::Offline);
        assert!(failure.message.contains("damaged"), "{failure}");
    }
    let never = offline.resolve(&asset(3)).unwrap_err();
    assert!(!never.message.contains("damaged"), "{never}");
}
