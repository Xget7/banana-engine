use std::io::{self, Write};
use std::path::Path;

#[cfg(target_os = "emscripten")]
mod decoder;
mod keys;
mod mesh_lod;
mod pads;
mod trace;
mod wire;

use rook_engine::pads::Pads;
use rook_engine::session::Session;
use rook_engine::{DataModel, InputEvent, Options};
use rook_platform::Platform;
use rook_platform::clipboard::Clipboard;
use rook_platform::credentials::Credentials;
use rook_platform::files::{Entry, Files};
use rook_platform::network::{Network, Request, Response};
use rook_platform::parallel::Serial;
use rook_platform::threads::Threads;

fn fixture(path: &Path) -> Option<&'static [u8]> {
    match path.to_str()? {
        "/pack/sample.mesh" => Some(include_bytes!("sample.mesh")),
        "/pack/sample.png" => Some(include_bytes!("sample.png")),
        _ => None,
    }
}
/// The module's own file system (Emscripten's, in memory), which the worker
/// fills with Roblox's packages, and the two files the asset check reads.
#[derive(Debug)]
struct TabFiles;

impl Files for TabFiles {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match fixture(path) {
            Some(bytes) => Ok(bytes.to_vec()),
            None => std::fs::read(path),
        }
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(path, bytes)
    }
    fn create(&self, path: &Path) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(std::fs::File::create(path)?))
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        Ok(std::fs::read_dir(dir)?
            .flatten()
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some(Entry {
                    path: entry.path(),
                    is_file: meta.is_file(),
                    modified: meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                    len: meta.len(),
                })
            })
            .collect())
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
    fn exists(&self, path: &Path) -> bool {
        fixture(path).is_some() || path.exists()
    }
}

/// The tab's one thread. A web request's thread (`rook-web`) only sends
/// the request and hands the answer over, and the relay has answered by
/// the time `send` returns, so it runs here, where it's asked for. Every
/// other thread is refused and named, so the run shows what Rook wanted
/// one for.
#[derive(Debug)]
struct OneThread;

impl Threads for OneThread {
    fn spawn(&self, name: &str, body: Box<dyn FnOnce() + Send>) -> io::Result<()> {
        if name == "rook-web" {
            body();
            return Ok(());
        }
        println!("[host] thread refused: {name}");
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this host has no threads",
        ))
    }
}

unsafe extern "C" {
    /// `host.js`: one request through the page's server. It blocks until
    /// the answer is here, unless `wait` is 0: then a request not answered
    /// yet is started and nothing (a null pointer) comes back, and the same
    /// call later finds the answer.
    fn relay_send(
        meta: *const u8,
        meta_len: usize,
        body: *const u8,
        body_len: usize,
        wait: i32,
        len: *mut usize,
    ) -> *mut u8;
    fn free(at: *mut std::ffi::c_void);
}

/// Every request goes through the page's own server, which forwards it to
/// Roblox's hosts and nowhere else (`relay.mjs`): a page can't call them
/// itself, and holds no credential. Each is named, so a run shows what
/// left the tab.
#[derive(Debug)]
struct Relay;

impl Network for Relay {
    fn send(&self, request: &Request<'_>) -> Result<Response, String> {
        relay(request, true).expect("a request that waits is answered")
    }

    fn try_send(&self, request: &Request<'_>) -> Option<Result<Response, String>> {
        relay(request, false)
    }
}

