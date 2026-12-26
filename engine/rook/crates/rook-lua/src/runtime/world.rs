use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;

use crate::api::methods::characters::wrap::Solved;
use crate::runtime::log_history::LogHistory;
use crate::runtime::scheduler::{Clock, Queue, Scheduler};
use crate::runtime::signal::{ConnectionId, Signals};
use mlua::{Function, Table, Thread, Value as LuaValue};
use rook_dom::{Dom, InstanceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalBehavior {
    /// Handlers run when the signal fires (what `Default` means today).
    Immediate,
    /// Handlers run at the next resumption point.
    Deferred,
}

/// What a connection does when its signal fires.
#[derive(Debug, Clone)]
pub enum Handler {
    /// `Connect`/`Once`: call the function on a new thread.
    Call(Function),
    /// `Wait`: resume the waiting thread with the arguments.
    Resume(Thread),
}

/// How a resumed `wait` reports its result.
#[derive(Debug, Clone, Copy)]
pub enum WaitKind {
    /// `wait()`: returns elapsed time and `time()`.
    Legacy {
        since: f64,
    },
    /// `task.wait()`: returns elapsed time.
    Task {
        since: f64,
    },
    /// `delay`/`spawn`/`task.delay`: the job is a call, nothing to report.
    None,
    StreamTimeout(InstanceId, u64),
}

#[derive(Debug, Clone)]
pub enum Job {
    Resume {
        thread: Thread,
        args: Vec<LuaValue>,
        wait: WaitKind,
        /// The thread's wait generation this job resumes, if it is a timer.
        /// Resuming the thread another way starts a new generation, so an
        /// older timer for the same thread is dropped instead of resuming
        /// it a second time (`threads::claim_epoch`).
        epoch: Option<u64>,
    },
    /// Call a function on a new thread (`spawn`, `delay`, `task.delay` with a function).
    Call {
        func: Function,
        args: Vec<LuaValue>,
        /// `delay`/`spawn` pass elapsed time and `time()` to the function.
        legacy_since: Option<f64>,
    },
    /// Destroy an instance (`Debris:AddItem`).
    Destroy(InstanceId),
    /// Run a script that became runnable.
    Start(InstanceId),
    /// A Deferred-mode signal handler.
    Fire {
        connection: ConnectionId,
        handler: Handler,
        args: Vec<LuaValue>,
    },
    /// A copied Actor message delivered on the deferred queue.
    ActorMessage {
        connection: ConnectionId,
        func: Function,
        args: Vec<LuaValue>,
    },
}

/// A script's code as it came compiled from Roblox's packages.
#[derive(Debug, Clone)]
pub struct Compiled {
    pub code: std::sync::Arc<[u8]>,
    /// Runs as Roblox's own code (the CoreScripts), reaching members game
    /// scripts can't. The PlayerModule runs as a game script, as on
    /// Roblox, where developers may replace it.
    pub core: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    Output,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub kind: MessageType,
    pub message: String,
    /// `time()` when it was logged.
    pub time: f64,
    /// Wall-clock time when it was logged.
    pub wall: std::time::SystemTime,
    /// Where it came from, as Studio shows it: `Script:3` (the script's
    /// name and line).
    pub source: Option<String>,
}

/// `Workspace.Model.Script` and line 3 → `Script:3`.
pub(crate) fn short_source(chunk: &str, line: usize) -> String {
    let name = chunk.rsplit('.').next().unwrap_or(chunk);
    format!("{name}:{line}")
}

/// Input devices as the client sees them (UserInputService state).
#[derive(Debug, Default, Clone)]
pub struct InputState {
    /// Held keys, as `Enum.KeyCode` values.
    pub keys: FxHashSet<u32>,
    /// Mouse buttons 1-3 held.
    pub buttons: [bool; 3],
    /// Cursor position in pixels from the viewport's top left.
    pub mouse: (f32, f32),
    /// Cursor movement so far this frame: every motion event added up,
    /// back to zero when a client frame ends (`GetMouseDelta`).
    pub mouse_delta: (f32, f32),
    /// The local player's Mouse (`Player:GetMouse()`).
    pub mouse_object: Option<InstanceId>,
    /// The Mice `Equipped` passed for Tools the local character holds, by
    /// Tool: they act as the PlayerMouse does, and fire before it.
    pub tool_mice: Vec<(InstanceId, InstanceId)>,
    /// Gamepad1 to Gamepad8.
    pub gamepads: [crate::gamepads::Gamepad; crate::gamepads::GAMEPAD_SLOTS],
    /// What `GetLastInputType` answers; None until the first input, when
    /// it's Focus, as Studio's client starts.
    pub last_input_type: Option<rook_types::UserInputType>,
    /// The kind of pad `GetStringForKeyCode` and `GetImageForKeyCode`
    /// name keys after: the last one connected, kept after it goes.
    pub key_names: crate::gamepads::GamepadKind,
    /// Device sensor InputObjects returned by GetDevice* (Rook has no
    /// accelerometer or gyroscope hardware, so they sit at zero).
    pub device_acceleration: Option<InstanceId>,
    pub device_gravity: Option<InstanceId>,
    pub device_rotation: Option<InstanceId>,
    /// VirtualInput objects made by CreateVirtualInput, with their target
    /// LayerCollector (None: the main viewport).
    pub virtual_inputs: FxHashMap<InstanceId, Option<InstanceId>>,
    pub virtual_touches: FxHashMap<InstanceId, BTreeMap<i64, (f32, f32)>>,
    /// VR touchpad modes a script set for the left and right pads, as
    /// `Enum.VRTouchpadMode` values.
    pub vr_touchpad_modes: [Option<u32>; 2],
    /// Input queued by VirtualInput objects for the engine's next frame.
    pub virtual_events: Vec<crate::virtual_input::VirtualInputEvent>,
    /// The values a script last set each HapticService motor to, by
    /// (UserInputType, VibrationMotor) values.
    pub haptic_motors: FxHashMap<(u32, u32), Vec<LuaValue>>,
    /// HapticEffect waveform keys and playbacks, by effect.
    pub(crate) haptics: crate::haptics::Haptics,
    pub(crate) modifiers: FxHashMap<InstanceId, u8>,
    pub(crate) active_actions: FxHashSet<InstanceId>,
}

impl InputState {
    /// Drop what is kept about `id`, which is being freed.
    pub fn forget(&mut self, id: InstanceId) {
        for pad in &mut self.gamepads {
            pad.forget(id);
        }
        self.virtual_inputs.remove(&id);
        for (finger, (x, y)) in self.virtual_touches.remove(&id).unwrap_or_default() {
            self.virtual_events
                .push(crate::virtual_input::VirtualInputEvent::Touch {
                    finger: (id, finger),
                    state: rook_types::UserInputState::End,
                    x,
                    y,
                });
        }
        self.haptics.forget(id);
        self.modifiers.remove(&id);
        self.active_actions.remove(&id);
        for slot in [
            &mut self.device_acceleration,
            &mut self.device_gravity,
            &mut self.device_rotation,
        ] {
            slot.take_if(|s| *s == id);
        }
    }

    /// Whether any gamepad is connected (`GamepadEnabled`).
    pub fn any_gamepad(&self) -> bool {
        self.gamepads.iter().any(|p| p.connected)
    }
}

/// A visual effect's or adornment's method a script called: what the
/// renderer applies besides properties.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectCall {
    Emit(u32),
    /// `ParticleEmitter:Clear()`, `Trail:Clear()`,
    /// `WireframeHandleAdornment:Clear()`.
    Clear,
    TextureOffset(f32),
    /// A line a WireframeHandleAdornment's `AddLine`, `AddLines` or
    /// `AddPath` added, in its CFrame's axes.
    Line(glam::Vec3, glam::Vec3),
    Text {
        point: glam::Vec3,
        text: String,
        size: f32,
    },
}

