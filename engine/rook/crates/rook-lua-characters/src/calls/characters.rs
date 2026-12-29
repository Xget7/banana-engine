//! Players and their characters: spawning, teams, SpawnLocations and the
//! Humanoid controller's reports.

use crate::characters_area::AT;
use crate::{OwnState, Told, WalkOrder};
use rook_dom::InstanceId;
use rook_types::Value;

use crate::runtime::ctx::ScriptError;
use crate::runtime::scheduler::Queue;
use crate::runtime::world::{Job, KickRequest, WaitKind};
use crate::{MessageType, Runtime};

pub trait CharactersRuntime {
    fn step_cameras(&self);
    fn keep_teams(&self);
    fn died(&self, h: InstanceId) -> bool;
    fn dead_humanoids(&self) -> Vec<InstanceId>;
    fn npcs_arrived(&self);
    fn death_replicated(&self, h: InstanceId);
    fn simulated_states(&self) -> Vec<(InstanceId, rook_physics::humanoid::State)>;
    fn state_replicated(&self, h: InstanceId, state: rook_physics::humanoid::State);
    fn apply_client_states(&self);
    fn replace_characters(&self);
    fn process_deaths(&self);
    fn zero_dead_health(&self);
    fn request_kick(&self, player: InstanceId, message: Option<String>);
    fn take_kick_requests(&self) -> Vec<KickRequest>;
    fn load_character(&self, player: InstanceId) -> Result<InstanceId, ScriptError>;
    fn remove_player(&self, player: InstanceId, reason: u32) -> Option<InstanceId>;
    fn welcome_player(&self, player: InstanceId) -> bool;
    fn player_loaded(&self, player: InstanceId);
    fn looks_loading(&self) -> bool;
    fn answer_stream_requests(&self, player: InstanceId);
    fn take_dressed(&self) -> Vec<crate::Dressed>;
    fn dressed(&self) -> Vec<InstanceId>;
    fn look_replicated(&self, dressed: crate::Dressed);
    fn spawn_touched(&self, spawn: InstanceId, part: InstanceId);
    fn keep_seats(&self);
    fn seat_touched(&self, part: InstanceId, other: InstanceId, began: bool);
    fn take_seats_left(&self) -> Vec<InstanceId>;
    fn take_seats_asked(&self) -> Vec<InstanceId>;
    fn sit_on_seat(&self, player: InstanceId, seat: InstanceId);
    fn leave_seat(&self, player: InstanceId, seat: InstanceId);
    fn take_own_states(&self) -> Vec<OwnState>;
    fn client_humanoid_state(&self, player: InstanceId, reported: OwnState);
    fn walk_orders(&self) -> Vec<(Told, WalkOrder)>;
    fn walk_ordered(&self, order: WalkOrder);
    fn driving(&self) -> Option<(InstanceId, [f32; 2])>;
    fn drive_seat(&self, player: InstanceId, seat: InstanceId, controls: [f32; 2]);
    fn humanoids_stepped(&self, reports: &[rook_physics::humanoid::Report]);
    fn swimmers_yet_to_jump(&self) -> Vec<InstanceId>;
    fn lose_jumps(&self, swimmers: &[InstanceId]);
    fn humanoids_unseated(&self, left: &[rook_physics::humanoid::Unseated]);
    fn humanoids_announced(&self, reports: &[rook_physics::humanoid::Report]);
}

impl CharactersRuntime for Runtime {
    fn answer_stream_requests(&self, player: InstanceId) {
        let mut w = self.world_mut();
        for (id, thread, epoch) in w.area[AT].stream_requests.waiting(player) {
            w.scheduler.schedule(
                Queue::Task,
                0.0,
                Job::Resume {
                    thread,
                    args: Vec::new(),
                    wait: WaitKind::StreamTimeout(player, id),
                    epoch,
                },
            );
        }
    }

