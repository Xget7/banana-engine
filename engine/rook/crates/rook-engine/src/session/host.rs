//! The two ends of a play session, which only talk through messages: a
//! [`ServerHost`] owns the server DataModel, a [`ClientHost`] one client's.
//! Each can run on its own thread (docs/design/architecture/threads-and-frames.md#threading-and-data-flow: a DataModel's Luau, DOM
//! and physics stay on one thread); [`crate::Session`] runs them together
//! in one, delivering each message as soon as it's sent.
//!
//! Remote calls cross with the sender's instance ids translated into the
//! server's: the server sends and receives its own ids, and each client
//! translates through its replication [`Sink`]. Each end numbers the
//! invokes it delivers and translates replies back to the caller's number.

mod admission;
mod client;
mod server;
mod shutdown;
mod waiting;

pub use client::ClientHost;
pub use server::{LOOK_WAIT, STARTER_PLAYER_COPIES, ServerHost};
pub use shutdown::CloseReason;
pub use waiting::NetworkLimits;

use rustc_hash::FxHashMap;

use std::sync::Arc;

use rook_dom::InstanceId;
use rook_lua::{EffectCall, NetValue, RemoteKind, RemoteMessage};
use rook_lua_characters::{OwnState, ToolActivation, ToolMove};
use rook_lua_characters::{SharedClip, TrackChange, TrackMessage};
use rook_net::{Sink, Snapshot, Source, Update};
use rook_physics::humanoid::State;
use rook_types::Value;

use crate::{DataModel, EngineError, InputEvent, Options};

/// Why a player left, matching `Enum.PlayerExitReason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerExitReason {
    Unknown,
    PlatformKick,
    CreatorKick,
}

impl PlayerExitReason {
    pub fn value(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::PlatformKick => 1,
            Self::CreatorKick => 2,
        }
    }
}

/// What a disconnected client was told, for the host to show once it has an
/// error prompt. `message` is `None` for the default notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disconnect {
    pub reason: PlayerExitReason,
    pub message: Option<String>,
}

/// How many bytes of a custom kick message reach the disconnected user;
/// longer messages are discarded in favour of the default notice
/// (creator-docs Player:Kick).
const KICK_MESSAGE_LIMIT: usize = 500;

fn effective_kick_message(message: Option<String>) -> Option<String> {
    message.filter(|m| m.len() <= KICK_MESSAGE_LIMIT)
}

#[derive(Debug, Clone)]
pub enum ToClient {
    /// A remote event, invoke or reply, with the server's instance ids.
    Remote(RemoteMessage),
    /// A player is leaving, before the updates that remove them: clients fire
    /// Players.PlayerRemoving and then Player.CharacterRemoving while both
    /// still exist.
    PlayerLeft {
        player: InstanceId,
        character: Option<InstanceId>,
        reason: PlayerExitReason,
    },
    /// This client was disconnected; it stops stepping, input and outgoing
    /// messages, though it still applies the frame's final updates.
    Disconnected {
        reason: PlayerExitReason,
        message: Option<String>,
    },
    /// Replicated changes from the server frame that ended at server time
    /// `time`.
    Updates {
        time: f64,
        updates: Vec<Update>,
    },
    Died(Vec<InstanceId>),
    HumanoidStates(Vec<(InstanceId, State)>),
    Walks(Vec<rook_lua_characters::WalkOrder>),
    /// Effect methods the server's scripts called (`ParticleEmitter:Emit`
    /// and the like), which show on every client.
    Effects(Vec<(InstanceId, EffectCall)>),
    /// A server script activated a Tool this client's character holds:
    /// it fires here too.
    ActivateTool(ToolActivation),
    /// What scripts made this client the owner of now (network
    /// ownership), sent when it changes.
    Owned(rook_lua::OwnedHere),
    /// A character's look has all been put on, with the server's instance
    /// ids: sent after the updates that carry what it wears.
    Dressed(rook_lua_characters::Dressed),
    MaterialSlots(Vec<rook_lua_space::MaterialSlotChange>),
    Tracks(Vec<TrackMessage>),
    Clip(Arc<SharedClip>),
}

/// From a client to the server, with the server's instance ids.
#[derive(Debug, Clone, PartialEq)]
pub enum ToServer {
    Heard {
        time: f64,
    },
    Remote(RemoteMessage),
    Track(TrackMessage),
    Clip(Arc<SharedClip>),
    /// The player clicked a ClickDetector: its events fire on the server
    /// too, with the server's Player (creator-docs ClickDetector).
    Click {
        detector: InstanceId,
        event: &'static str,
    },
    /// The client's scripts moved one of its player's Tools between their
    /// Backpack and character (equipping or unequipping it), or dropped
    /// it, which the server repeats.
    MoveTool {
        tool: InstanceId,
        parent: InstanceId,
        /// The grip the client made, by the client's own id: the server's
        /// grip replicates as this one.
        grip: Option<InstanceId>,
    },
    /// A Tool the player's character holds was activated or deactivated
    /// here: it fires on the server too.
    ActivateTool(ToolActivation),
    /// A ProximityPrompt's hold or trigger event fired here: it fires on
    /// the server too, with the server's Player.
    Prompt(rook_lua_characters::PromptAction),
    /// The player's character got up from a seat here (a jump, `Sit`
    /// turned off): the server removes the seat's weld, as Roblox's
    /// server does when the client says so.
    LeaveSeat {
        seat: InstanceId,
    },
    HumanoidState(OwnState),
    Sit {
        seat: InstanceId,
    },
    /// How the player drives the VehicleSeat its character sits in: its
    /// `ThrottleFloat` and `SteerFloat`, which the server's scripts read
    /// (creator-docs VehicleSeat).
    Drive {
        seat: InstanceId,
        controls: [f32; 2],
    },
    /// Where the client's simulation put an assembly it owns (its
    /// character, or what a script made it the owner of): the root part,
    /// which the rest of the assembly follows.
    Pose {
        part: InstanceId,
        cframe: rook_types::CFrame,
        linear: glam::Vec3,
        angular: glam::Vec3,
    },
    /// The local player called `Player:Kick` from a client script.
    Kick {
        message: Option<String>,
    },
    /// The client's cursor pressed a DragDetector with RunLocally false.
    DragStart {
        detector: InstanceId,
        clicked_part: InstanceId,
        ray: rook_types::Ray,
        view_frame: rook_types::CFrame,
        hit_frame: rook_types::CFrame,
        mode_switch: bool,
    },
    /// The held cursor moved for a server-processed DragDetector drag.
    DragContinue {
        detector: InstanceId,
        ray: rook_types::Ray,
        view_frame: rook_types::CFrame,
        mode_switch: bool,
    },
    /// The cursor released, cancelled or lost a server-processed drag.
    DragEnd {
        detector: InstanceId,
    },
}

/// What a client needs to start: the replicated game and who it is.
#[derive(Debug, Clone)]
pub struct Joined {
    pub snapshot: Snapshot,
    pub player: InstanceId,
    /// The client handles signals the way the server does.
    pub signal_behavior: rook_lua::SignalBehavior,
    pub studio_test: Option<String>,
    /// The characters in the snapshot whose look is all on, by the
    /// server's instance ids.
    pub dressed: Vec<InstanceId>,
    pub material_slots: Vec<rook_lua_space::MaterialSlotChange>,
    /// The per-connection encryption key shared with this client's
    /// session context (in-process approximation: not sent over a wire).
    pub session_key: [u8; 32],
}