/// What scripts did to a Sound that isn't a property (see
/// `api/methods/audio/sound.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoundControl {
    /// Where `Play` starts: the last `TimePosition` a script set, or 0
    /// after `Stop`.
    pub start: f64,
    /// Loops since the last `Play` (`DidLoop`'s count).
    pub loops: u32,
}

/// The audio API's script state (`api/methods/audio/audio_api.rs`).
#[derive(Debug, Default)]
pub struct AudioState {
    /// The graph's instances. Interior mutability, as `Dom`'s defaults
    /// cache: property reads, which borrow the world to read, bring it
    /// up to date.
    pub graph: std::cell::RefCell<crate::audio_api::GraphNodes>,
    /// AudioAnalyzers' last spectra, written by the engine on clients.
    pub spectra: FxHashMap<InstanceId, Vec<f32>>,
    /// AudioPlayers' loaded audio, written by the engine when a file loads
    /// or changes (`AudioPlayer:GetWaveformAsync`).
    pub waveforms: FxHashMap<InstanceId, std::sync::Arc<rook_content::decode::audio::Audio>>,
    pub files:
        FxHashMap<rook_content::ContentRef, std::sync::Arc<rook_content::decode::audio::Audio>>,
    pub shown: FxHashMap<InstanceId, rook_content::ContentRef>,
    pub built_in: Option<std::sync::Arc<rook_content::Resolver>>,
    pub streams: crate::audio_api::Streams,
    /// `AudioPlayer:Play(atTime)` and `Stop(atTime)` calls waiting for
    /// their time.
    pub scheduled: Vec<Scheduled>,
    /// The last id a scheduled call returned.
    pub next_action: i64,
    /// The connected Wires as of the last dispatched change, for
    /// `WiringChanged` (`audio_api::wiring`).
    pub wiring: std::cell::RefCell<Option<Vec<crate::audio_api::Wiring>>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scheduled {
    pub id: i64,
    pub player: InstanceId,
    pub play: bool,
    /// On the DataModel's clock (`SoundService:GetMixerTime`).
    pub at: f64,
}

/// Where 3D sounds are heard from (`SoundService:SetListener`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Listener {
    /// `Workspace.CurrentCamera`.
    #[default]
    Camera,
    CFrame(rook_types::CFrame),
    /// The part's position, facing as the camera does (Inference).
    ObjectPosition(InstanceId),
    ObjectCFrame(InstanceId),
}

