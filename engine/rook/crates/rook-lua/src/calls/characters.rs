//! Players and their characters: spawning, teams, SpawnLocations and the
//! Humanoid controller's reports.

use rook_dom::InstanceId;

use crate::runtime::ctx::ScriptError;
use crate::{MessageType, Runtime};

impl Runtime {
    /// Spawn a player's character (`Player:LoadCharacter()`), firing the
    /// signals it causes.
    pub fn load_character(&self, player: InstanceId) -> Result<InstanceId, ScriptError> {
        self.guarded(|| {
            let r = crate::api::methods::characters::spawn_character(&self.lua, player);
            crate::runtime::threads::drain_deferred(&self.lua);
            r
        })
    }

    /// A player joined: it goes on an auto-assignable team, and its look
    /// is asked of the avatar API. Returns whether the look is on its way
    /// (its first spawn waits for it: `World::avatars_pending`).
    pub fn welcome_player(&self, player: InstanceId) -> bool {
        let start = self.world().dom.journal().end();
        {
            let mut w = self.world_mut();
            if let Err(e) =
                crate::api::methods::characters::spawning::assign_team(&mut w.dom, player)
            {
                w.push_log(MessageType::Error, format!("assigning a team: {e}"));
            }
        }
        self.dispatch_since(start);
        crate::api::methods::characters::request_avatar(&self.lua, player)
    }

    /// Whether a character is still waiting for assets its look wears:
    /// a run that must repeat exactly waits for them as for sounds.
    pub fn looks_loading(&self) -> bool {
        self.world().looks.loading()
    }

    /// On a server: the looks put on since the last call, which its
    /// clients hear of once the changes that carry them have gone out.
    pub fn take_dressed(&self) -> Vec<crate::Dressed> {
        self.world_mut().looks.take_finished()
    }

    /// On a server: the characters whose look is all on, as a client that
    /// joins now finds them.
    pub fn dressed(&self) -> Vec<InstanceId> {
        self.world().looks.loaded()
    }

    /// On a client: a look the server put on has replicated here, so the
    /// character's look is loaded (`Player:HasAppearanceLoaded`) and its
    /// player, if the look came with its spawn, hears
    /// `CharacterAppearanceLoaded`.
    pub fn look_replicated(&self, dressed: crate::Dressed) {
        self.guarded(|| {
            crate::api::methods::characters::look_replicated(&self.lua, dressed);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }

    /// A part touched a SpawnLocation (team changes on touch).
    pub fn spawn_touched(&self, spawn: InstanceId, part: InstanceId) {
        let start = self.world().dom.journal().end();
        {
            let mut w = self.world_mut();
            let result =
                crate::api::methods::characters::spawning::spawn_touched(&mut w.dom, spawn, part);
            if let Err(e) = result {
                w.push_log(MessageType::Error, format!("changing team on touch: {e}"));
            }
        }
        self.dispatch_since(start);
    }

    /// Before physics: `Occupant`, `SeatPart` and `Sit` follow the seat
    /// welds.
    pub fn keep_seats(&self) {
        self.guarded(|| {
            crate::api::methods::characters::seats::keep(&self.lua);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }

    /// On the server, `part` began touching `other`: a free seat takes
    /// the character that touched it.
    pub fn seat_touched(&self, part: InstanceId, other: InstanceId) {
        self.guarded(|| crate::api::methods::characters::seats::touched(&self.lua, part, other));
    }

    /// On a client: the seats its Humanoids got up from since the last
    /// call, for the server.
    pub fn take_seats_left(&self) -> Vec<InstanceId> {
        self.world_mut().seats.take_stood()
    }

    /// On the server: `player`'s client says its character got up from
    /// `seat`.
    pub fn leave_seat(&self, player: InstanceId, seat: InstanceId) {
        self.guarded(|| {
            crate::api::methods::characters::seats::left_by(&self.lua, player, seat);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }

    /// On a client: the VehicleSeat its character sits in, with its
    /// `ThrottleFloat` and `SteerFloat` now.
    pub fn driving(&self) -> Option<(InstanceId, [f32; 2])> {
        crate::api::methods::characters::seats::driving(&self.world())
    }

    /// On the server: `player`'s client says how it drives `seat`.
    pub fn drive_seat(&self, player: InstanceId, seat: InstanceId, controls: [f32; 2]) {
        self.guarded(|| {
            crate::api::methods::characters::seats::driven_by(&self.lua, player, seat, controls);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }

    /// The Humanoid controller stepped: its reports' property changes and
    /// state events.
    pub fn humanoids_stepped(&self, reports: Vec<rook_physics::humanoid::Report>) {
        if reports.is_empty() {
            return;
        }
        let result =
            self.guarded(|| crate::api::methods::characters::movement::stepped(&self.lua, reports));
        if let Err(e) = result {
            tracing::warn!("Humanoid events: {e}");
        }
    }
}
