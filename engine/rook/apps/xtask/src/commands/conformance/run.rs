//! `cargo xtask conformance run`: every case with an expectation in Rook, compared.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Context;
use rook_dom::InstanceId;
use rook_engine::session::Session;
use rook_engine::{DataModel, GamepadKind, InputEvent, Options, Server};
use rook_formats::Format;
use rook_lua_characters::prelude::*;
use rook_types::Value;

use super::*;

type Display = (u32, u32, f32);

const DEFAULT_VIEWPORT: Display = (800, 600, 1.0);
const CAPTURED_DISPLAY: &str = "display.txt";
const CHARACTER_FRAMES: usize = 300;
const FIRST_RUN: &str = "local __first = not shared.__conformance shared.__conformance = true ";
const FIXED_CLOCK: &str = "local os = setmetatable({}, {__index = os}) do local real, frame, mark, last = getmetatable(os).__index.clock, -1, 0, 0 os.clock = function() local now = time() if now ~= frame then frame, mark = now, real() end last = math.max(last, now + real() - mark) return last end end ";

fn captured_display(root: &Path) -> anyhow::Result<Display> {
    let path = root.join(CAPTURED_DISPLAY);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "{} must record the viewport and density the set was captured at",
            path.display()
        )
    })?;
    let sizes = text
        .trim_end()
        .strip_prefix("-- viewport: ")
        .context("expected -- viewport: WIDTH HEIGHT DENSITY")?;
    display(sizes)
}

fn display(sizes: &str) -> anyhow::Result<Display> {
    let mut fields = sizes.split_whitespace();
    let width: u32 = fields.next().context("missing viewport width")?.parse()?;
    let height: u32 = fields.next().context("missing viewport height")?.parse()?;
    let density: f32 = fields.next().context("missing viewport density")?.parse()?;
    anyhow::ensure!(
        width > 0 && height > 0 && density.is_finite() && density > 0.0 && fields.next().is_none(),
        "invalid viewport"
    );
    Ok((width, height, density))
}

fn viewport(trace: &str) -> anyhow::Result<(Display, &str)> {
    let default = (DEFAULT_VIEWPORT, trace);
    let Some((header, rest)) = trace.split_once('\n') else {
        return Ok(default);
    };
    let Some(rest) = rest
        .strip_prefix("-- viewport: ")
        .filter(|_| header.starts_with("-- studio "))
    else {
        return Ok(default);
    };
    let (sizes, body) = rest
        .split_once('\n')
        .context("missing trace after viewport")?;
    Ok((display(sizes)?, body))
}