/// ModuleScripts' `require` state.
#[derive(Debug, Default)]
pub(crate) struct ModuleState {
    /// `require` results, by ModuleScript.
    pub(crate) results: FxHashMap<InstanceId, mlua::RegistryKey>,
    pub(crate) failed: FxHashMap<InstanceId, &'static str>,
    /// Modules currently loading, with the thread running each body: a
    /// require from that thread is a cycle, one from another thread waits.
    pub(crate) loading: FxHashMap<InstanceId, mlua::Thread>,
    /// Threads waiting for a module another thread is loading.
    pub(crate) waiting: FxHashMap<InstanceId, Vec<mlua::Thread>>,
    pub(crate) quiet: FxHashSet<InstanceId>,
}

/// A script's `Player:Kick` request, carried out by the session host on the
/// next server frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KickRequest {
    pub player: InstanceId,
    pub message: Option<String>,
}

const LOG_LIMIT: usize = 64 << 20;

#[derive(Debug)]
pub(crate) struct SensorSample {
    pub(crate) frame: u64,
    pub(crate) pose: Option<rook_types::CFrame>,
    pub(crate) search: [Option<rook_types::Value>; 2],
}

/// Everything a DataModel's scripts can reach.
#[derive(Debug)]
pub struct World {
    pub dom: Dom,
    pub signals: Signals<Handler>,
    pub scheduler: Scheduler<Job>,
    pub(crate) written_game_time: Option<(f64, f64)>,
    pub(crate) sensor_samples: FxHashMap<InstanceId, SensorSample>,
    pub(crate) cage_solves: FxHashMap<InstanceId, Solved>,
    pub signal_behavior: SignalBehavior,
    /// Whether this DataModel is a client (RunService:IsClient).
    pub is_client: bool,
    /// Keyboard and mouse state (clients only).
    pub input: InputState,
    /// Remote calls waiting for the session to deliver them.
    pub outbox: Vec<(u64, crate::net::RemoteMessage)>,
    pub(crate) outbox_bytes: usize,
    pub(crate) telling_error: bool,
    pub(crate) present_tags: rustc_hash::FxHashSet<String>,
    pub(crate) queued_events:
        Option<std::sync::Arc<std::sync::Mutex<dyn crate::net::QueuedEvents>>>,
    pub message_limit: usize,
    pub unreliable_limit: usize,
    /// `Player:Kick` calls waiting for the session host.
    pub kick_requests: Vec<KickRequest>,
    /// Tools a client's scripts moved between its player's Backpack and
    /// character, or dropped, for the server to repeat.
    pub(crate) tool_moves: Vec<crate::api::methods::tools::ToolMove>,
    pub(crate) gripless_tools: rustc_hash::FxHashSet<InstanceId>,
    /// Tool activations that fired here, for the other side to fire.
    pub(crate) tool_activations: Vec<crate::api::methods::tools::Activation>,
    /// ProximityPrompts shown and held here (clients only).
    pub(crate) prompts: crate::api::methods::prompts::Prompts,
    /// ContentProvider requests waiting for the engine to resolve them.
    pub content: crate::api::methods::content::preload::ContentRequests,
    pub assets: crate::api::methods::content::assets::AssetRequests,
    /// Web requests waiting for the engine to send them.
    pub web: crate::api::methods::web::requests::WebRequests,
    pub(crate) captures: crate::api::methods::web::capture::Captures,
    /// What each TextFilterResult holds.
    pub(crate) filter_results: FxHashMap<InstanceId, crate::api::methods::web::filtering::Filtered>,
    pub(crate) translated_results:
        FxHashMap<InstanceId, crate::api::methods::web::filtering::Translated>,
    /// The physics world. Scripts query it (raycasts, regions), which
    /// brings it up to date with the DOM first, so it lives here with the
    /// DOM. Each side steps what it owns (`characters::ownership`).
    pub physics: rook_physics::Physics,
    /// GUI layout. Scripts read it (`AbsoluteSize` and the like), which
    /// lays out again first when GUI changed, so it lives here too.
    pub gui: rook_gui::Gui,
    /// UIDragDetector functions and the active drag.
    pub(crate) drag_detectors: crate::api::methods::gui::drag::DragDetectors,
    /// DragDetector functions and active world drags.
    pub(crate) world_drags: crate::api::methods::world_drag::WorldDrag,
    /// UIGridStyleLayouts with a custom sort function and the input they
    /// last sorted.
    pub(crate) layout_sorts: crate::api::methods::gui::layouts::LayoutSorts,
    /// Legacy Dialogs' current players, per Dialog.
    pub(crate) dialogs: crate::api::methods::gui::dialog::Dialogs,
    /// Path2D control points, by instance.
    pub(crate) paths: crate::api::methods::gui::path2d::Paths,
    /// FloatCurve keys, by instance.
    pub(crate) float_curves: crate::api::methods::animation::float_curve::FloatCurves,
    /// MarkerCurve markers, by instance.
    pub(crate) marker_curves: crate::api::methods::animation::marker_curve::MarkerCurves,
    /// RotationCurve keys, by instance.
    pub(crate) rotation_curves: crate::api::methods::animation::rotation_curve::RotationCurves,
    /// ValueCurve keys, by instance.
    pub(crate) value_curves: crate::api::methods::animation::value_curve::ValueCurves,
    pub(crate) composite_value_curves:
        crate::api::methods::animation::composite_value_curve::CompositeValueCurves,
    /// Threads waiting for an invoke's reply, by call id.
    pub(crate) pending_calls: FxHashMap<u64, Thread>,
    pub(crate) next_call: u64,
    /// Last wait generation handed to a thread (`threads::next_epoch`).
    pub(crate) resume_epoch: u64,
    pub log: Vec<LogEntry>,
    pub(crate) log_bytes: usize,
    pub(crate) loggers: FxHashSet<InstanceId>,
    pub(crate) listings: FxHashMap<InstanceId, crate::api::methods::web::pages::Listing>,
    /// Script-visible history survives the host draining its output queue.
    pub(crate) history: LogHistory,
    /// Calls to Roblox members Rook has no implementation of, by `Class.Member`.
    pub unimplemented: BTreeMap<String, u64>,
    /// Calls to inert members (accepted and ignored), by `Class.Member`.
    pub inert: BTreeMap<String, u64>,
    /// Threads that ended with an error.
    pub errors: u64,
    pub(crate) modules: ModuleState,
    /// Luau bytecode for scripts that came without source (Roblox's own
    /// packages: see `rook_formats::compiled_scripts`), run in its place.
    pub bytecode: FxHashMap<InstanceId, Compiled>,
    /// The folder of CoreScripts `ScriptContext:AddCoreScriptLocal`
    /// starts from, outside the DataModel (clients running Roblox's
    /// CoreScripts).
    pub core_scripts: Option<InstanceId>,
    /// `UserSettings()`, outside the DataModel: the engine fills it from
    /// the player's saved settings (`crate::user_settings`).
    pub user_settings: Option<InstanceId>,
    /// Rook's own `RookOutputDevice` setting changed: it has no property
    /// for the journal to note (`crate::user_settings::set_output_device`).
    pub output_device_chosen: bool,
    /// The machine's output devices, as the window listed them when the
    /// game started; empty where nothing plays sound.
    pub output_devices: rook_audio::OutputDevices,
    /// Fast flags by full name (`FFlagX`, `DFIntY`), as Studio last
    /// downloaded them, for CoreScripts' `DefineFastFlag` and the like.
    pub fast_flags: std::sync::Arc<FxHashMap<String, String>>,
    /// Flags scripts defined that Studio has no value for, with their
    /// defaults.
    pub(crate) defined_flags: FxHashMap<String, String>,
    /// LocalizationTables' entries, parsed from `Contents`, with the JSON
    /// they were parsed from so a replicated change is noticed.
    pub(crate) localization: FxHashMap<
        InstanceId,
        (
            String,
            std::rc::Rc<Vec<crate::api::methods::localization::Entry>>,
        ),
    >,
    /// Each Translator's table (`None`: the game's tables, for one from
    /// LocalizationService).
    pub(crate) translators: FxHashMap<InstanceId, Option<InstanceId>>,
    /// `Enum.CoreGuiType`s scripts turned off with `SetCoreGuiEnabled`.
    pub(crate) core_gui_disabled: FxHashSet<&'static str>,
    /// Movement modes registered with each PlayerScripts, by kind
    /// (`player_scripts::KINDS`), as enum values.
    pub(crate) movement_modes: FxHashMap<(InstanceId, usize), Vec<u32>>,
    pub(crate) styles: crate::styles::Styles,
    /// Set while StyleSheets style a frame: their property writes are
    /// dispatched once when the restyle finishes, not as each writes.
    pub(crate) suppress_signals: bool,
    pub(crate) dispatched: Option<Vec<std::ops::Range<u64>>>,
    /// Running scripts and the environment each runs in, so they don't
    /// start twice and stopping one can find its threads.
    pub(crate) started: FxHashMap<InstanceId, Table>,
    pub(crate) ran: FxHashSet<InstanceId>,
    /// Whether scripts start as they get where they run: from the moment
    /// the DataModel starts its own.
    pub runs_scripts: bool,
    /// Scripts a change made runnable that haven't run yet.
    pub(crate) starting: FxHashSet<InstanceId>,
    /// How many scripts are starting inside one another now.
    pub(crate) nested_starts: u32,
    /// Whether any script has been stopped, so threads are only checked for
    /// a stopped owner once there can be one.
    pub(crate) any_stopped: bool,
    pub(crate) any_sandboxed: bool,
    /// Sounds' and AudioPlayers' script state, for those a script has
    /// played or seeked.
    pub sounds: FxHashMap<InstanceId, SoundControl>,
    pub listener: Listener,
    /// Sounds given to `SoundService:PlayLocalSound`, for the engine to
    /// play once.
    pub local_sounds: Vec<InstanceId>,
    pub audio: AudioState,
    /// Effect methods called since the renderer last took them, in order.
    pub effect_calls: Vec<(InstanceId, EffectCall)>,
    pub wire_lines: FxHashMap<InstanceId, Vec<[glam::Vec3; 2]>>,
    /// Players that have had a character, whose next spawns reset their
    /// PlayerGui.
    pub(crate) spawned: FxHashSet<InstanceId>,
    pub(crate) reloaded: FxHashSet<InstanceId>,
    /// Builds R15 bodies from Roblox's rig file; the engine sets it on
    /// servers. Without it, characters are R6, which Rook builds itself.
    pub rigs: Option<crate::api::methods::characters::RigSource>,
    /// Builds characters' `Animate` and `Health` scripts from Roblox's client
    /// packages; the engine sets it on servers. Without it, characters
    /// get none.
    pub default_scripts: Option<crate::api::methods::characters::DefaultScripts>,
    /// Players' looks from the avatar API; the rest have the default look.
    pub(crate) avatars: FxHashMap<InstanceId, crate::api::methods::characters::Avatar>,
    /// Players whose look is still on its way, whose first spawn waits.
    pub avatars_pending: FxHashSet<InstanceId>,
    /// Characters' avatar assets loading and put on.
    pub(crate) looks: crate::api::methods::characters::Looks,
    /// Players whose clients simulate their characters (a server's).
    pub client_players: FxHashSet<InstanceId>,
    /// What this client's server made it the owner of (a client's).
    pub owned_here: crate::OwnedHere,
    /// Picks spawns and spots on them.
    pub(crate) spawn_random: crate::types::random::LRandom,
    /// PlayerGuis' `SetTopbarTransparency`, for those a script set.
    pub(crate) topbar_transparency: FxHashMap<InstanceId, f32>,
    /// Humanoids' walks and disabled states.
    pub(crate) movement: crate::api::methods::characters::movement::Movement,
    /// Who sits in which seat.
    pub(crate) seats: crate::api::methods::characters::seats::Seats,
    /// Cameras moving by `Camera:Interpolate`.
    pub(crate) interpolations:
        FxHashMap<InstanceId, crate::api::methods::camera::moves::Interpolation>,
    /// Scriptable cameras' `SetRoll`, in radians, for those a script rolled.
    pub(crate) camera_rolls: FxHashMap<InstanceId, f32>,
    /// Animators' tracks and the clips they play.
    pub(crate) animation: crate::animation::Animations,
    /// Path state for the paths PathfindingService has made.
    pub(crate) navigation: rook_navigation::Navigation,
    pub(crate) navigation_waiting: FxHashMap<rook_navigation::Ticket, Job>,
    /// CollectionService collections created in this DataModel.
    pub(crate) collections: crate::api::methods::instances::collections::Collections,
    /// RunService fixed-step bindings and client prediction modes.
    pub(crate) run_service: crate::api::methods::run_service::RunServiceState,
    /// Actor message bindings, keyed by Actor instance.
    pub(crate) actors: crate::api::methods::actors::Actors,
    /// `Model:AddPersistentPlayer` lists, by Model instance, in add order.
    pub(crate) persistent_players: FxHashMap<InstanceId, Vec<InstanceId>>,
    /// ScriptContext coverage collection state.
    pub(crate) coverage: crate::api::methods::script_context::Coverage,
    /// GuiService's native UI state (client DataModels).
    pub(crate) gui_service: crate::api::methods::gui::service::State,
    pub(crate) direct_chat_requests: rustc_hash::FxHashMap<InstanceId, InstanceId>,
    /// DigitsRigDescription finger controls set by scripts.
    pub(crate) digits: crate::api::methods::characters::rig_descriptions::DigitsState,
    /// JointsService's join-after-move preview and created joints.
    pub(crate) joints_service: crate::api::methods::physics::joints_service::State,
    /// Controller button binds and held-button state.
    pub(crate) controllers: crate::api::methods::controller::Controllers,
    /// Legacy CustomEvent values and receiver Source state.
    pub(crate) custom_events: crate::api::methods::instances::custom_events::CustomEvents,
    /// CustomLog open paths and handles.
    pub(crate) custom_logs: crate::api::methods::custom_logs::CustomLogs,
    /// ProceduralModel dirty queue, generator depth and generated folder
    /// primary parts.
    pub(crate) procedural_models: crate::api::methods::procedural_models::ProceduralModels,
    pub(crate) functional_tests: crate::api::methods::core::functional_test::FunctionalTests,
    pub(crate) model_turns: crate::api::methods::physics::models::ModelTurns,
    /// Where CustomLog writes its files; set by the host from the data folder.
    pub logs_dir: Option<std::path::PathBuf>,
    /// `ReplicatedFirst:RemoveDefaultLoadingScreen` was called on this
    /// DataModel; local to it, not replicated.
    pub default_loading_screen_removed: bool,
    /// Each ServerReplicator (server) or ClientReplicator (client) by its
    /// instance, with the Player it serves; absent when torn down or not
    /// yet assigned. `NetworkReplicator:GetPlayer` reads this.
    pub network_replicators: FxHashMap<InstanceId, Option<InstanceId>>,
    /// Per-session encryption keys held by the server, by connected Player.
    pub session_keys: FxHashMap<InstanceId, [u8; 32]>,
    /// This client's session encryption key (None on a server).
    pub session_key: Option<[u8; 32]>,
    /// Nonce counter for `NetworkServer:EncryptStringForPlayerId`.
    pub session_nonce: u64,
    pub join_data: FxHashMap<InstanceId, Table>,
    pub(crate) player_focus: crate::api::methods::characters::Focuses,
    pub(crate) stream_requests: crate::api::methods::characters::StreamRequests,
    /// Terrain material slots a script configured, by Terrain.
    pub(crate) material_slots: crate::api::methods::terrain::MaterialSlots,
    pub(crate) stats: crate::api::methods::core::stats::Stats,
    timed_destroys: FxHashSet<InstanceId>,
}

