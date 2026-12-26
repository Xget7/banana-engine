//! Luau scripting for Rook.
//!
//! A [`Runtime`] is one DataModel's Luau VM plus its [`World`] (DOM,
//! signals, scheduler, output). Scripts see the Roblox API: Instance
//! userdata, datatypes, `game`, `wait`/`task`, signals and `require`.
//! See `docs/design/architecture/scripting.md#luau-bridge-rook-lua`.

mod animation;
mod api;
pub mod audio_api;
mod calls;
mod characters_area;
pub mod gamepads;
mod haptics;
mod net;
pub mod runtime;
mod session_crypto;
mod styles;
pub mod testing;
mod types;
pub mod user_settings;
pub mod virtual_input;

pub use animation::read_animation;
pub use api::methods::camera::rays::{Lens, rolled, viewport_ray};
pub use api::methods::characters::movement::disabled_states as humanoid_disabled_states;
pub use api::methods::characters::movement::drives as humanoid_drives;
pub use api::methods::characters::movement::face_camera;
pub use api::methods::characters::{
    Avatar, BuildDefaultScript, BuildRig, DefaultScript, DefaultScripts, Dressed, RigSource,
    RigType, Scales,
};
pub use api::methods::content::assets::AssetModel;
pub use api::methods::dom_queries::{character_root, humanoid_of_root, humanoid_root, root_part};
pub use api::methods::ownership::{OwnedHere, assembly_owner, authority, network_owner, owned_by};
pub use api::methods::physics::models::pivot_of;
pub use api::methods::prompts::{Action as PromptAction, ActionKind as PromptActionKind};
pub use api::methods::terrain::MaterialSlotChange;
pub use api::methods::tools::{Activation as ToolActivation, ToolMove};
pub use api::methods::web::capture::{CaptureFrame, CaptureRequest};
pub use api::methods::web::requests::{WebAnswer, WebRequest};
pub use calls::hosting::Closing;
pub use calls::input::input_object;
pub use net::QueuedEvents;
pub use net::{MESSAGE_LIMIT, NetValue, RemoteKind, RemoteMessage, UNRELIABLE_LIMIT, size_within};
pub use runtime::world::{
    Compiled, EffectCall, KickRequest, Listener, LogEntry, MessageType, SignalBehavior,
    SoundControl,
};
pub use session_crypto::{decrypt_session_string, encrypt_session_string, new_session_key};
pub use virtual_input::VirtualInputEvent;

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::Rc;
use std::time::Duration;

use mlua::Lua;
use rook_dom::Dom;

use runtime::scheduler::Clock;
use runtime::threads::watchdog;
use runtime::world::World;
use runtime::{bytecode, ctx};
/// Roblox Studio's default script timeout: a script that runs this long
/// without yielding is stopped with an error.
pub const DEFAULT_SCRIPT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Runtime {
    lua: Lua,
    world: Rc<RefCell<World>>,
    /// How long code may run without yielding.
    timeout: Cell<Duration>,
    /// The heap size in bytes past which running code stops (0: none).
    heap_limit: Cell<usize>,
}

impl Runtime {
    pub fn new(dom: Dom, clock: Clock) -> mlua::Result<Self> {
        Self::with_world(World::new(dom, clock))
    }

    pub fn new_client(dom: Dom, clock: Clock) -> mlua::Result<Self> {
        let mut world = World::new(dom, clock);
        world.is_client = true;
        Self::with_world(world)
    }

    fn with_world(world: World) -> mlua::Result<Self> {
        let lua = Lua::new();
        rook_content::set_script_compiler(bytecode::precompile);
        rook_content::set_animation_reader(read_animation);
        let world = Rc::new(RefCell::new(world));
        ctx::Ctx::install(&lua, world.clone())?;

        let debug: mlua::Table = lua.globals().get("debug")?;
        lua.set_named_registry_value("rook.traceback", debug.get::<mlua::Function>("traceback")?)?;

        types::install(&lua)?;
        api::install(&lua)?;
        let loadstring_enabled = {
            let w = world.borrow();
            !w.is_client
                && w.dom
                    .find_service("ServerScriptService")
                    .and_then(|service| w.dom.bool_property(service, "LoadStringEnabled"))
                    .unwrap_or(false)
        };
        api::globals::set_loadstring(&lua, loadstring_enabled)?;

        watchdog::install(&lua)?;

        Ok(Self {
            lua,
            world,
            timeout: Cell::new(DEFAULT_SCRIPT_TIMEOUT),
            heap_limit: Cell::new(0),
        })
    }

    pub fn lua(&self) -> &Lua {
        &self.lua
    }

    pub fn world(&self) -> Ref<'_, World> {
        self.world.borrow()
    }

    pub fn world_mut(&self) -> RefMut<'_, World> {
        self.world.borrow_mut()
    }

    pub fn set_script_timeout(&self, timeout: Duration) {
        self.timeout.set(timeout);
    }

    /// Stop code that grows the Luau heap past `bytes` (0: no limit)
    /// with Luau's out-of-memory error.
    pub fn set_heap_limit(&self, bytes: usize) {
        self.heap_limit.set(bytes);
    }

    /// Turn the Luau `loadstring` global on or off for scripts
    /// (`ServerScriptService.LoadStringEnabled`; the engine enables it only
    /// on a server).
    pub fn set_loadstring_enabled(&self, enabled: bool) -> mlua::Result<()> {
        api::globals::set_loadstring(&self.lua, enabled)
    }

    fn guarded<R>(&self, f: impl FnOnce() -> R) -> R {
        watchdog::guarded(self.timeout.get(), self.heap_limit.get(), f)
    }

    pub fn take_log(&self) -> Vec<LogEntry> {
        let mut w = self.world_mut();
        w.log_bytes = 0;
        std::mem::take(&mut w.log)
    }
}

#[cfg(test)]
mod tests;