/// One request through the page's server. `None` when it isn't to `wait`
/// and its answer isn't here yet.
fn relay(request: &Request<'_>, wait: bool) -> Option<Result<Response, String>> {
    {
        let mut meta = format!("{}\n{}", request.method, request.url);
        for (name, value) in request.headers {
            meta += &format!("\n{name}: {value}");
        }
        let mut len = 0;
        // SAFETY: `relay_send` reads the two buffers during the call and
        // returns `len` bytes from malloc, copied and freed here.
        let answer = unsafe {
            let at = relay_send(
                meta.as_ptr(),
                meta.len(),
                request.body.as_ptr(),
                request.body.len(),
                i32::from(wait),
                &mut len,
            );
            if at.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(at, len).to_vec();
            free(at.cast());
            bytes
        };
        let word = |at: usize| u32::from_le_bytes(answer[at..at + 4].try_into().unwrap()) as usize;
        let (status, head) = (word(0), 8 + word(4));
        let text = String::from_utf8_lossy(&answer[8..head]);
        let url = request.url.split('?').next().unwrap_or_default();
        if status == 0 {
            println!("[host] request failed: {} {url}: {text}", request.method);
            return Some(Err(text.into_owned()));
        }
        println!(
            "[host] request: {} {url} -> {status}, {} bytes",
            request.method,
            answer.len() - head
        );
        let headers = text
            .lines()
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
            .collect();
        let mut body = answer[head..].to_vec();
        body.truncate(usize::try_from(request.max_bytes).unwrap_or(usize::MAX));
        Some(Ok(Response {
            status: status as u16,
            headers,
            body,
        }))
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

use std::{cell::RefCell, ffi::CString};
#[derive(Default)]
struct State {
    cache: Option<rook_scene::SceneCache>,
    /// What the page's scene already has.
    far: rook_render::remote::RemoteScene,
    /// The canvas's size in pixels.
    view: (u32, u32),
    packet: Vec<u8>,
    input: Vec<u8>,
    session: Option<Session>,
    /// A place loaded to be asked about, not played ([`still`]).
    still: Option<DataModel>,
    /// Where the place's content resolves: Roblox's packages as the
    /// worker mounted them, then asset delivery through the relay.
    content: Option<std::sync::Arc<rook_content::Resolver>>,
    /// Whether the place loaded next runs Roblox's CoreScripts.
    core: bool,
    /// Who plays the place loaded next ([`player`]).
    player: Option<(String, i64)>,
    /// Whether the player's device has a touch screen ([`touch_screen`]).
    touch: bool,
    /// The browser's gamepads, by its index for each.
    pads: Pads<u32>,
    /// What the last packet carried ([`carried`]).
    carried: String,
    /// What the player hears, once the page asks for it ([`hear`]).
    sound: Option<Sound>,
    text: CString,
}
/// Rook's mixer, run here a step at a time: the page plays what it mixes.
/// Rook's window runs one on the sound device's own thread, which a tab
/// doesn't have.
struct Sound {
    mixer: rook_audio::Mixer<rook_dom::InstanceId>,
    /// The last mix, left and right interleaved.
    mixed: Vec<f32>,
    /// Whether the game had anything to hear at the last mix: the mixer is
    /// told once of the silence after it, as Rook's window tells its own.
    heard: bool,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}
fn main() {
    #[cfg(target_os = "emscripten")]
    decoder::install();
    trace::install();
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .use_current_thread()
        .build_global()
        .expect("this is the first use of rayon's global pool");

    // The tab's data folder, in the module's own file system: the worker
    // mounts Roblox's packages under it before the place loads.
    // SAFETY: the module's one thread, before anything reads a setting.
    unsafe { std::env::set_var("ROOK_DATA_DIR", DATA) };

    rook_platform::install(Platform {
        files: Box::new(TabFiles),
        workers: Box::new(Serial),
        threads: Box::new(OneThread),
        network: Box::new(Relay),
        clipboard: Box::new(NoClipboard),
        credentials: Box::new(NoCredentials),
    })
    .expect("no platform was installed before this one");
}
/// Room for the `n` bytes the next call reads: the place for `load`, a key's
/// `KeyboardEvent.code` for `key`, a script's source for `script`.
#[unsafe(no_mangle)]
pub fn reserve(n: usize) -> *mut u8 {
    with(|s| {
        s.input.resize(n, 0);
        s.input.as_mut_ptr()
    })
}
/// Show Rook's messages down to `level` (1 errors only, 5 everything);
/// warnings and up until this is called.
#[unsafe(no_mangle)]
pub fn trace(level: u32) {
    trace::show(level.min(5) as u8);
}
/// The tab's data folder (`dataFolder`).
const DATA: &str = "/rook";
/// Where the worker mounts Roblox's client packages: the data folder's
/// place for them.
#[unsafe(no_mangle)]
pub fn packages() -> *const i8 {
    with(|s| {
        s.text = CString::new(format!("{DATA}/content/packages")).unwrap();
        s.text.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub fn load() -> u32 {
    with(|s| {
        let content = std::sync::Arc::new(rook_content::Resolver::new(
            rook_engine::settings::content_config(true),
        ));
        // Roblox's own scripts for the player (camera, controls, character
        // sounds) and its GUI, from the packages the worker mounted.
        let core_scripts = match s.core {
            true => rook_engine::settings::core_scripts(Some(true), &content),
            false => None,
        };
        let (name, user) = s.player.take().unwrap_or(("Player1".into(), 1));
        let options = Options {
            chat_permissions: Some(rook_engine::ChatPermissions::solo(user)),
            wait_for_sounds: false,
            content: Some(content.clone()),
            core_scripts,
            ..Default::default()
        };
        s.content = Some(content);
        let place = std::mem::take(&mut s.input);
        // Each stage under its own name in the profile (`bootprofile` in
        // the page's query): where a big place's start goes.
        let mut server = {
            profiling::scope!("load: the place's file");
            DataModel::load_place(&place, &options).unwrap()
        };
        {
            profiling::scope!("load: the server starts");
            server.start();
        }
        let mut session = {
            profiling::scope!("load: the session");
            Session::new(server, options)
        };
        let player = {
            profiling::scope!("load: the player joins");
            let present: &[InputEvent] = match s.touch {
                true => &[InputEvent::TouchScreen],
                false => &[],
            };
            session.join_with(&name, user, present).unwrap()
        };
        assert_eq!(player, 0);
        let count =
            session.server().started_scripts() * 100 + session.client(0).unwrap().started_scripts();
        s.session = Some(session);
        count as u32
    })
}
/// The loaded place is played along with real time: its server goes on
/// while an avatar and what it wears download, instead of the step that
/// needs them holding up the page until they arrive.
#[unsafe(no_mangle)]
pub fn real_time() {
    with(|s| s.session.as_mut().unwrap().set_lockstep(false));
}
/// Loads the reserved bytes as a place that stands still: none of its
/// scripts start, nobody joins and no step runs. That is how a place is
/// when Roblox runs a task's script in it (Open Cloud's Luau execution),
/// so what [`ask`] finds here can be held against what Roblox finds there.
/// False when the bytes are no place.
#[unsafe(no_mangle)]
pub fn still() -> bool {
    with(|s| {
        let place = std::mem::take(&mut s.input);
        let options = Options {
            wait_for_sounds: false,
            ..Default::default()
        };
        s.still = DataModel::load_place(&place, &options).ok();
        s.still.is_some()
    })
}
/// Runs the reserved bytes as a script in the place [`still`] loaded, as
/// far as it gets without waiting, and returns what was logged: each entry
/// is a digit (0 a print, 1 info, 2 a warning, 3 an error) and the message,
/// and U+001E stands between entries, since a message can hold new lines.
#[unsafe(no_mangle)]
pub fn ask() -> *const i8 {
    with(|s| {
        let model = s.still.as_ref().expect("`still` loaded a place");
        let failure = match std::str::from_utf8(&s.input) {
            Ok(source) => model.run_extra_script(source).err(),
            Err(e) => Some(e.to_string()),
        };
        let mut entries: Vec<String> = model
            .take_log()
            .into_iter()
            .map(|entry| format!("{}{}", entry.kind as u8, entry.message))
            .collect();
        entries.extend(failure.map(|e| format!("3{e}")));
        s.text = CString::new(entries.join("\u{1e}").replace('\0', "")).unwrap();
        s.text.as_ptr().cast()
    })
}
/// Who plays the place loaded next: the Roblox user `id`, named by the
/// reserved bytes. Their characters wear that user's avatar. `Player1`,
/// user 1 (Roblox's own account), until this is called.
#[unsafe(no_mangle)]
pub fn player(id: f64) {
    with(|s| s.player = Some((String::from_utf8_lossy(&s.input).into_owned(), id as i64)))
}
/// Whether the place loaded next runs Roblox's CoreScripts (off until
/// this is called).
#[unsafe(no_mangle)]
pub fn core_scripts(on: bool) {
    with(|s| s.core = on)
}
/// A decoder worker calls only reserve, decode_asset and ptr. Its WASM
/// instance never mounts packages, loads a place or starts a session.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub fn decode_asset(kind: u32) -> usize {
    decoder::decode_asset(kind)
}

/// One allowance for every loader and every catch-up step through snapshot.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub fn begin_load_frame(micros: u32) {
    rook_content::begin_load_frame(micros);
}

/// The simulation worker reads these counters after generating the scene
/// packet, since taking the snapshot can request more content.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub fn load_stat(index: usize) -> f64 {
    rook_content::load_progress()[index] as f64
}

#[unsafe(no_mangle)]
pub fn step() {
    with(|s| s.session.as_mut().unwrap().step())
}
/// The key the reserved bytes name went down or up. A key Roblox has no
/// name for does nothing.
#[unsafe(no_mangle)]
pub fn key(down: bool) {
    with(|s| {
        let Some(code) = std::str::from_utf8(&s.input)
            .ok()
            .and_then(keys::roblox_key)
        else {
            return;
        };
        s.session.as_mut().unwrap().input(
            0,
            InputEvent::Key {
                code: code.into(),
                down,
            },
        )
    })
}
fn input(event: InputEvent) {
    with(|s| s.session.as_mut().unwrap().input(0, event))
}
/// The cursor is at this point, in canvas pixels from its top left.
#[unsafe(no_mangle)]
pub fn mouse_move(x: f32, y: f32) {
    input(InputEvent::MouseMove { x, y })
}
/// The mouse moved by this many pixels while the page holds it
/// ([`pointer`]).
#[unsafe(no_mangle)]
pub fn mouse_motion(dx: f32, dy: f32) {
    input(InputEvent::MouseMotion { dx, dy })
}
/// Button 1 (left), 2 (right) or 3 (middle) went down or up.
#[unsafe(no_mangle)]
pub fn mouse_button(button: u32, down: bool) {
    if let Ok(button @ 1..=3) = u8::try_from(button) {
        input(InputEvent::MouseButton { button, down })
    }
}
#[unsafe(no_mangle)]
pub fn mouse_cancel(button: u32) {
    if let Ok(button) = u8::try_from(button) {
        input(InputEvent::MouseCancel { button })
    }
}
/// Wheel steps; positive is forward.
#[unsafe(no_mangle)]
pub fn wheel(delta: f32) {
    input(InputEvent::Wheel { delta })
}
/// The player's device has a touch screen. Called before [`load`], the game
/// knows from its first script on, as on a phone.
#[unsafe(no_mangle)]
pub fn touch_screen() {
    with(|s| {
        s.touch = true;
        if let Some(session) = &mut s.session {
            session.input(0, InputEvent::TouchScreen);
        }
    })
}
/// The browser's finger `finger` went down (0), moved (1) or lifted (2) at
/// this point, in the same pixels as [`mouse_move`]. A finger on a device
/// that named no touch screen gives it one.
#[unsafe(no_mangle)]
pub fn touch(finger: i32, state: u32, x: f32, y: f32) {
    use rook_types::UserInputState;
    if !with(|s| s.touch) {
        touch_screen();
    }
    input(InputEvent::Touch {
        finger: finger.into(),
        state: match state {
            0 => UserInputState::Begin,
            1 => UserInputState::Change,
            2 => UserInputState::End,
            _ => UserInputState::Cancel,
        },
        x,
        y,
    })
}
fn with_pads(act: impl FnOnce(&mut Pads<u32>, &mut dyn FnMut(InputEvent))) {
    with(|s| {
        let State { pads, session, .. } = s;
        let session = session.as_mut().unwrap();
        act(pads, &mut |event| session.input(0, event));
    })
}
/// The browser lists a gamepad at `index`, by its USB ids, or zeros when
/// the browser keeps them.
#[unsafe(no_mangle)]
pub fn pad(index: u32, vendor: u32, product: u32) {
    use rook_engine::pads::{STUDIO_KEYS, kind};
    let kind = kind(vendor as u16, product as u16);
    with_pads(|pads, mut send| pads.connect(index, kind, STUDIO_KEYS.to_vec(), &mut send))
}
/// All of a gamepad's state, in the browser's order and signs ([`pads`]).
#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub fn pad_state(
    index: u32,
    focused: bool,
    down: u32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    left: f32,
    right: f32,
) {
    let state = pads::standard(down, [(x1, y1), (x2, y2)], [left, right]);
    with_pads(|pads, mut send| pads.report(&index, state, focused, &mut send))
}
#[unsafe(no_mangle)]
pub fn pad_left(index: u32) {
    with_pads(|pads, mut send| pads.disconnect(&index, &mut send))
}
/// The page gained or lost the keyboard.
#[unsafe(no_mangle)]
pub fn focus(focused: bool) {
    input(InputEvent::Focus { focused })
}
/// How the page should hold and show the mouse now, as the game asks: the
/// low byte 0 free, 1 held at the canvas's center, 2 held where it is; the
/// next byte the cursor, 0 hidden, 1 arrow, 2 pointing hand, 3 text beam,
/// 4 open hand, 5 closed hand.
#[unsafe(no_mangle)]
pub fn pointer() -> u32 {
    use rook_engine::{CursorLook, MouseLock, SystemCursor};
    with(|s| {
        let dm = s.session.as_ref().unwrap().client(0).unwrap();
        let lock = match dm.mouse_lock() {
            MouseLock::Free => 0,
            MouseLock::Center => 1,
            MouseLock::InPlace => 2,
        };
        let look = dm.cursor_look();
        // An image the page doesn't draw shows as the system cursor it
        // stands for, as Rook's window does while one loads.
        let look = look.stand_in().unwrap_or(look);
        let cursor = match look {
            CursorLook::Hidden => 0,
            CursorLook::System(SystemCursor::Arrow) | CursorLook::Image(_) => 1,
            CursorLook::System(SystemCursor::PointingHand) | CursorLook::DetectorHand => 2,
            CursorLook::System(SystemCursor::IBeam) => 3,
            CursorLook::System(SystemCursor::OpenHand) => 4,
            CursorLook::System(SystemCursor::ClosedHand) => 5,
        };
        lock | cursor << 8
    })
}
/// Mixes the next `frames` frames of what the player hears, at `rate`
/// frames a second, for [`heard`] to hand over. Called once for the steps
/// just run, so the sound keeps to the game's time. False when all of it
/// is silence, which the page needn't play.
#[unsafe(no_mangle)]
pub fn hear(rate: u32, frames: u32) -> bool {
    with(|s| {
        let dm = s.session.as_ref().unwrap().client(0).unwrap();
        let sound = match &mut s.sound {
            Some(sound) if sound.mixer.rate() == rate.max(1) => sound,
            sound => sound.insert(Sound {
                mixer: rook_audio::Mixer::new(rate),
                mixed: Vec::new(),
                heard: false,
            }),
        };
        let heard = dm.hears_anything();
        if heard || sound.heard {
            sound.mixer.sync(&dm.mix());
        }
        sound.heard = heard;
        sound.mixed.resize(frames as usize * 2, 0.0);
        sound.mixer.mix(&mut sound.mixed, 2);
        sound.mixed.iter().any(|sample| *sample != 0.0)
    })
}
/// The last [`hear`]'s frames: left and right interleaved, two floats a frame.
#[unsafe(no_mangle)]
pub fn heard() -> *const f32 {
    with(|s| {
        s.sound
            .as_ref()
            .map_or(std::ptr::null(), |sound| sound.mixed.as_ptr())
    })
}
/// The canvas's size in pixels, which prompts, the mouse ray and GUI layout
/// read. Until the page gives one, no ProximityPrompt shows.
#[unsafe(no_mangle)]
pub fn viewport(width: u32, height: u32) {
    with(|s| {
        s.view = (width, height);
        s.session
            .as_mut()
            .unwrap()
            .client_mut(0)
            .unwrap()
            .set_viewport(width, height)
    })
}
/// How many of the display's pixels the canvas has to each of the
/// page's (`devicePixelRatio`), the size [`viewport`] gives being in the
/// page's: small screen text is made at the display's pixels. 1 until the
/// page gives one.
#[unsafe(no_mangle)]
pub fn density(density: f32) {
    with(|s| {
        s.session
            .as_mut()
            .unwrap()
            .client_mut(0)
            .unwrap()
            .set_density(density)
    })
}
/// Runs the reserved bytes as a script, on the server or on the player's
/// client. Returns what stopped it from starting, or nothing.
#[unsafe(no_mangle)]
pub fn script(server: bool) -> *const i8 {
    with(|s| {
        let session = s.session.as_ref().unwrap();
        let model = if server {
            session.server()
        } else {
            session.client(0).unwrap()
        };
        let failure = match std::str::from_utf8(&s.input) {
            Ok(source) if server => model.run_extra_script(source).err(),
            Ok(source) => model.run_host_script(source).err(),
            Err(e) => Some(e.to_string()),
        };
        s.text = CString::new(failure.unwrap_or_default().replace('\0', "")).unwrap();
        s.text.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub fn controls() {
    with(|s| {
        s.session
            .as_ref()
            .unwrap()
            .client(0)
            .unwrap()
            .run_extra_script(include_str!("controls.luau"))
            .unwrap()
    })
}
fn drain(session: &Session) -> String {
    let mut out = String::new();
    for (id, m) in [
        ("server", session.server()),
        ("client", session.client(0).unwrap()),
    ] {
        for e in m.take_log() {
            out.push_str(&format!("{id} {:?} {}\n", e.kind, e.message));
        }
    }
    out
}
#[unsafe(no_mangle)]
pub fn logs() -> *const i8 {
    with(|s| {
        s.text = CString::new(drain(s.session.as_ref().unwrap()).replace('\0', "")).unwrap();
        s.text.as_ptr().cast()
    })
}
/// Time every scope Rook marks from now on, or stop and keep the times
/// for [`profile_text`].
#[unsafe(no_mangle)]
pub fn profile(on: bool) {
    profiling::record(on);
}
/// The scopes timed since [`profile`] last started: a line each of depth,
/// calls, microseconds and name, a parent before its callees and the
/// costliest of them first.
#[unsafe(no_mangle)]
pub fn profile_text() -> *const i8 {
    with(|s| {
        s.text = CString::new(profiling::report().replace('\0', "")).unwrap();
        s.text.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub fn position() {
    with(|s| {
        let session = s.session.as_ref().unwrap();
        for m in [session.server(), session.client(0).unwrap()] {
            m.run_extra_script(r#"
local p=game.Players.LocalPlayer or game.Players:GetPlayers()[1]
print("POS",tostring(p.Character.HumanoidRootPart.Position),tostring(p.Character.Humanoid:GetState()))
"#).unwrap();
        }
    })
}
/// The camera a frame draws through: the game's when a script drives it
/// (Roblox's own camera script does for a player), else the place's saved one.
fn camera(dm: &DataModel) -> rook_render::Camera {
    match dm.scripted_camera() {
        Some(view) => rook_render::Camera {
            position: view.cframe.position,
            rotation: view.cframe.rotation,
            fov_y: view.fov,
            focus: Some(view.focus),
        },
        None => rook_scene::initial_camera(rook_engine::SavedCamera::read(dm)),
    }
}
/// The next frame for the page, as `wire::Packet`'s bytes at `ptr`: the
/// whole scene the first time, then what changed since the frame before.
#[unsafe(no_mangle)]
pub fn snapshot() -> usize {
    with(|s| {
        let started = std::time::Instant::now();
        let dm = s.session.as_mut().unwrap().client_mut(0).unwrap();
        let camera = camera(dm);
        let (width, height) = s.view;
        let (install, changes) = match s.cache.as_mut() {
            Some(cache) => {
                cache.set_view(&camera, width, height);
                (None, cache.update(dm, camera.position))
            }
            None => {
                let content = s.content.clone().expect("a place is loaded");
                let found = rook_scene::Installed::find(&content);
                let (brdf_size, brdf) = found.brdf.unwrap_or_default();
                let install = wire::Install {
                    head: found.head,
                    surfaces: found.surfaces,
                    water: found.water,
                    brdf_size,
                    brdf,
                };
                let cache = s.cache.insert(rook_scene::SceneCache::for_data_model(
                    dm,
                    &content,
                    camera.position,
                ));
                cache.set_view(&camera, width, height);
                (Some(install), cache.whole())
            }
        };
        let found = started.elapsed();
        s.carried = carried(&changes);
        let mut frame = s.far.frame(&s.cache.as_ref().unwrap().scene, changes);
        mesh_lod::prepare(&mut frame);
        let packet = wire::Packet {
            camera,
            install,
            frame,
        };
        s.packet = rmp_serde::to_vec(&packet).expect("a frame is plain data");
        s.carried += &format!(
            " found {:.1} packed {:.1}",
            found.as_secs_f64() * 1e3,
            (started.elapsed() - found).as_secs_f64() * 1e3
        );
        s.packet.len()
    })
}
/// What a frame's changes carry, for the page's report of where a slow
/// frame's time and bytes went.
fn carried(changes: &rook_render::ToRender) -> String {
    use rook_render::SceneChange;
    let pixels = |images: &[(
        rook_render::ImageHash,
        std::sync::Arc<rook_content::decode::image::Image>,
    )]| {
        images
            .iter()
            .map(|(_, image)| image.mips.iter().map(Vec::len).sum::<usize>())
            .sum::<usize>()
    };
    let (changed, moved) = match &changes.change {
        SceneChange::None => (0, 0),
        SceneChange::Parts { changed, moved, .. } => (changed.len(), moved.len()),
        SceneChange::Full => (usize::MAX, 0),
    };
    format!(
        "images {} {} upgraded {} {} changed {} moved {} screen {} world {} places {} lights {}",
        changes.images.len(),
        pixels(&changes.images),
        changes.upgraded.len(),
        pixels(&changes.upgraded),
        changed as isize,
        moved,
        changes.gui.screen.as_ref().map_or(-1, |pieces| pieces
            .iter()
            .map(|piece| piece.len())
            .sum::<usize>() as isize),
        changes.gui.world.is_some(),
        changes.gui.places.len(),
        changes.lights.len(),
    )
}
/// What the last `snapshot` carried and what finding and packing it cost
/// (ms), as text.
#[unsafe(no_mangle)]
pub fn carried_text() -> *const i8 {
    with(|s| {
        s.text = CString::new(s.carried.clone()).unwrap();
        s.text.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub fn ptr() -> *const u8 {
    with(|s| s.packet.as_ptr())
}
#[unsafe(no_mangle)]
pub fn stats() -> *const i8 {
    with(|s| {
        let scene = &s.cache.as_ref().unwrap().scene;
        let debug = format!("{scene:?}").len();
        s.text = CString::new(format!(
            "parts {} stride {} meshes {} lights {} otherShapes {} debugBytes {}",
            scene.parts.len(),
            std::mem::size_of::<rook_render::PartInstance>(),
            scene.meshes.len(),
            scene.lights.len(),
            scene
                .parts
                .iter()
                .filter(|p| !rook_render::DrawShape::ALL.contains(&p.shape))
                .count(),
            debug
        ))
        .unwrap();
        s.text.as_ptr().cast()
    })
}
#[unsafe(no_mangle)]
pub fn assets() -> *const i8 {
    with(|s| {
        use rook_content::{Config, ContentRef, Loader, Resolver, Want};
        let mut config = Config::empty();
        config.folders.push("/pack".into());
        let mut loader = Loader::new(std::sync::Arc::new(Resolver::new(config)));
        loader.request_as(ContentRef::File("sample.mesh".into()), Want::Mesh);
        loader.request_as(ContentRef::File("sample.png".into()), Want::Texture(0));
        let mut out = String::new();
        for _ in 0..2 {
            for (ticket, reply) in loader.poll() {
                match reply {
                    Ok(file) => {
                        if let Some(m) = file.mesh {
                            out += &format!(
                                "mesh {} vertices {} indices; ",
                                m.positions.len(),
                                m.indices.len()
                            );
                        }
                        if let Some(i) = file.image {
                            out += &format!(
                                "texture {}x{} {:?} {:?}; ",
                                i.width,
                                i.height,
                                i.encoding,
                                &i.mips[0][..4]
                            );
                        }
                    }
                    Err(e) => out += &format!("ticket {ticket:?} error {e:?}"),
                }
            }
        }
        out += &format!("pending {}", loader.queue_size());
        s.text = CString::new(out).unwrap();
        s.text.as_ptr().cast()
    })
}
use std::sync::atomic::{AtomicBool, Ordering};
static DONE: AtomicBool = AtomicBool::new(false);
#[unsafe(no_mangle)]
pub fn job(op: u32) -> bool {
    if op == 1 {
        rayon::spawn(|| DONE.store(true, Ordering::SeqCst));
    }
    if op == 2 {
        rayon::yield_now();
    }
    DONE.load(Ordering::SeqCst)
}
#[unsafe(no_mangle)]
pub fn stress(op: u32) {
    with(|s| {
        let script = match op {
            0 => {
                "local function f() return 1 end for i=1,10000 do assert(pcall(f)) end print('ok',10000)"
            }
            1 => {
                "local function f() error('x',0) end for i=1,10000 do assert(not pcall(f)) end print('caught',10000)"
            }
            _ => {
                "local function f(n) if n==0 then return 0 end return 1+f(n-1) end print('depth',pcall(f,500))"
            }
        };
        s.session
            .as_ref()
            .unwrap()
            .client(0)
            .unwrap()
            .run_extra_script(script)
            .unwrap();
    })
}