/// SpawnLocation, which the DOM indexes so a respawn needn't walk
/// Workspace.
pub(crate) fn spawn_class() -> rook_reflection::ClassId {
    static CLASS: std::sync::LazyLock<rook_reflection::ClassId> = std::sync::LazyLock::new(|| {
        (rook_reflection::database().class_by_name("SpawnLocation"))
            .expect("SpawnLocation")
            .id
    });
    *CLASS
}

impl World {
    pub fn new(mut dom: Dom, clock: Clock) -> Self {
        dom.track_class(spawn_class());
        dom.track_class(crate::audio_api::wire_class());
        let custom_events = crate::api::methods::instances::custom_events::tracked(&mut dom);
        let procedural_models = crate::api::methods::procedural_models::tracked(&mut dom);
        let composite_value_curves =
            crate::api::methods::animation::composite_value_curve::CompositeValueCurves::loaded(
                &dom,
            );
        let float_curves = crate::api::methods::animation::float_curve::FloatCurves::loaded(&dom);
        let wiring = crate::audio_api::wiring_now(&dom);
        Self {
            dom,
            signals: Signals::default(),
            scheduler: Scheduler::new(clock),
            written_game_time: None,
            sensor_samples: FxHashMap::default(),
            cage_solves: FxHashMap::default(),
            signal_behavior: SignalBehavior::Immediate,
            is_client: false,
            input: InputState::default(),
            outbox: Vec::new(),
            queued_events: None,
            outbox_bytes: 0,
            present_tags: Default::default(),
            telling_error: false,
            message_limit: crate::net::MESSAGE_LIMIT,
            unreliable_limit: crate::net::UNRELIABLE_LIMIT,
            kick_requests: Vec::new(),
            tool_moves: Vec::new(),
            gripless_tools: Default::default(),
            tool_activations: Vec::new(),
            prompts: Default::default(),
            content: Default::default(),
            assets: Default::default(),
            web: Default::default(),
            captures: Default::default(),
            filter_results: FxHashMap::default(),
            translated_results: FxHashMap::default(),
            physics: rook_physics::Physics::new(),
            gui: rook_gui::Gui::default(),
            drag_detectors: Default::default(),
            world_drags: Default::default(),
            layout_sorts: Default::default(),
            dialogs: Default::default(),
            paths: Default::default(),
            float_curves,
            marker_curves: Default::default(),
            rotation_curves: Default::default(),
            value_curves: Default::default(),
            composite_value_curves,
            pending_calls: FxHashMap::default(),
            next_call: 0,
            resume_epoch: 0,
            log: Vec::new(),
            log_bytes: 0,
            history: LogHistory::default(),
            loggers: FxHashSet::default(),
            listings: FxHashMap::default(),
            unimplemented: BTreeMap::new(),
            inert: BTreeMap::new(),
            errors: 0,
            modules: ModuleState::default(),
            bytecode: FxHashMap::default(),
            core_scripts: None,
            user_settings: None,
            output_device_chosen: false,
            output_devices: rook_audio::OutputDevices::default(),
            fast_flags: Default::default(),
            defined_flags: FxHashMap::default(),
            localization: FxHashMap::default(),
            translators: FxHashMap::default(),
            core_gui_disabled: FxHashSet::default(),
            movement_modes: FxHashMap::default(),
            styles: Default::default(),
            suppress_signals: false,
            dispatched: None,
            started: FxHashMap::default(),
            ran: FxHashSet::default(),
            runs_scripts: false,
            starting: FxHashSet::default(),
            nested_starts: 0,
            any_stopped: false,
            any_sandboxed: false,
            sounds: FxHashMap::default(),
            listener: Listener::Camera,
            local_sounds: Vec::new(),
            audio: AudioState {
                wiring: std::cell::RefCell::new(Some(wiring)),
                ..AudioState::default()
            },
            effect_calls: Vec::new(),
            wire_lines: FxHashMap::default(),
            spawned: FxHashSet::default(),
            reloaded: FxHashSet::default(),
            rigs: None,
            default_scripts: None,
            avatars: FxHashMap::default(),
            avatars_pending: FxHashSet::default(),
            looks: Default::default(),
            client_players: FxHashSet::default(),
            owned_here: crate::OwnedHere::default(),
            // A fixed seed: runs repeat exactly.
            spawn_random: crate::types::random::LRandom::new(1),
            topbar_transparency: FxHashMap::default(),
            movement: Default::default(),
            seats: Default::default(),
            interpolations: FxHashMap::default(),
            camera_rolls: FxHashMap::default(),
            animation: Default::default(),
            navigation: Default::default(),
            navigation_waiting: Default::default(),
            collections: Default::default(),
            run_service: Default::default(),
            actors: Default::default(),
            persistent_players: FxHashMap::default(),
            coverage: Default::default(),
            gui_service: Default::default(),
            direct_chat_requests: Default::default(),
            digits: Default::default(),
            joints_service: Default::default(),
            controllers: Default::default(),
            custom_events,
            custom_logs: Default::default(),
            procedural_models,
            functional_tests: Default::default(),
            model_turns: Default::default(),
            logs_dir: None,
            default_loading_screen_removed: false,
            network_replicators: FxHashMap::default(),
            session_keys: FxHashMap::default(),
            session_key: None,
            session_nonce: 0,
            join_data: FxHashMap::default(),
            player_focus: Default::default(),
            stream_requests: Default::default(),
            material_slots: Default::default(),
            stats: Default::default(),
            timed_destroys: FxHashSet::default(),
        }
    }