    fn step_cameras(&self) {
        self.guarded(|| {
            crate::api::methods::camera::moves::step(self.lua());
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn keep_teams(&self) {
        let start = {
            let mut w = self.world_mut();
            let start = w.dom.journal().end();
            if let Err(e) = crate::api::methods::characters::spawning::keep_teams(&mut w.dom) {
                tracing::warn!("keeping teams failed: {e}");
            }
            start
        };
        self.dispatch_since(start);
    }

    fn died(&self, h: InstanceId) -> bool {
        self.world().area[AT].movement.died.contains(&h)
    }

    fn dead_humanoids(&self) -> Vec<InstanceId> {
        let w = self.world();
        let mut dead: Vec<_> = (w.area[AT].movement.died.iter().copied())
            .filter(|&h| !w.dom.is_destroyed(h))
            .collect();
        dead.sort_unstable();
        dead
    }

    fn simulated_states(&self) -> Vec<(InstanceId, rook_physics::humanoid::State)> {
        use rook_physics::humanoid::State;
        let w = self.world();
        let mut states: Vec<_> = (w.physics.server_states())
            .filter(|&(h, state)| {
                state != State::Dead
                    && (w.dom.number_property(h, "Health_XML")).is_none_or(|health| health > 0.0)
            })
            .collect();
        states.sort_unstable_by_key(|&(h, _)| h);
        states
    }

    fn state_replicated(&self, h: InstanceId, state: rook_physics::humanoid::State) {
        use crate::api::methods::characters::movement;
        self.guarded(|| {
            if let Err(e) = movement::state_from_server(self.lua(), h, state) {
                self.world_mut()
                    .push_log(MessageType::Error, format!("HumanoidState: {e}"));
            }
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn apply_client_states(&self) {
        use crate::api::methods::characters::movement;
        self.guarded(|| {
            if let Err(e) = movement::apply_client_states(self.lua()) {
                self.world_mut()
                    .push_log(MessageType::Error, format!("HumanoidState: {e}"));
            }
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn npcs_arrived(&self) {
        use crate::api::methods::characters::movement;
        if let Err(e) = self.guarded(|| movement::npcs_arrived(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("StateChanged: {e}"));
        }
        self.drain_deferred();
    }

    fn death_replicated(&self, h: InstanceId) {
        use crate::api::methods::characters::movement;
        if let Err(e) = self.guarded(|| movement::death_replicated(self.lua(), h)) {
            self.world_mut()
                .push_log(MessageType::Error, format!("Died: {e}"));
        }
        self.drain_deferred();
    }

    fn replace_characters(&self) {
        use crate::api::methods::characters::movement;
        if let Err(e) = self.guarded(|| movement::replace_characters(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("HumanoidState: {e}"));
        }
    }

    fn zero_dead_health(&self) {
        use crate::api::methods::characters::movement;
        if let Err(e) = self.guarded(|| movement::zero_dead_health(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("Health: {e}"));
        }
    }

    fn process_deaths(&self) {
        use crate::api::methods::characters::movement;
        if let Err(e) = self.guarded(|| movement::lose_heads(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("RequiresNeck: {e}"));
        }
        if let Err(e) = self.guarded(|| movement::keep_dead(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("Health: {e}"));
        }
        if let Err(e) = self.guarded(|| movement::hold_dead_sockets(self.lua())) {
            self.world_mut()
                .push_log(MessageType::Error, format!("BreakJointsOnDeath: {e}"));
        }
        movement::forget_departed_deaths(&mut self.world_mut());
        let deaths = movement::deaths(&mut self.world_mut());
        for h in deaths {
            self.guarded(|| movement::die(self.lua(), h));
            self.drain_deferred();
        }
    }

    /// Queue a `Player:Kick` for the session host: one pending request per
    /// player, so repeated calls before the next frame are one removal.
    fn request_kick(&self, player: InstanceId, message: Option<String>) {
        let mut w = self.world_mut();
        if !w.kick_requests.iter().any(|r| r.player == player) {
            w.kick_requests.push(KickRequest { player, message });
        }
    }

    /// Kick requests made by scripts since the last call.
    fn take_kick_requests(&self) -> Vec<KickRequest> {
        std::mem::take(&mut self.world_mut().kick_requests)
    }

    /// Spawn a player's character (`Player:LoadCharacter()`), firing the
    /// signals it causes.
    fn load_character(&self, player: InstanceId) -> Result<InstanceId, ScriptError> {
        self.guarded(|| {
            let r = crate::api::methods::characters::spawn_character(self.lua(), player);
            crate::runtime::threads::drain_deferred(self.lua());
            r
        })
    }

    /// Server: remove a leaving player from the game. The character leaves
    /// Workspace, then `Players.PlayerRemoving` fires with `reason` (a
    /// `PlayerExitReason` value) while the Player and its Character still
    /// exist; `Player.CharacterRemoving` follows (after PlayerRemoving, as
    /// release 486 notes), then the character and Player are destroyed and
    /// runtime state kept for them is dropped. Returns the character that was
    /// removed, if any.
    fn remove_player(&self, player: InstanceId, reason: u32) -> Option<InstanceId> {
        self.guarded(|| {
            let (alive, players, character) = {
                let w = self.world();
                let dom = &w.dom;
                let alive = !dom.is_destroyed(player) && dom.parent(player).is_some();
                let players = alive.then(|| dom.find_service("Players")).flatten();
                let character = alive
                    .then(|| dom.ref_property(player, "Character"))
                    .flatten()
                    .filter(|&c| !dom.is_destroyed(c) && dom.parent(c).is_some());
                (alive, players, character)
            };
            if let Some(character) = character {
                let start = self.world().dom.journal().end();
                let _ = self.world_mut().dom.set_parent(character, None);
                self.dispatch_since(start);
            }
            if let Some(players) = players
                && let (Ok(ud), Ok(reason)) = (
                    self.push_instance(player),
                    self.push_enum_item("PlayerExitReason", reason),
                )
            {
                self.fire_event(players, "PlayerRemoving", (ud, reason));
                self.drain_deferred();
            }
            let removing = character.filter(|&c| !self.world().dom.is_destroyed(c));
            if let Some(character) = removing
                && let Ok(ud) = self.push_instance(character)
            {
                self.fire_event(player, "CharacterRemoving", ud);
                self.drain_deferred();
            }
            // A PlayerRemoving handler may have set another Character.
            let current = {
                let w = self.world();
                alive
                    .then(|| w.dom.ref_property(player, "Character"))
                    .flatten()
                    .filter(|&c| !w.dom.is_destroyed(c) && w.dom.parent(c).is_some())
            };
            let mut characters = Vec::new();
            for c in [character, current].into_iter().flatten() {
                if !characters.contains(&c) {
                    characters.push(c);
                }
            }
            let mut ids = vec![player];
            {
                let w = self.world();
                ids.extend(w.dom.descendants(player));
                for &c in &characters {
                    ids.push(c);
                    ids.extend(w.dom.descendants(c));
                }
            }
            let start = self.world().dom.journal().end();
            {
                let mut w = self.world_mut();
                if alive && !w.dom.is_destroyed(player) {
                    let _ = w
                        .dom
                        .set_property_by_name(player, "Character", Value::Ref(None));
                }
                for id in ids {
                    w.forget_keeping_scripts(id);
                }
            }
            if alive {
                self.dispatch_since(start);
                self.drain_deferred();
                for &c in &characters {
                    if !self.world().dom.is_destroyed(c) {
                        self.destroy(c);
                    }
                }
                let retired = self.world_mut().area[AT].looks.retired.remove(&player);
                if let Some(old) = retired.filter(|&c| !self.world().dom.is_destroyed(c)) {
                    self.destroy(old);
                }
                if !self.world().dom.is_destroyed(player) {
                    self.destroy(player);
                }
                self.drain_deferred();
            }
            characters.first().copied()
        })
    }

    /// A player joined: it goes on an auto-assignable team, and its look
    /// is asked of the avatar API. Returns whether the look is on its way
    /// (its first spawn waits for it: `World::avatars_pending`).
    fn welcome_player(&self, player: InstanceId) -> bool {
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
        crate::api::methods::characters::request_avatar(self.lua(), player)
    }

    fn player_loaded(&self, player: InstanceId) {
        let loading = Some(0) == self.world().dom.enum_property(player, "Presence");
        if loading {
            let start = self.world().dom.journal().end();
            let connected = Value::Enum(1);
            let done = (self.world_mut().dom).set_property_by_name(player, "Presence", connected);
            if let Err(e) = done {
                self.world_mut()
                    .push_log(MessageType::Error, format!("Player.Presence: {e}"));
            }
            self.dispatch_since(start);
        }
    }

    /// Whether a character is still waiting for assets its look wears:
    /// a run that must repeat exactly waits for them as for sounds.
    fn looks_loading(&self) -> bool {
        self.world().area[AT].looks.loading()
    }

    /// On a server: the looks put on since the last call, which its
    /// clients hear of once the changes that carry them have gone out.
    fn take_dressed(&self) -> Vec<crate::Dressed> {
        self.world_mut().area[AT].looks.take_finished()
    }

    /// On a server: the characters whose look is all on, as a client that
    /// joins now finds them.
    fn dressed(&self) -> Vec<InstanceId> {
        self.world().area[AT].looks.loaded()
    }

    /// On a client: a look the server put on has replicated here, so the
    /// character's look is loaded (`Player:HasAppearanceLoaded`) and its
    /// player, if the look came with its spawn, hears
    /// `CharacterAppearanceLoaded`.
    fn look_replicated(&self, dressed: crate::Dressed) {
        self.guarded(|| {
            crate::api::methods::characters::look_replicated(self.lua(), dressed);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    /// A part touched a SpawnLocation (team changes on touch).
    fn spawn_touched(&self, spawn: InstanceId, part: InstanceId) {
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
    fn keep_seats(&self) {
        self.guarded(|| {
            crate::api::methods::characters::seats::keep(self.lua());
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    /// On the server, `part` began touching `other`: a free seat takes
    /// the character that touched it.
    fn seat_touched(&self, part: InstanceId, other: InstanceId, began: bool) {
        self.guarded(|| {
            crate::api::methods::characters::seats::touched(self.lua(), part, other, began)
        });
    }

    /// On a client: the seats its Humanoids got up from since the last
    /// call, for the server.
    fn take_seats_left(&self) -> Vec<InstanceId> {
        self.world_mut().area[AT].seats.take_stood()
    }

    fn take_seats_asked(&self) -> Vec<InstanceId> {
        self.world_mut().area[AT].seats.take_asked()
    }

    fn sit_on_seat(&self, player: InstanceId, seat: InstanceId) {
        self.guarded(|| {
            crate::api::methods::characters::seats::asked_by(self.lua(), player, seat);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    /// On the server: `player`'s client says its character got up from
    /// `seat`.
    fn leave_seat(&self, player: InstanceId, seat: InstanceId) {
        self.guarded(|| {
            crate::api::methods::characters::seats::left_by(self.lua(), player, seat);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn take_own_states(&self) -> Vec<OwnState> {
        self.world_mut().area[AT].movement.take_own_states()
    }

    fn walk_orders(&self) -> Vec<(Told, WalkOrder)> {
        crate::api::methods::characters::movement::walks::orders(&self.world())
    }

    fn walk_ordered(&self, order: WalkOrder) {
        use crate::api::methods::characters::movement::walks;
        self.guarded(|| {
            if let Err(e) = walks::follow_order(self.lua(), order) {
                self.world_mut()
                    .push_log(MessageType::Error, format!("MoveTo: {e}"));
            }
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn client_humanoid_state(&self, player: InstanceId, reported: OwnState) {
        use crate::api::methods::characters::movement;
        self.guarded(|| {
            if let Err(e) = movement::state_on_client(self.lua(), player, reported) {
                self.world_mut()
                    .push_log(MessageType::Error, format!("HumanoidState: {e}"));
            }
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    /// On a client: the VehicleSeat its character sits in, with its
    /// `ThrottleFloat` and `SteerFloat` now.
    fn driving(&self) -> Option<(InstanceId, [f32; 2])> {
        crate::api::methods::characters::seats::driving(&self.world())
    }

    /// On the server: `player`'s client says how it drives `seat`.
    fn drive_seat(&self, player: InstanceId, seat: InstanceId, controls: [f32; 2]) {
        self.guarded(|| {
            crate::api::methods::characters::seats::driven_by(self.lua(), player, seat, controls);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    /// The Humanoid controller stepped: its reports' property changes.
    fn humanoids_stepped(&self, reports: &[rook_physics::humanoid::Report]) {
        let result = self
            .guarded(|| crate::api::methods::characters::movement::stepped(self.lua(), reports));
        if let Err(e) = result {
            tracing::warn!("Humanoid events: {e}");
        }
    }

    fn swimmers_yet_to_jump(&self) -> Vec<InstanceId> {
        crate::api::methods::characters::movement::swimmers_yet_to_jump(self.lua())
    }

    fn lose_jumps(&self, swimmers: &[InstanceId]) {
        if swimmers.is_empty() {
            return;
        }
        let result = self.guarded(|| {
            crate::api::methods::characters::movement::lose_jumps(self.lua(), swimmers)
        });
        if let Err(e) = result {
            tracing::warn!("Humanoid events: {e}");
        }
        self.drain_deferred();
    }

    fn humanoids_unseated(&self, left: &[rook_physics::humanoid::Unseated]) {
        if left.is_empty() {
            return;
        }
        let result =
            self.guarded(|| crate::api::methods::characters::movement::unseated(self.lua(), left));
        if let Err(e) = result {
            tracing::warn!("Humanoid events: {e}");
        }
        self.drain_deferred();
    }

    fn humanoids_announced(&self, reports: &[rook_physics::humanoid::Report]) {
        if reports.is_empty() {
            return;
        }
        let result = self
            .guarded(|| crate::api::methods::characters::movement::announce(self.lua(), reports));
        if let Err(e) = result {
            tracing::warn!("Humanoid events: {e}");
        }
        self.drain_deferred();
    }
}