/// Run a case in Rook and return its output. Client cases run on a
/// player's client in a session, as in a Studio playtest.
fn run_in_rook(case: &Case, deferred: bool, display: Display) -> anyhow::Result<String> {
    let behavior = if deferred {
        rook_lua::SignalBehavior::Deferred
    } else {
        rook_lua::SignalBehavior::Immediate
    };
    let pinned = case.navigation_key.map(PinnedSettings::write).transpose()?;
    let options = Options {
        chat_permissions: Some(case.chat_permissions()),
        user_settings: pinned.as_ref().map(|p| p.file.clone()),
        window: case.input.is_some().then_some((display.0, display.1)),
        ..options()
    };
    let mut server =
        place(&options, case.file.as_deref(), &case.settings).with_context(|| case.id.clone())?;
    server.runtime().world_mut().signal_behavior = behavior;
    server.runtime().world_mut().runs_scripts = true;
    if let Some(args) = &case.test_args {
        server
            .begin_studio_test(args)
            .with_context(|| case.id.clone())?;
    }
    if case.file.is_some() {
        server.start();
    }
    let freecam = options
        .core_scripts
        .as_ref()
        .and_then(|patch| patch.server_script_source("FreeCamera"));
    let mut session = Session::new(server, options);
    for name in &case.players {
        let index = session.join(name, case.user_id(name))?;
        if let Some(player) = session.player(index) {
            session.server().runtime().player_loaded(player);
            if let Some(source) = &freecam {
                install_freecam(session.server(), player, source)?;
            }
        }
    }
    if let Some(helper) = &case.server {
        let script =
            probe_script(session.server(), false, wrap(helper)).with_context(|| case.id.clone())?;
        session.server().runtime().run_script(script);
    }
    let client = match case.input {
        Some(_) => {
            let client = session.client_mut(0).context("the client didn't join")?;
            client.set_density(display.2);
            client.runtime().world_mut().signal_behavior = behavior;
            client.runtime().world_mut().runs_scripts = true;
            for device in &case.devices {
                session.input(0, plugged(*device));
            }
            wait_for_character(&mut session, 0)?;
            for (_, event) in case.timed.iter().take_while(|(at, _)| *at < 0.0) {
                session.input(0, event.clone());
            }
            Some(0)
        }
        None => {
            if case.character {
                wait_for_character(&mut session, 0)?;
            }
            None
        }
    };
    let source = wrap(&format!("{FIXED_CLOCK}{}", case.source));
    let source = format!("{FIRST_RUN}{source}");
    let source = match source.rfind("return \"-- studio") {
        Some(i) => format!(
            "{}if __first then print(\"{MARKER}\" .. {}) end",
            &source[..i],
            &source[i + 7..]
        ),
        None => source,
    };
    let script = probe_script(runs(&mut session, client), client.is_some(), source)
        .with_context(|| case.id.clone())?;
    let runtime = runs(&mut session, client).runtime();
    runtime.run_script(script);
    // As after the place's own scripts start (`DataModel::start`).
    runtime.deliver_messages();
    // Client cases get one input step every 12 frames (0.2 s), as in
    // Studio, from 0.2 s in, once their GUI is laid out.
    let mut steps = case.input.iter().flatten();
    let mut events = case.events.iter();
    let mut next = events.next();
    let start = session.server().now();
    let mut timed = case
        .timed
        .iter()
        .filter(|(at, _)| *at >= 0.0 && client.is_some())
        .peekable();
    let mut log = Vec::new();
    for frame in 0..60 * 60 {
        while let Some(event) = next
            && session.server().now() - start >= event.at - 1e-9
        {
            apply(&mut session, case, event)?;
            next = events.next();
        }
        let elapsed = session.server().now() - start;
        while let Some(index) = client
            && let Some((_, event)) = timed.next_if(|(at, _)| elapsed >= at - 1e-9)
        {
            session.input(index, event.clone());
        }
        if frame % 12 == 0
            && frame > 0
            && let (Some(index), Some(step)) = (client, steps.next())
        {
            for event in client::events(step) {
                session.input(index, event);
            }
        }
        log.extend(runs(&mut session, client).take_log());
        if let Some(entry) = log.iter().find(|e| e.message.starts_with(MARKER)) {
            return Ok(entry.message[MARKER.len()..].to_owned());
        }
        session.step();
    }
    let errors: Vec<_> = log.iter().map(|e| e.message.clone()).collect();
    anyhow::bail!("case did not finish within 60 s; output: {errors:?}")
}

fn plugged(device: Device) -> InputEvent {
    match device {
        Device::Touch => InputEvent::TouchScreen,
        Device::Gamepad => InputEvent::GamepadConnected {
            pad: 0,
            kind: GamepadKind::Default,
            supported: Vec::new(),
        },
    }
}

fn probe_script(model: &DataModel, client: bool, source: String) -> anyhow::Result<InstanceId> {
    let mut world = model.runtime().world_mut();
    let dom = &mut world.dom;
    let (class, parent) = if client {
        let player = dom.local_player().context("the client has no player")?;
        let scripts = dom
            .find_first_child(player, "PlayerScripts", false)
            .context("the player has no PlayerScripts")?;
        ("LocalScript", scripts)
    } else {
        ("Script", dom.get_service("ServerScriptService")?)
    };
    let script = dom.create_by_name(class)?;
    dom.set_name(script, "Conformance".to_owned())?;
    dom.set_property_by_name(script, "Source", Value::String(source))?;
    dom.set_parent(script, Some(parent))?;
    Ok(script)
}