    pub(crate) fn destroy_after(&mut self, id: InstanceId, seconds: f64) {
        self.timed_destroys.insert(id);
        self.scheduler
            .schedule(Queue::Task, seconds, Job::Destroy(id));
    }

    pub(crate) fn take_timed_destroy(&mut self, id: InstanceId) -> bool {
        self.timed_destroys.remove(&id)
    }

    pub(crate) fn push_remote(&mut self, message: crate::net::RemoteMessage) {
        self.outbox.push((self.dom.journal().end(), message));
    }

    pub fn push_log(&mut self, kind: MessageType, message: String) {
        self.push_log_from(kind, message, None);
    }

    pub fn push_log_from(&mut self, kind: MessageType, message: String, source: Option<String>) {
        self.push_log_with(kind, message, source, None);
    }

    pub(crate) fn push_log_with(
        &mut self,
        kind: MessageType,
        message: String,
        source: Option<String>,
        fields: Option<Table>,
    ) {
        let entry = self.log_entry(kind, message, source);
        if self.log_is_full(&entry) {
            return;
        }
        self.history.push(entry.clone(), fields);
        self.log.push(entry);
    }

    pub fn waiting_calls(&self) -> usize {
        self.pending_calls.len()
    }

    fn log_is_full(&mut self, entry: &LogEntry) -> bool {
        if self.log_bytes > LOG_LIMIT {
            return true;
        }
        self.log_bytes += entry.message.len() + size_of::<LogEntry>();
        if self.log_bytes <= LOG_LIMIT {
            return false;
        }
        let message = format!("The output is over {LOG_LIMIT} bytes: the rest of it is dropped");
        let entry = self.log_entry(MessageType::Warning, message, None);
        self.log.push(entry);
        true
    }

