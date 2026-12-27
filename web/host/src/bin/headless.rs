//! Headless play session, built for WebAssembly and run under Node.
//!
//! It loads a place, starts its server scripts, joins one player (which starts
//! the LocalScripts) and steps the session on one thread, the way a browser
//! tab would. The host it installs has no threads, no network and an empty
//! file system, so anything Rook needs from the machine shows up as an error
//! here instead of quietly working.

use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use rook_engine::session::Session;
use rook_engine::{DataModel, InputEvent, Options};
use rook_platform::Platform;
use rook_platform::clipboard::Clipboard;
use rook_platform::credentials::Credentials;
use rook_platform::files::{Entry, Files};
use rook_platform::network::{Network, Request, Response};
use rook_platform::parallel::Serial;
use rook_platform::threads::Threads;

fn absent(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("no file system: {}", path.display()),
    )
}

/// A tab has no disk: reads find nothing, writes are dropped.
#[derive(Debug)]
struct EmptyFiles;

impl Files for EmptyFiles {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        Err(absent(path))
    }
    fn write(&self, _: &Path, _: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn create(&self, _: &Path) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(io::sink()))
    }
    fn create_dir_all(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
    fn list(&self, _: &Path) -> io::Result<Vec<Entry>> {
        Ok(Vec::new())
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        Err(absent(path))
    }
    fn rename(&self, from: &Path, _: &Path) -> io::Result<()> {
        Err(absent(from))
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
}

/// Refuses every thread and names it, so the run shows what Rook wanted one for.
#[derive(Debug)]
struct NoThreads;

impl Threads for NoThreads {
    fn spawn(&self, name: &str, _: Box<dyn FnOnce() + Send>) -> io::Result<()> {
        println!("[host] thread refused: {name}");
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this host has no threads",
        ))
    }
}

/// Refuses every request and names it, so the run proves nothing left the machine.
#[derive(Debug)]
struct Offline;

impl Network for Offline {
    fn send(&self, request: &Request<'_>) -> Result<Response, String> {
        println!("[host] request refused: {} {}", request.method, request.url);
        Err("this host is offline".into())
    }
}

#[derive(Debug)]
struct NoClipboard;

impl Clipboard for NoClipboard {
    fn text(&self) -> Option<String> {
        None
    }
    fn set_text(&self, _: &str) {}
}

#[derive(Debug)]
struct NoCredentials;

impl Credentials for NoCredentials {
    fn get(&self, _: &str) -> io::Result<Option<String>> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn clear(&self, _: &str) -> io::Result<bool> {
        Ok(false)
    }
}

fn print_log(side: &str, model: &DataModel) {
    for entry in model.take_log() {
        println!(
            "[{side} {:?} t={:.2}] {}",
            entry.kind, entry.time, entry.message
        );
    }
}