fn install_freecam(server: &DataModel, player: InstanceId, source: &str) -> anyhow::Result<()> {
    let mut world = server.runtime().world_mut();
    let dom = &mut world.dom;
    let gui = dom
        .find_first_child(player, "PlayerGui", false)
        .context("the player has no PlayerGui")?;
    let screen = dom.create_by_name("ScreenGui")?;
    dom.set_name(screen, "Freecam".into())?;
    dom.set_property_by_name(screen, "ResetOnSpawn", Value::Bool(false))?;
    let script = dom.create_by_name("LocalScript")?;
    dom.set_name(script, "FreecamScript".into())?;
    dom.set_property_by_name(script, "Source", Value::String(source.into()))?;
    dom.set_parent(script, Some(screen))?;
    dom.set_parent(screen, Some(gui))?;
    Ok(())
}

struct PinnedSettings {
    folder: PathBuf,
    file: PathBuf,
}

impl PinnedSettings {
    fn write(navigation_key: bool) -> anyhow::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nonce =
            RandomState::new().hash_one((std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let folder = std::env::temp_dir().join(format!("rook-conformance-settings-{nonce:016x}"));
        let pinned = Self {
            file: folder.join("GlobalBasicSettings.xml"),
            folder,
        };
        let xml = format!(
            "<roblox version=\"4\"><Item class=\"UserGameSettings\" referent=\"RBX1\"><Properties><string name=\"Name\">GameSettings</string><bool name=\"UiNavigationKeyBindEnabled\">{navigation_key}</bool></Properties></Item></roblox>"
        );
        seal(&pinned, xml.as_bytes())?;
        Ok(pinned)
    }
}

#[cfg(unix)]
fn seal(pinned: &PinnedSettings, xml: &[u8]) -> anyhow::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&pinned.folder)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o400)
        .open(&pinned.file)?
        .write_all(xml)?;
    let read_only = std::fs::Permissions::from_mode(0o500);
    std::fs::set_permissions(&pinned.folder, read_only)?;
    Ok(())
}