    pub(crate) fn push_error_rows(
        &mut self,
        text: String,
        source: Option<String>,
        rows: impl IntoIterator<Item = (MessageType, String)>,
        mut fields: Option<Table>,
    ) {
        let entry = self.log_entry(MessageType::Error, text, source);
        if self.log_is_full(&entry) {
            return;
        }
        for (kind, message) in rows {
            let row = LogEntry {
                kind,
                message,
                time: entry.time,
                wall: entry.wall,
                source: entry.source.clone(),
            };
            self.history.push(row, fields.take());
        }
        self.log.push(entry);
    }

    fn log_entry(&self, kind: MessageType, message: String, source: Option<String>) -> LogEntry {
        LogEntry {
            kind,
            message,
            time: self.scheduler.now(),
            wall: std::time::SystemTime::now(),
            source,
        }
    }

    /// The instances the runtime holds outside the tree, as a script's
    /// handle does: what it still uses later (see `collect.rs`).
    pub(crate) fn held(&self) -> FxHashSet<InstanceId> {
        let listened = match self.listener {
            Listener::ObjectPosition(id) | Listener::ObjectCFrame(id) => Some(id),
            Listener::Camera | Listener::CFrame(_) => None,
        };
        self.translators
            .values()
            .flatten()
            .copied()
            .chain(listened)
            .chain(self.input.mouse_object)
            .chain(self.audio.scheduled.iter().map(|s| s.player))
            .chain(self.local_sounds.iter().copied())
            .chain(self.animation.tracks.iter().filter_map(|(&id, t)| {
                (t.poses() && !self.dom.is_destroyed(t.animator)).then_some(id)
            }))
            .chain(self.effect_calls.iter().map(|(id, _)| *id))
            .chain(self.input.tool_mice.iter().map(|&(_, mouse)| mouse))
            .chain(
                (self.tool_moves.iter())
                    .flat_map(|m| [Some(m.tool), Some(m.parent), m.grip].into_iter().flatten()),
            )
            .chain(self.tool_activations.iter().map(|a| a.tool))
            .chain(self.prompts.held())
            .chain(self.translated_results.values().map(|t| t.source))
            .chain(self.movement.held())
            .chain(
                self.gui_service
                    .held()
                    .into_iter()
                    .filter(|&id| !self.dom.is_destroyed(id)),
            )
            .collect()
    }