/// Has a script on that DataModel print where the player's character is.
fn report(side: &str, moment: &str, model: &DataModel) {
    let source = format!(
        r#"
local Players = game:GetService("Players")
local player = Players.LocalPlayer or Players:GetPlayers()[1]
local character = player and player.Character
local root = character and character:FindFirstChild("HumanoidRootPart")
local humanoid = character and character:FindFirstChildOfClass("Humanoid")
local parts = 0
for _, d in workspace:GetDescendants() do
    if d:IsA("BasePart") then parts += 1 end
end
print(string.format("{moment}: instances=%d parts=%d character=%s position=%s state=%s",
    #game:GetDescendants(), parts, tostring(character),
    tostring(root and root.Position), tostring(humanoid and humanoid:GetState())))
"#
    );
    if let Err(e) = model.run_extra_script(&source) {
        println!("[host] report failed on the {side}: {e}");
    }
    print_log(side, model);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let place_path = args.next().expect("usage: headless <place> [seconds]");
    let seconds: f64 = args
        .next()
        .map_or(10.0, |s| s.parse().expect("seconds is a number"));

    // No threads here, and Rapier's solver asks rayon's global pool for them.
    // Making this thread the pool's only worker, before Rook sizes the pool,
    // turns every parallel section into a plain loop.
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .use_current_thread()
        .build_global()
        .expect("this is the first use of rayon's global pool");

    rook_platform::install(Platform {
        files: Box::new(EmptyFiles),
        workers: Box::new(Serial),
        threads: Box::new(NoThreads),
        network: Box::new(Offline),
        clipboard: Box::new(NoClipboard),
        credentials: Box::new(NoCredentials),
    })
    .expect("no platform was installed before this one");

    // The one real read: the place file, standing in for the tab's file input.
    let place = std::fs::read(&place_path).expect("the place file is readable");
    // Sounds load in the background, as in the player: waiting for them inside a
    // frame would wait forever in a host whose content loader has no thread.
    let options = Options {
        chat_permissions: Some(rook_engine::ChatPermissions::solo(1)),
        wait_for_sounds: false,
        ..Options::default()
    };

    let loading = Instant::now();
    let mut server = DataModel::load_place(&place, &options).expect("the place loads");
    println!(
        "[host] loaded {} bytes in {:.0} ms",
        place.len(),
        loading.elapsed().as_secs_f64() * 1e3
    );

    server.start();
    println!(
        "[host] server scripts started: {}",
        server.started_scripts()
    );
    print_log("server", &server);

    let mut session = Session::new(server, options);
    let player = session.join("Player1", 1).expect("a player joins");
    println!(
        "[host] client scripts started: {}",
        session.client(player).map_or(0, DataModel::started_scripts)
    );

    let frames = (seconds * 60.0).round() as u32;
    let (mut total, mut worst) = (Duration::ZERO, Duration::ZERO);
    for _ in 0..frames {
        let frame = Instant::now();
        session.step();
        let took = frame.elapsed();
        total += took;
        worst = worst.max(took);
        print_log("server", session.server());
        if let Some(client) = session.client(player) {
            print_log("client", client);
        }
    }
    println!(
        "[host] {frames} frames, {:.2} ms mean, {:.2} ms worst, sim time {:.2} s",
        total.as_secs_f64() * 1e3 / f64::from(frames.max(1)),
        worst.as_secs_f64() * 1e3,
        session.server().now()
    );

    // Play it: hold W for two seconds and see whether the character moved.
    report("server", "before walking", session.server());
    if let Some(client) = session.client(player) {
        report("client", "before walking", client);
    }
    let key = |down| InputEvent::Key {
        code: "W".into(),
        down,
    };
    session.input(player, key(true));
    for _ in 0..120 {
        session.step();
    }
    session.input(player, key(false));
    for _ in 0..30 {
        session.step();
    }
    print_log("server", session.server());
    if let Some(client) = session.client(player) {
        print_log("client", client);
        report("client", "after holding W for 2 s", client);
    }
    report("server", "after holding W for 2 s", session.server());

    // Keys reach scripts, but turning W into movement is the job of Roblox's
    // PlayerModule, which Rook reads from a Roblox install and this host has none.
    // So drive the Humanoid the way that module would: Move, every frame.
    if let Some(client) = session.client(player) {
        let walk = r#"
local character = game:GetService("Players").LocalPlayer.Character
local humanoid = character:FindFirstChildOfClass("Humanoid")
game:GetService("RunService"):BindToRenderStep("probe-walk", Enum.RenderPriority.Input.Value, function()
    humanoid:Move(Vector3.new(0, 0, -1), false)
end)
"#;
        if let Err(e) = client.run_extra_script(walk) {
            println!("[host] walk script failed: {e}");
        }
    }
    for _ in 0..120 {
        session.step();
    }
    if let Some(client) = session.client(player) {
        report("client", "after Humanoid:Move for 2 s", client);
    }
    report("server", "after Humanoid:Move for 2 s", session.server());
}