#[cfg(unix)]
fn unseal(folder: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt as _;
    let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn seal(_: &PinnedSettings, _: &[u8]) -> anyhow::Result<()> {
    anyhow::bail!("--! user-setting needs a Unix host")
}

#[cfg(not(unix))]
fn unseal(_: &std::path::Path) {}

impl Drop for PinnedSettings {
    fn drop(&mut self) {
        unseal(&self.folder);
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_dir(&self.folder);
    }
}

fn options() -> Options {
    let mut config = rook_engine::settings::content_config(false);
    config
        .folders
        .extend(std::env::var_os("ROBLOX_PACKAGES").map(PathBuf::from));
    let content = Arc::new(rook_content::Resolver::new(config));
    Options {
        core_scripts: rook_engine::settings::core_scripts(None, &content),
        content: Some(content),
        ..Options::default()
    }
}

fn place(options: &Options, file: Option<&[u8]>, settings: &[Setting]) -> anyhow::Result<Server> {
    if settings.is_empty() {
        return Ok(match file {
            Some(bytes) => Server::load_place(bytes, options)?,
            None => Server::new(options)?,
        });
    }
    let mut dom = rook_dom::Dom::new();
    if let Some(bytes) = file {
        let root = dom.root();
        rook_formats::into_dom(rook_formats::load(bytes)?.dom, &mut dom, root);
    }
    for setting in settings {
        apply_setting(&mut dom, setting)?;
    }
    let services = dom.children(dom.root()).to_vec();
    // A place Studio saved holds an asset map in Terrain that no save here writes.
    let saved =
        rook_formats::save_with_report(&rook_formats::from_dom(&dom, &services), Format::Binary)?;
    for omitted in &saved.omitted_attributes {
        eprintln!("{omitted}");
    }
    Ok(Server::load_place(&saved.bytes, options)?)
}

fn apply_setting(dom: &mut rook_dom::Dom, setting: &Setting) -> anyhow::Result<()> {
    let service = dom.get_service(&setting.service)?;
    let database = dom.database();
    let class = database
        .class_by_name(&setting.service)
        .with_context(|| format!("no class {}", setting.service))?;
    let property = database
        .find_canonical_property(class.id, &setting.property)
        .with_context(|| format!("no property {}", setting.property))?;
    let rook_reflection::PropertyType::Enum(kind) = property.ty else {
        anyhow::bail!("{} is not an enum", setting.property);
    };
    let value = database
        .enum_info(kind)
        .items
        .iter()
        .find_map(|&(name, value)| (name == setting.item).then_some(value))
        .with_context(|| format!("no item {}", setting.item))?;
    dom.set_property(service, property.id, rook_types::Value::Enum(value))?;
    Ok(())
}

fn wait_for_character(session: &mut Session, client: usize) -> anyhow::Result<()> {
    for _ in 0..CHARACTER_FRAMES {
        let arrived = session.client(client).is_some_and(|client| {
            let world = client.runtime().world();
            let character = world
                .dom
                .local_player()
                .and_then(|player| world.dom.ref_property(player, "Character"));
            character.is_some_and(|character| world.dom.parent(character).is_some())
        });
        session.step();
        if arrived {
            return Ok(());
        }
    }
    anyhow::bail!("the client's character did not arrive within {CHARACTER_FRAMES} frames")
}

/// A `--! at` join or leave or a `--! tap`, applied between frames.
fn apply(session: &mut Session, case: &Case, event: &Event) -> anyhow::Result<()> {
    let name = match &event.action {
        EventAction::Join(name) | EventAction::Leave(name) => name,
        &EventAction::Tap(state, x, y) => {
            let finger = 1;
            session.input(
                0,
                InputEvent::Touch {
                    finger,
                    state,
                    x,
                    y,
                },
            );
            return Ok(());
        }
    };
    let connected = (0..session.clients().count()).find(|&index| {
        session
            .player(index)
            .is_some_and(|player| session.server().runtime().world().dom.name(player) == name)
    });
    match &event.action {
        EventAction::Join(_) => {
            if connected.is_some() {
                anyhow::bail!("{}: {name} is already connected at {}", case.id, event.at);
            }
            session.join(name, case.user_id(name))?;
        }
        EventAction::Leave(_) => {
            let index = connected
                .with_context(|| format!("{}: {name} is not connected at {}", case.id, event.at))?;
            anyhow::ensure!(
                session.leave(index),
                "{}: {name} did not leave at {}",
                case.id,
                event.at
            );
        }
        EventAction::Tap(..) => {}
    }
    Ok(())
}

/// The DataModel a case runs in: the joined client's, or the server's.
fn runs(session: &mut Session, client: Option<usize>) -> &mut DataModel {
    match client {
        Some(index) => session.client_mut(index).expect("joined client"),
        None => session.server_mut(),
    }
}

/// Run every case that has an expectation in Rook and compare. With
/// `observe`, a case without one runs and its output is saved under
/// `observed/` instead, marked as not a Studio baseline.
pub(crate) fn run(
    root: &Path,
    filter: Option<&str>,
    observe: bool,
    captured: bool,
) -> anyhow::Result<()> {
    let observed_display = if captured {
        captured_display(root)?
    } else {
        DEFAULT_VIEWPORT
    };
    let cases = cases(root, filter)?;
    if let Some(case) = cases.iter().find(|case| case.navigation_key.is_some()) {
        anyhow::ensure!(
            cfg!(unix),
            "{}: --! user-setting needs a Unix host",
            case.id
        );
        anyhow::ensure!(
            options().core_scripts.is_some(),
            "{}: --! user-setting needs the core scripts",
            case.id
        );
    }
    let (mut passed, mut failed, mut missing) = (0, 0, 0);
    for case in &cases {
        let Ok(expected) = std::fs::read_to_string(expected_path(root, &case.id)) else {
            if !observe {
                missing += 1;
                eprintln!(
                    "  ?  {} (no expectation; run `cargo xtask conformance record`)",
                    case.id
                );
                continue;
            }
            let deferred = case.signals.unwrap_or(false);
            let actual = match run_in_rook(case, deferred, observed_display) {
                Ok(a) => a,
                Err(e) => format!("ROOK FAILED: {e:#}"),
            };
            let path = observed_path(root, &case.id);
            std::fs::create_dir_all(path.parent().expect("has parent"))?;
            std::fs::write(
                &path,
                format!(
                    "-- Banana observed trace, not a Studio baseline.\n\
                     -- Fixed 60 Hz clock in Rook; Studio expectation has not been recorded.\n\
                     -- Rerun: cargo xtask conformance run --filter {} --observe\n{}\n",
                    case.id,
                    body(&actual).join("\n")
                ),
            )?;
            println!("  o  {} (observed)", case.id);
            continue;
        };
        let (display, expected) = viewport(&expected)?;
        let deferred = expected.lines().any(|l| l.trim() == "-- signals: deferred");
        let actual = match run_in_rook(case, deferred, display) {
            Ok(a) => a,
            Err(e) => format!("ROOK FAILED: {e:#}"),
        };
        // The Studio version line is informational; Rook reports its own API version.
        let (want, got) = (body(expected), body(&actual));
        if want == got {
            passed += 1;
            println!("  ok {}", case.id);
            continue;
        }
        failed += 1;
        println!("FAIL {}", case.id);
        for i in 0..want.len().max(got.len()) {
            let w = want.get(i).map_or("", String::as_str);
            let g = got.get(i).map_or("", String::as_str);
            if w == g {
                println!("       {w}");
            } else {
                println!("     - {w}");
                println!("     + {g}");
            }
        }
    }
    println!("\n{passed} passed, {failed} failed, {missing} without expectations");
    anyhow::ensure!(failed == 0, "{failed} conformance cases failed");
    Ok(())
}

/// A trace's lines without the Studio version header.
fn body(trace: &str) -> Vec<String> {
    trace
        .lines()
        .filter(|l| !l.starts_with("-- studio "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn viewport_metadata_is_optional_and_preserves_the_trace() {
    let plain = "-- studio 0.743\n-- signals: deferred\n-- viewport: 1 2 3";
    assert_eq!(viewport(plain).unwrap(), (DEFAULT_VIEWPORT, plain));
    let trace = "-- studio 0.751\n-- viewport: 797 661 2\n-- signals: immediate\nresult";
    assert_eq!(
        viewport(trace).unwrap(),
        ((797, 661, 2.0), "-- signals: immediate\nresult")
    );
    for invalid in [
        "0 661 2",
        "797 0 2",
        "797 661",
        "797 661 NaN",
        "797 661 -1",
        "797 661 2 extra",
    ] {
        assert!(viewport(&format!("-- studio 0.751\n-- viewport: {invalid}\nresult")).is_err());
    }
}

#[test]
fn a_trace_keeps_the_spaces_its_rows_end_in() {
    assert_eq!(
        body("-- studio 0.751\ncleared 8 \nnode  \tx\t\n\ndone"),
        ["cleared 8 ", "node  \tx\t", "", "done"]
    );
}

#[test]
fn a_set_replays_at_the_display_it_records() {
    let root = std::env::temp_dir().join(format!("rook-display-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\nlocal size = workspace.CurrentCamera.ViewportSize\nlog(size.X, size.Y)",
    )
    .unwrap();
    let observed = |captured| {
        run(&root, None, true, captured)?;
        let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check"))?;
        anyhow::Ok(trace.lines().last().unwrap().to_owned())
    };
    assert_eq!(observed(false).unwrap(), "800 600");
    assert!(observed(true).is_err());
    std::fs::write(root.join(CAPTURED_DISPLAY), "-- viewport: 797 661 2\n").unwrap();
    assert_eq!(captured_display(&root).unwrap(), (797, 661, 2.0));
    assert_eq!(observed(false).unwrap(), "800 600");
    assert_eq!(observed(true).unwrap(), "797 661");
    for invalid in [
        "797 661 2",
        "-- viewport: 797 661",
        "-- viewport: 797 661 0",
    ] {
        std::fs::write(root.join(CAPTURED_DISPLAY), invalid).unwrap();
        assert!(observed(true).is_err());
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_case_clock_follows_the_fixed_time_and_moves_within_a_frame() {
    let root = std::env::temp_dir().join(format!("rook-clock-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "local start = os.clock()\ntask.wait(2)\nlocal waited = os.clock() - start\nlocal busy = os.clock() + 0.02\nwhile os.clock() < busy do end\nlog(waited > 1.9 and waited < 2.2, os.time() > 0)",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("true true"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_case_runs_as_the_script_studio_plays_it_as() {
    let root = std::env::temp_dir().join(format!("rook-script-{}", std::process::id()));
    for side in ["server", "client"] {
        let case = root.join(format!("cases/{side}/probes/check.luau"));
        std::fs::create_dir_all(case.parent().unwrap()).unwrap();
        std::fs::write(
            &case,
            format!("--! {side}\nlog(script.ClassName, script.Parent.Name)"),
        )
        .unwrap();
    }
    run(&root, None, true, false).unwrap();
    for (side, row) in [
        ("server", "Script ServerScriptService"),
        ("client", "LocalScript PlayerScripts"),
    ] {
        let trace = observed_path(&root, &format!("{side}/probes/check"));
        let trace = std::fs::read_to_string(trace).unwrap();
        assert_eq!(trace.lines().last(), Some(row));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_client_case_can_start_its_server_case_in_the_same_session() {
    let root = std::env::temp_dir().join(format!("rook-pair-{}", std::process::id()));
    for (side, source) in [
        (
            "server",
            "if script.Name == \"Other\" then workspace:SetAttribute(\"Helper\", script.Name) return end\nlocal other = script:Clone()\nother.Name = \"Other\"\nother.Parent = script.Parent\nlog(\"cloned\")",
        ),
        (
            "client",
            "--! client\n--! with server\nwhile not workspace:GetAttribute(\"Helper\") do task.wait() end\nlog(workspace:GetAttribute(\"Helper\"))",
        ),
    ] {
        let case = root.join(format!("cases/{side}/probes/check.luau"));
        std::fs::create_dir_all(case.parent().unwrap()).unwrap();
        std::fs::write(&case, source).unwrap();
    }
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("Other"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_copy_of_the_case_script_does_not_end_the_case() {
    let root = std::env::temp_dir().join(format!("rook-copy-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "if script.Name == \"Copy\" then return end\nlocal copy = script:Clone()\ncopy.Name = \"Copy\"\ncopy.Parent = script.Parent\ntask.wait()\nlog(\"original\")",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("original"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_set_carries_its_place_settings_and_player() {
    let root = std::env::temp_dir().join(format!("rook-place-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "local part = Instance.new(\"Part\", workspace)\npart.Anchored = true\nlocal sensor = Instance.new(\"FluidForceSensor\", part)\npart.AssemblyLinearVelocity = Vector3.new(10, 0, 0)\ntask.wait()\nlog(#game.Players:GetPlayers(), sensor.Force.X < 0)",
    )
    .unwrap();
    let observed = || {
        run(&root, None, true, false).unwrap();
        let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
        trace.lines().last().unwrap().to_owned()
    };
    assert_eq!(observed(), "0 false");
    std::fs::write(
        root.join("cases/place.txt"),
        "--! player\n--! set Workspace.FluidForces Experimental\n",
    )
    .unwrap();
    assert_eq!(observed(), "1 true");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_test_args_line_starts_a_studio_test() {
    let root = std::env::temp_dir().join(format!("rook-test-args-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    let source = "log(game:GetService(\"StudioTestService\"):GetTestArgs())";
    for (line, expected) in [("", "nil"), ("--! test-args 260\n", "260")] {
        std::fs::write(&case, format!("{line}{source}")).unwrap();
        run(&root, None, true, false).unwrap();
        let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
        assert_eq!(trace.lines().last(), Some(expected));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_server_case_starts_after_its_players_have_loaded() {
    let root = std::env::temp_dir().join(format!("rook-loaded-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! player\nlog(game.Players:GetPlayers()[1].Presence.Name)",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("Connected"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_place_setting_is_in_place_before_the_engine_sets_it_up() {
    let root = std::env::temp_dir().join(format!("rook-setup-{}", std::process::id()));
    let case = root.join("cases/server/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! set TextChatService.ChatVersion TextChatService\nlog(game.TextChatService:FindFirstChild(\"TextChannels\") ~= nil)",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "server/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("true"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_client_case_starts_with_its_character_in_the_simulation() {
    let root = std::env::temp_dir().join(format!("rook-character-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\nlocal c = game.Players.LocalPlayer.Character\nlog(c ~= nil and c.Parent == workspace, workspace:GetNumAwakeParts() > 0)",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("true true"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_set_plays_in_the_place_file_it_carries() {
    let root = std::env::temp_dir().join(format!("rook-place-file-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\ntask.wait(1)\nlocal c = game.Players.LocalPlayer.Character\nlog(c.Humanoid.FloorMaterial.Name, game.StarterPlayer.DevCameraOcclusionMode.Name)",
    )
    .unwrap();
    let mut dom = rook_dom::Dom::new();
    let scripts = dom.get_service("ServerScriptService").unwrap();
    let floor = dom.create_by_name("Script").unwrap();
    let source = "local f = Instance.new(\"Part\") f.Anchored = true f.Size = Vector3.new(80, 1, 80) f.Parent = workspace";
    dom.set_property_by_name(floor, "Source", Value::String(source.to_owned()))
        .unwrap();
    dom.set_parent(floor, Some(scripts)).unwrap();
    let saved = rook_formats::save(&rook_formats::from_dom(&dom, &[scripts]), Format::Xml).unwrap();
    std::fs::write(root.join("cases/place.rbxl"), saved).unwrap();
    for (settings, line) in [
        ("", "Plastic Zoom"),
        (
            "--! set StarterPlayer.DevCameraOcclusionMode Invisicam\n",
            "Plastic Invisicam",
        ),
    ] {
        std::fs::write(root.join("cases/place.txt"), settings).unwrap();
        run(&root, None, true, false).unwrap();
        let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
        assert_eq!(trace.lines().last(), Some(line));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_tap_line_touches_the_screen_of_the_client() {
    let root = std::env::temp_dir().join(format!("rook-tap-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\n--! device touch\n--! tap 0.5 40 90\nlocal _, processed = game:GetService(\"UserInputService\").TouchEnded:Wait()\nlog(\"lifted\", processed)",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
    assert_eq!(trace.lines().last(), Some("lifted false"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_device_line_plugs_the_device_into_the_client() {
    let root = std::env::temp_dir().join(format!("rook-devices-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\nlocal input = game:GetService(\"UserInputService\")\nlog(input.TouchEnabled, input.GamepadEnabled, input:GetGamepadConnected(Enum.UserInputType.Gamepad1))",
    )
    .unwrap();
    let observed = || {
        run(&root, None, true, false).unwrap();
        let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
        trace.lines().last().unwrap().to_owned()
    };
    assert_eq!(observed(), "false false false");
    std::fs::write(
        root.join("cases/place.txt"),
        "--! device touch\n--! device gamepad\n",
    )
    .unwrap();
    assert_eq!(observed(), "true true true");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_client_case_alone_may_pin_the_navigation_key() {
    let line = "--! user-setting UiNavigationKeyBindEnabled";
    for (source, value) in [
        ("log(1)".to_owned(), None),
        (format!("{line} true"), Some(true)),
        (format!("  {line} false  "), Some(false)),
    ] {
        let parsed = navigation_key("case", "", &source, true).unwrap();
        assert_eq!(parsed, value, "{source}");
    }
    let pinned = format!("{line} false");
    for (place, source, on_client) in [
        ("", line.to_owned(), true),
        ("", format!("{line} off"), true),
        ("", format!("{line} false extra"), true),
        ("", "--! user-setting MasterVolume false".to_owned(), true),
        (
            "",
            "--! user-settingUiNavigationKeyBindEnabled false".to_owned(),
            true,
        ),
        ("", format!("{pinned}\n{pinned}"), true),
        ("", pinned.clone(), false),
        (pinned.as_str(), "log(1)".to_owned(), true),
    ] {
        let parsed = navigation_key("case", place, &source, on_client);
        assert!(parsed.is_err(), "{place} {source} {on_client}");
    }
}

#[cfg(unix)]
#[test]
fn a_pinned_setting_reaches_every_client_and_is_never_saved() {
    let pinned = PinnedSettings::write(false).unwrap();
    let (folder, file) = (pinned.folder.clone(), pinned.file.clone());
    let written = std::fs::read(&file).unwrap();
    let options = Options {
        user_settings: Some(file.clone()),
        ..Options::default()
    };
    let server = Server::new(&options).unwrap();
    let mut session = Session::new(server, options);
    let enabled = |session: &Session, client: usize| {
        let world = session.client(client).unwrap().runtime().world();
        let root = world.user_settings.unwrap();
        let game = rook_lua::user_settings::game_settings(&world.dom, root).unwrap();
        world.dom.bool_property(game, "UiNavigationKeyBindEnabled")
    };
    session.join("First", 1).unwrap();
    session.join("Second", 2).unwrap();
    {
        let mut world = session.client(0).unwrap().runtime().world_mut();
        let root = world.user_settings.unwrap();
        let game = rook_lua::user_settings::game_settings(&world.dom, root).unwrap();
        world
            .dom
            .set_property_by_name(game, "UiNavigationKeyBindEnabled", Value::Bool(true))
            .unwrap();
    }
    for _ in 0..180 {
        session.step();
    }
    session.join("Third", 3).unwrap();
    assert_eq!(enabled(&session, 0), Some(true));
    assert_eq!(enabled(&session, 1), Some(false));
    assert_eq!(enabled(&session, 2), Some(false));
    drop(session);
    assert_eq!(std::fs::read(&file).unwrap(), written);
    drop(pinned);
    assert!(!folder.exists());
}

#[test]
fn a_pinned_case_without_the_core_scripts_fails_even_when_observing() {
    if options().core_scripts.is_some() {
        return;
    }
    let root = std::env::temp_dir().join(format!("rook-unpinnable-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\n--! user-setting UiNavigationKeyBindEnabled false\nlog(1)",
    )
    .unwrap();
    assert!(run(&root, None, true, false).is_err());
    assert!(!observed_path(&root, "client/probes/check").exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_timed_input_file_reaches_the_client_as_its_devices_would_give_it() {
    let root = std::env::temp_dir().join(format!("rook-input-{}", std::process::id()));
    let case = root.join("cases/client/probes/check.luau");
    std::fs::create_dir_all(case.parent().unwrap()).unwrap();
    std::fs::write(
        &case,
        "--! client\nlocal input = game:GetService(\"UserInputService\")\nlocal heard = { tostring(input:IsGamepadButtonDown(Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonB)) }\nfor _, name in { \"InputBegan\", \"InputChanged\", \"InputEnded\" } do\n    input[name]:Connect(function(object)\n        table.insert(heard, `{name} {object.UserInputType.Name} {object.KeyCode.Name} {object.Position.X} {object.Position.Y} {object.Position.Z}`)\n    end)\nend\ninput.GamepadDisconnected:Connect(function()\n    log(table.concat(heard, \"; \"))\nend)\ntask.wait(5)",
    )
    .unwrap();
    std::fs::write(
        root.join("cases/input.txt"),
        "0.4 gamepad 1 disconnect\n-1 gamepad 1 connect\n-1 gamepad 1 button ButtonB down\n0.1 pointer down 1\n0.2 touch 3 begin 40 90\n0.3 gamepad 1 stick 1 0 -0.5\n",
    )
    .unwrap();
    run(&root, None, true, false).unwrap();
    let trace = std::fs::read_to_string(observed_path(&root, "client/probes/check")).unwrap();
    assert_eq!(
        trace.lines().last(),
        Some(
            "true; InputBegan MouseButton1 None 0 -58 0; InputBegan Touch None 40 32 0; InputChanged Gamepad1 Thumbstick1 0 -0.5 0; InputEnded Gamepad1 Thumbstick1 0 0 0"
        )
    );
    std::fs::write(root.join("cases/input.txt"), "0 gamepad 1 button A down\n").unwrap();
    assert!(run(&root, None, true, false).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}