    pub fn note_effect(&mut self, id: InstanceId, call: EffectCall) {
        match call {
            EffectCall::Line(from, to) => self.wire_lines.entry(id).or_default().push([from, to]),
            EffectCall::Clear => {
                self.wire_lines.remove(&id);
            }
            _ => {}
        }
        self.effect_calls.push((id, call));
    }

    /// Drop what the runtime keeps about `id`, which is being freed.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.forget_keeping_scripts(id);
        self.started.remove(&id);
        self.ran.remove(&id);
        self.timed_destroys.remove(&id);
    }

    /// Drop runtime state about a leaving player or character while its
    /// scripts remain registered, so destroying it stops them normally.
    pub(crate) fn forget_keeping_scripts(&mut self, id: InstanceId) {
        self.wire_lines.remove(&id);
        self.listings.remove(&id);
        self.filter_results.remove(&id);
        self.translated_results.remove(&id);
        self.prompts.forget(id);
        self.modules.results.remove(&id);
        self.modules.failed.remove(&id);
        self.modules.loading.remove(&id);
        self.modules.waiting.remove(&id);
        self.modules.quiet.remove(&id);
        self.bytecode.remove(&id);
        self.localization.remove(&id);
        self.translators.remove(&id);
        self.movement_modes.retain(|(m, _), _| *m != id);
        self.sensor_samples.remove(&id);
        self.cage_solves.remove(&id);
        self.sounds.remove(&id);
        self.audio.spectra.remove(&id);
        self.audio.waveforms.remove(&id);
        self.audio.streams.forget(id);
        self.spawned.remove(&id);
        self.reloaded.remove(&id);
        self.avatars.remove(&id);
        self.avatars_pending.remove(&id);
        self.looks.forget(id);
        self.client_players.remove(&id);
        self.physics.forget_network_owner(id);
        self.topbar_transparency.remove(&id);
        self.interpolations.remove(&id);
        self.camera_rolls.remove(&id);
        self.movement.forget(id);
        self.seats.forget(id);
        self.styles.forget(id);
        self.drag_detectors.forget(id);
        let forgotten = self.world_drags.forget(id);
        for part in forgotten.anchored {
            if self.dom.get(part).is_some() && !self.dom.is_destroyed(part) {
                let _ =
                    self.dom
                        .set_property_by_name(part, "Anchored", rook_types::Value::Bool(false));
            }
        }
        for part in forgotten.reseat {
            if self.dom.get(part).is_some() && !self.dom.is_destroyed(part) {
                let _ = rook_physics::joints::reseat(&mut self.dom, part);
            }
        }
        for joint in forgotten.joints {
            if self.dom.get(joint).is_some() && !self.dom.is_destroyed(joint) {
                let _ =
                    self.dom
                        .set_property_by_name(joint, "Enabled", rook_types::Value::Bool(true));
            }
        }
        self.layout_sorts.forget(id);
        self.paths.forget(id);
        self.float_curves.forget(id);
        self.marker_curves.forget(id);
        self.rotation_curves.forget(id);
        self.value_curves.forget(id);
        self.composite_value_curves.forget(id);
        for dialog in self.dialogs.forget(id) {
            if dialog != id && self.dom.get(dialog).is_some() && !self.dom.is_destroyed(dialog) {
                let _ =
                    self.dom
                        .set_property_by_name(dialog, "InUse", rook_types::Value::Bool(false));
            }
        }
        self.input.forget(id);
        self.animation.forget(id);
        self.navigation.forget(id);
        self.actors.forget(id);
        self.coverage.forget(id);
        self.gui_service.forget(id);
        self.direct_chat_requests.remove(&id);
        self.digits.forget(id);
        self.joints_service.forget(id);
        self.controllers.forget(id);
        self.custom_events.forget(id);
        self.custom_logs.forget(id);
        self.procedural_models.forget(id);
        self.functional_tests.forget(id);
        self.model_turns.forget(id);
        self.persistent_players.remove(&id);
        self.persistent_players.retain(|_, list| {
            list.retain(|p| *p != id);
            !list.is_empty()
        });
        self.kick_requests.retain(|r| r.player != id);
        self.join_data.remove(&id);
        self.player_focus.forget(id);
        self.stream_requests.forget(id);
        self.material_slots.forget(id);
    }

    /// The roll `camera` is drawn with (`Camera:SetRoll`), in radians.
    pub fn camera_roll(&self, camera: InstanceId) -> f32 {
        self.camera_rolls.get(&camera).copied().unwrap_or(0.0)
    }

    /// Look at the journal for what StyleSheets must style again, before
    /// it's trimmed.
    pub fn note_style_changes(&mut self) {
        self.styles.note_changes(&self.dom);
    }

    /// Note the welds that may have begun to seat a character, before
    /// the journal is trimmed.
    pub fn note_seats(&mut self) {
        self.seats.note_changes(&self.dom);
    }

    /// Bring the audio graph's instances up to date, before the journal
    /// is trimmed.
    pub fn note_audio_graph(&mut self) {
        self.audio.graph.get_mut().note_changes(&self.dom);
    }

    pub fn note_functional_tests(&mut self) {
        self.functional_tests.note_changes(&self.dom);
    }

    pub(crate) fn count_unimplemented(&mut self, what: String) {
        *self.unimplemented.entry(what).or_default() += 1;
    }

    pub fn started_count(&self) -> usize {
        self.started.len()
    }

    pub(crate) fn count_inert(&mut self, what: String) {
        *self.inert.entry(what).or_default() += 1;
    }
}
