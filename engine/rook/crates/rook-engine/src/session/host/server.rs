//! The server end: the server DataModel, a link per joined client, and
//! what each client is sent and delivers.

use super::admission::Admitted;
use super::waiting::{Call, Held, Kind, Lanes, Unheard};
use super::*;
use rook_lua_characters::prelude::*;
use rook_lua_services::{ServicesRuntime, StudioTestRuntime};
use rook_lua_space::SpaceRuntime;
use rustc_hash::FxHashSet;

mod streaming;

#[derive(Debug)]
pub(super) struct Link {
    pub(super) source: Source,
    /// The connected player, or `None` once this client left. The link stays
    /// in place so client indices stay stable.
    pub(super) player: Option<InstanceId>,
    /// The ServerReplicator whose connection this client is, while it is
    /// connected.
    pub(super) replicator: Option<InstanceId>,
    /// What the client was last told it owns.
    pub(super) owned: rook_lua::OwnedHere,
    told_tracks: FxHashMap<InstanceId, InstanceId>,
    told_clips: FxHashSet<String>,
    handed: Vec<InstanceId>,
    /// A leaving client still gets the frame that removes its player.
    pub(super) final_updates: bool,
    heard: f64,
    moved: FxHashMap<InstanceId, f64>,
    lanes: Lanes,
    held: Held,
    told_dead: FxHashSet<InstanceId>,
    told_states: FxHashMap<InstanceId, State>,
    told_walks: FxHashMap<InstanceId, rook_lua_characters::Told>,
    focus: Option<rook_types::Vector3>,
}

const UNSENT: f64 = f64::INFINITY;
const LEFT_FOR: f64 = 10.0;

fn cframe_property() -> rook_reflection::PropertyId {
    static CFRAME: std::sync::LazyLock<rook_reflection::PropertyId> =
        std::sync::LazyLock::new(|| {
            let db = rook_reflection::database();
            let part = db.class_by_name("BasePart").expect("BasePart class").id;
            db.find_property(part, "CFrame").expect("CFrame").id
        });
    *CFRAME
}

fn linear_velocity_property() -> rook_reflection::PropertyId {
    static VELOCITY: std::sync::LazyLock<rook_reflection::PropertyId> =
        std::sync::LazyLock::new(|| {
            let db = rook_reflection::database();
            let part = db.class_by_name("BasePart").expect("BasePart class").id;
            (db.find_property(part, "AssemblyLinearVelocity"))
                .expect("AssemblyLinearVelocity")
                .id
        });
    *VELOCITY
}

/// The server end: its DataModel and what each client should see.
#[derive(Debug)]
pub struct ServerHost {
    pub(super) server: DataModel,
    pub(super) clients: Vec<Link>,
    /// Events and notices to deliver on the next [`ServerHost::outgoing`].
    pending: Vec<(usize, ToClient)>,
    /// Invokes from clients delivered here, by our number: the client and
    /// its own number for the call.
    pub(super) calls: FxHashMap<u64, (usize, u64)>,
    /// Server-to-client invokes still awaiting a reply, by the server call
    /// number: which client is to answer.
    pending_invokes: FxHashMap<u64, usize>,
    pub(super) next_call: u64,
    /// Players whose first character spawns at the start of a step, once
    /// their look has arrived, with the server time they joined at.
    pub(super) spawning: Vec<(InstanceId, f64)>,
    /// Humanoids that died, and when their players respawn (`None`
    /// without `CharacterAutoLoads`).
    pub(super) dead: FxHashMap<InstanceId, (InstanceId, Option<f64>)>,
    /// Looks put on whose changes have gone out in
    /// [`ServerHost::updates`]: the clients hear of them next.
    dressed: Vec<rook_lua_characters::Dressed>,
    /// Stepped only when told ([`ServerHost::set_lockstep`]).
    pub(super) lockstep: bool,
    /// Session key counter: each joined client gets a fresh connection key.
    next_session: u64,
    noted: u64,
    written: FxHashSet<InstanceId>,
    left: FxHashMap<InstanceId, (rook_net::Audience, f64)>,
    unheard: Unheard,
    streaming: Option<rook_net::Index>,
    pub(super) shutdown: Option<shutdown::Shutdown>,
}

/// Seconds of server time a first spawn waits on its player's avatar
/// before it goes ahead with the default look. Rook's choice: Roblox's own
/// wait isn't documented, and a player kept without a character for long
/// sees nothing at all.
pub const LOOK_WAIT: f64 = 5.0;

impl ServerHost {
    /// Host a server (its scripts already started).
    pub fn new(mut server: DataModel) -> Self {
        // Each client's source reads the frame's changes before they go.
        server.set_auto_trim(false);
        server.set_wait_for_looks(true);
        let noted = server.runtime().world().dom.journal().end();
        let unheard = Unheard::default();
        unheard.share_with(server.runtime());
        Self {
            server,
            clients: Vec::new(),
            pending: Vec::new(),
            calls: FxHashMap::default(),
            pending_invokes: FxHashMap::default(),
            next_call: 0,
            spawning: Vec::new(),
            dead: FxHashMap::default(),
            dressed: Vec::new(),
            lockstep: true,
            next_session: 0,
            noted,
            written: FxHashSet::default(),
            left: FxHashMap::default(),
            unheard,
            streaming: None,
            shutdown: None,
        }
    }

    /// Whether the server steps only when told (the default), as runs
    /// that must repeat exactly do, rather than by itself in real time.
    /// Stepped when told, a step that would spawn a player waits for the
    /// avatar's answer however long the network takes (bounded by its
    /// timeout), since simulated time there outruns any answer, and each
    /// frame waits for the assets characters' looks wear.
    pub fn set_lockstep(&mut self, on: bool) {
        self.lockstep = on;
        self.server.set_wait_for_looks(on);
    }

    pub fn server(&self) -> &DataModel {
        &self.server
    }

    pub fn server_mut(&mut self) -> &mut DataModel {
        &mut self.server
    }

    pub fn player(&self, client: usize) -> Option<InstanceId> {
        self.clients.get(client).and_then(|c| c.player)
    }

    /// Whether client `client` is still connected.
    pub fn is_connected(&self, client: usize) -> bool {
        self.clients.get(client).is_some_and(|c| c.player.is_some())
    }

    /// A player left on their own (reason `Unknown`), as a lost connection
    /// would: their character and Player are removed and the remaining
    /// clients hear of it. Returns false if the player isn't connected.
    pub fn leave(&mut self, player: InstanceId) -> bool {
        self.remove_player(player, PlayerExitReason::Unknown, None)
    }

    /// Server-side `Player:Kick(message)`: disconnects the player with
    /// reason `CreatorKick`, recording the message for the client unless it
    /// is over 500 bytes. Returns false if the player isn't connected.
    pub fn kick(&mut self, player: InstanceId, message: Option<&str>) -> bool {
        self.remove_player(
            player,
            PlayerExitReason::CreatorKick,
            message.map(str::to_owned),
        )
    }

    /// Remove an active player: mark the link left first so repeated kicks
    /// and removal callbacks are idempotent, fire the removal signals in
    /// order, and queue the client notices for the next outgoing frame.
    fn remove_player(
        &mut self,
        player: InstanceId,
        reason: PlayerExitReason,
        message: Option<String>,
    ) -> bool {
        let Some(index) = self.clients.iter().position(|c| c.player == Some(player)) else {
            return false;
        };
        self.server.runtime().world_drag_cancel(player);
        self.clients[index].player = None;
        self.clients[index].final_updates = true;
        self.clients[index].owned = rook_lua::OwnedHere::default();
        self.calls.retain(|_, (client, _)| *client != index);
        self.unheard.forget_client(index);
        self.clients[index].lanes = Lanes::default();
        self.clients[index].held = Held::default();
        self.clients[index].moved.clear();
        self.spawning.retain(|(p, _)| *p != player);
        self.dead.retain(|_, (p, _)| *p != player);
        let character = self.server.runtime().remove_player(player, reason.value());
        self.server.runtime().release_clips(player);
        self.clients[index].told_clips.clear();
        self.server.runtime().leave_text_channels(player);
        {
            let mut w = self.server.runtime().world_mut();
            w.session_keys.remove(&player);
            if let Some(replicator) = self.clients[index].replicator.take() {
                w.network_replicators.remove(&replicator);
                drop(w);
                if !self.server.runtime().world().dom.is_destroyed(replicator) {
                    self.server.runtime().destroy(replicator);
                }
            }
        }
        let lost: Vec<u64> = self
            .pending_invokes
            .iter()
            .filter_map(|(&call, &client)| (client == index).then_some(call))
            .collect();
        for call in lost {
            self.pending_invokes.remove(&call);
            self.server.runtime().deliver_reply(
                call,
                false,
                &[NetValue::String(b"Player is not connected".to_vec())],
            );
        }
        self.dressed
            .retain(|d| d.player != Some(player) && Some(d.character) != character);
        let recipients: Vec<usize> = self
            .clients
            .iter()
            .enumerate()
            .filter(|(i, link)| link.player.is_some() || *i == index)
            .map(|(i, _)| i)
            .collect();
        for recipient in recipients {
            self.pending.push((
                recipient,
                ToClient::PlayerLeft {
                    player,
                    character,
                    reason,
                },
            ));
        }
        self.pending.push((
            index,
            ToClient::Disconnected {
                reason,
                message: effective_kick_message(message),
            },
        ));
        true
    }

    /// Carry out `Player:Kick` requests queued by server scripts. A request
    /// for a player already gone is dropped, never firing the callbacks twice.
    fn drain_kick_requests(&mut self) {
        loop {
            let requests = self.server.runtime().take_kick_requests();
            if requests.is_empty() {
                break;
            }
            for request in requests {
                self.remove_player(
                    request.player,
                    PlayerExitReason::CreatorKick,
                    request.message,
                );
            }
        }
    }

    /// A player joins: the server gets a Player (with an empty Backpack and
    /// PlayerGui) and fires PlayerAdded. Returns the client's index and
    /// what it starts with. With `Players.CharacterAutoLoads` the
    /// character spawns at the start of the next step, once the client
    /// runs, so it arrives like any later change.
    pub fn join(&mut self, name: &str, user_id: i64) -> Result<(usize, Joined), EngineError> {
        if self.is_closing() {
            return Err(EngineError::Closing);
        }
        let mut sent = std::mem::take(&mut self.pending);
        self.route_outbox(&self.active(), &mut |index, msg| sent.push((index, msg)));
        self.pending = sent;
        self.next_session = self.next_session.wrapping_add(1);
        let session_key = rook_lua::new_session_key(self.next_session);
        let join_data = self
            .server
            .runtime()
            .lua()
            .create_table()
            .map_err(|e| EngineError::Lua(e.to_string()))?;
        let (player, start, replicator) = {
            let mut w = self.server.runtime().world_mut();
            let dom = &mut w.dom;
            let start = dom.journal().end();
            let players = dom.get_service("Players")?;
            let player = dom.create_by_name("Player")?;
            dom.set_name(player, name.to_owned())?;
            dom.set_property_by_name(player, "UserId", Value::Int64(user_id))?;
            // Confirmed: creator-docs, it's the UserId unless set.
            dom.set_property_by_name(player, "CharacterAppearanceId", Value::Int64(user_id))?;
            dom.set_property_by_name(player, "DisplayName", Value::String(name.to_owned()))?;
            for container in ["Backpack", "PlayerGui"] {
                let c = dom.create_by_name(container)?;
                dom.set_parent(c, Some(player))?;
            }
            // Observed: a Player takes these from StarterPlayer once, as it
            // joins; later changes to StarterPlayer don't reach it.
            if let Some(starter) = dom.find_service("StarterPlayer") {
                for (from, to) in STARTER_PLAYER_COPIES {
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "copied as they are, whatever their types"
                    )]
                    let copied = dom
                        .property_by_name(starter, from)
                        .map(|v| dom.set_property_by_name(player, to, v));
                    if let Some(Err(e)) = copied {
                        tracing::warn!("Player.{to} not copied from StarterPlayer: {e}");
                    }
                }
            }
            dom.set_parent(player, Some(players))?;
            let network = dom.get_service("NetworkServer")?;
            let replicator = dom.create_by_name("ServerReplicator")?;
            dom.set_parent(replicator, Some(network))?;
            w.client_players.insert(player);
            w.network_replicators.insert(replicator, Some(player));
            w.session_keys.insert(player, session_key);
            w.join_data.insert(player, join_data);
            (player, start, replicator)
        };
        let players = self.server.runtime().world().dom.find_service("Players");
        self.server.runtime().dispatch_since(start);
        self.server.runtime().welcome_player(player);
        if let Some(players) = players {
            let ud = self.server.runtime().push_instance(player);
            if let Ok(ud) = ud {
                self.server.runtime().fire_event(players, "PlayerAdded", ud);
            }
            self.server.runtime().drain_deferred();
        }
        let auto_loads = players.is_none_or(|p| {
            self.server
                .runtime()
                .world()
                .dom
                .bool_property(p, "CharacterAutoLoads")
                != Some(false)
        });
        if auto_loads {
            self.spawning.push((player, self.server.now()));
        }
        let mut lanes = Lanes::default();
        lanes.refill(self.server.now(), &self.server.network);
        let mut source = Source::new(Some(player));
        self.start_streaming(&mut source);
        let (snapshot, signal_behavior) = {
            let w = self.server.runtime().world();
            (source.snapshot(&w.dom), w.signal_behavior)
        };
        let dressed = self.server.runtime().dressed();
        let material_slots = self.server.runtime().material_slots();
        self.clients.push(Link {
            source,
            player: Some(player),
            replicator: Some(replicator),
            owned: rook_lua::OwnedHere::default(),
            handed: Vec::new(),
            final_updates: false,
            heard: f64::NEG_INFINITY,
            moved: FxHashMap::default(),
            lanes,
            held: Held::default(),
            told_dead: FxHashSet::default(),
            told_states: FxHashMap::default(),
            told_walks: FxHashMap::default(),
            focus: None,
            told_tracks: FxHashMap::default(),
            told_clips: FxHashSet::default(),
        });
        Ok((
            self.clients.len() - 1,
            Joined {
                snapshot,
                player,
                signal_behavior,
                studio_test: self.server.runtime().studio_test_args(),
                dressed,
                material_slots,
                session_key,
            },
        ))
    }

    /// One frame of the server: players whose looks arrived and dead ones
    /// whose `Players.RespawnTime` passed spawn first, and characters that
    /// died during it are noticed after.
    pub fn step(&mut self) {
        self.receive_waiting();
        self.drain_kick_requests();
        let now = self.server.now();
        let mut due = Vec::new();
        if self.lockstep && (self.is_closing() || self.waiting_on_avatars()) {
            self.server.wait_for_web();
        }
        let pending = self.server.runtime().world().avatars_pending.clone();
        let mut late = Vec::new();
        self.spawning.retain(|&(p, since)| {
            if !pending.contains(&p) {
                due.push(p);
            } else if now - since >= LOOK_WAIT - 1e-9 {
                late.push(p);
            } else {
                return true;
            }
            false
        });
        for player in late {
            let mut w = self.server.runtime().world_mut();
            w.avatars_pending.remove(&player);
            let name = w.dom.name(player).to_owned();
            w.push_log(
                rook_lua::MessageType::Warning,
                format!(
                    "{name}'s avatar didn't come within {LOOK_WAIT} s: they spawn with the default look"
                ),
            );
            drop(w);
            due.push(player);
        }
        let current: FxHashMap<InstanceId, InstanceId> = {
            let w = self.server.runtime().world();
            let dom = &w.dom;
            self.clients
                .iter()
                .filter_map(|c| {
                    let player = c.player?;
                    let character = dom.ref_property(player, "Character")?;
                    let humanoid = dom.find_first_child_of_class(character, "Humanoid")?;
                    Some((player, humanoid))
                })
                .collect()
        };
        self.dead.retain(|humanoid, (p, at)| {
            // A manual LoadCharacter replaced the dead one: its respawn is off.
            if current.get(p) != Some(humanoid) {
                return false;
            }
            let respawn = at.is_some_and(|at| at <= now + 1e-9);
            if respawn {
                due.push(*p);
            }
            !respawn
        });
        for player in due {
            let gone = self.server.runtime().world().dom.parent(player).is_none();
            if gone {
                continue;
            }
            if let Err(e) = self.server.runtime().load_character(player) {
                let mut w = self.server.runtime().world_mut();
                w.push_log(rook_lua::MessageType::Error, format!("LoadCharacter: {e}"));
            }
        }
        self.server.step();
        self.server.runtime().apply_client_states();
        self.notice_deaths();
        self.drain_kick_requests();
    }

    /// Whether a player waiting to spawn waits on their avatar's answer.
    fn waiting_on_avatars(&self) -> bool {
        let w = self.server.runtime().world();
        self.spawning
            .iter()
            .any(|(p, _)| w.avatars_pending.contains(p))
    }

    pub(super) fn notice_deaths(&mut self) {
        let now = self.server.now();
        let died: Vec<(InstanceId, InstanceId, Option<f64>)> = {
            let w = self.server.runtime().world();
            let dom = &w.dom;
            let players = dom.find_service("Players");
            let respawn_time = players
                .and_then(|p| dom.number_property(p, "RespawnTime"))
                .unwrap_or(5.0);
            let auto_loads =
                players.is_none_or(|p| dom.bool_property(p, "CharacterAutoLoads") != Some(false));
            self.clients
                .iter()
                .filter_map(|c| {
                    let player = c.player?;
                    let character = dom.ref_property(player, "Character")?;
                    let humanoid = dom.find_first_child_of_class(character, "Humanoid")?;
                    (self.server.runtime().died(humanoid) && !self.dead.contains_key(&humanoid))
                        .then(|| (humanoid, player, auto_loads.then_some(now + respawn_time)))
                })
                .collect()
        };
        for (humanoid, player, respawn) in died {
            self.dead.insert(humanoid, (player, respawn));
        }
    }

    /// The replicated changes since the last call, for each client in turn.
    /// Afterwards the server's journal is trimmed.
    pub fn updates(&mut self) -> Vec<(usize, ToClient)> {
        let mut out = Vec::new();
        self.send_updates(|index, msg| out.push((index, msg)));
        out
    }

    pub(crate) fn send_updates(&mut self, mut send: impl FnMut(usize, ToClient)) {
        self.route_outbox(&self.active(), &mut send);
        self.server.read_journal();
        self.note_changes();
        self.restream(0..self.clients.len());
        {
            let w = self.server.runtime().world();
            let time = w.scheduler.now();
            for (index, c) in self.clients.iter_mut().enumerate() {
                stamp(&mut c.moved, time);
                let last = std::mem::take(&mut c.final_updates);
                let updates = if c.player.is_some() || last {
                    let mut updates = c.source.updates(&w.dom);
                    for part in c.handed.drain(..) {
                        updates.extend(c.source.velocities(&w.dom, part));
                    }
                    updates
                } else {
                    Vec::new()
                };
                if last {
                    c.source = Source::new(None);
                }
                send(index, ToClient::Updates { time, updates });
            }
        }
        let mut out = Vec::new();
        self.tell_tracks(&mut out);
        self.tell_deaths(&mut out);
        self.tell_states(&mut out);
        self.tell_walks(&mut out);
        self.written.clear();
        self.settle_left();
        self.server.trim_journal();
        // What the looks put on wear is in these updates, so the clients
        // can hear of them from now.
        self.dressed.extend(self.server.runtime().take_dressed());
        for (index, msg) in out {
            send(index, msg);
        }
    }

    fn tell_tracks(&mut self, out: &mut Vec<(usize, ToClient)>) {
        let changes = self.server.runtime().take_track_changes();
        if self.clients.iter().all(|link| link.player.is_none()) {
            return;
        }
        let playing = self.server.runtime().playing_tracks();
        let w = self.server.runtime().world();
        for (i, link) in self.clients.iter_mut().enumerate() {
            let Some(player) = link.player else {
                link.told_tracks.clear();
                continue;
            };
            let source = &link.source;
            let shown = |animator| source.visible(&w.dom, animator);
            (link.told_tracks)
                .retain(|_, &mut animator| w.dom.contains(animator) && shown(animator));
            let mut told = Vec::new();
            for change in &changes {
                if change.from == Some(Some(player)) || !shown(change.animator) {
                    continue;
                }
                let track = change.message.track;
                if matches!(change.message.change, TrackChange::Play { .. }) {
                    link.told_tracks.insert(track, change.animator);
                }
                if link.told_tracks.contains_key(&track) {
                    told.push(change.message.clone());
                }
            }
            for running in &playing {
                let track = running.message.track;
                if running.from != Some(Some(player))
                    && !link.told_tracks.contains_key(&track)
                    && shown(running.animator)
                {
                    link.told_tracks.insert(track, running.animator);
                    told.push(running.message.clone());
                }
            }
            if !told.is_empty() {
                out.push((i, ToClient::Tracks(told)));
            }
        }
    }

    fn tell_states(&mut self, out: &mut Vec<(usize, ToClient)>) {
        let states = self.server.runtime().simulated_states();
        if states.is_empty() && self.clients.iter().all(|link| link.told_states.is_empty()) {
            return;
        }
        let w = self.server.runtime().world();
        for (i, link) in self.clients.iter_mut().enumerate() {
            if link.player.is_none() {
                link.told_states.clear();
                continue;
            }
            let mut told = FxHashMap::default();
            let mut new = Vec::new();
            for &(h, state) in &states {
                if !link.source.visible(&w.dom, h) {
                    continue;
                }
                if link.told_states.get(&h).copied().unwrap_or(State::Running) != state {
                    new.push((h, state));
                }
                told.insert(h, state);
            }
            link.told_states = told;
            if !new.is_empty() {
                out.push((i, ToClient::HumanoidStates(new)));
            }
        }
    }

    fn tell_walks(&mut self, out: &mut Vec<(usize, ToClient)>) {
        let orders = self.server.runtime().walk_orders();
        let w = self.server.runtime().world();
        for (i, link) in self.clients.iter_mut().enumerate() {
            if link.player.is_none() || orders.is_empty() {
                link.told_walks.clear();
                continue;
            }
            let before = std::mem::take(&mut link.told_walks);
            let mut news = Vec::new();
            for &(told, order) in &orders {
                let h = order.humanoid;
                if link.source.visible(&w.dom, h) {
                    news.extend(told.news(before.get(&h).copied(), order));
                    link.told_walks.insert(h, told);
                }
            }
            if !news.is_empty() {
                out.push((i, ToClient::Walks(news)));
            }
        }
    }

    fn tell_deaths(&mut self, out: &mut Vec<(usize, ToClient)>) {
        let dead = self.server.runtime().dead_humanoids();
        if dead.is_empty() && self.clients.iter().all(|link| link.told_dead.is_empty()) {
            return;
        }
        let w = self.server.runtime().world();
        for (i, link) in self.clients.iter_mut().enumerate() {
            if link.player.is_none() {
                link.told_dead.clear();
                continue;
            }
            let seen: FxHashSet<InstanceId> = (dead.iter().copied())
                .filter(|&h| link.source.visible(&w.dom, h))
                .collect();
            let new: Vec<InstanceId> = (dead.iter().copied())
                .filter(|h| seen.contains(h) && !link.told_dead.contains(h))
                .collect();
            link.told_dead = seen;
            if !new.is_empty() {
                out.push((i, ToClient::Died(new)));
            }
        }
    }

    fn note_changes(&mut self) {
        let w = self.server.runtime().world();
        let journal = w.dom.journal();
        let has_clients = self.clients.iter().any(|c| c.player.is_some());
        let mut moved = Vec::new();
        for (position, change) in (self.noted..).zip(journal.since(self.noted)) {
            match change {
                rook_dom::Change::Property { id, property }
                    if *property == linear_velocity_property() && !journal.is_motion(position) =>
                {
                    self.written.insert(*id);
                }
                rook_dom::Change::Property { id, property } if *property == cframe_property() => {
                    moved.push(*id);
                }
                rook_dom::Change::Reparented {
                    old_ancestors,
                    subtree,
                    ..
                } => {
                    let to = rook_net::audience(&w.dom, old_ancestors);
                    if to != rook_net::Audience::Nobody && has_clients {
                        self.left
                            .extend(subtree.iter().map(|id| (*id, (to, UNSENT))));
                    }
                }
                _ => {}
            }
        }
        self.noted = journal.end();
        if moved.is_empty() {
            return;
        }
        for link in &mut self.clients {
            let Some(player) = link.player else {
                continue;
            };
            let root = (link.owned.character)
                .then(|| rook_lua::character_root(&w.dom, player))
                .flatten();
            let owned = &link.owned.parts;
            link.moved.extend(
                moved
                    .iter()
                    .filter(|id| Some(**id) == root || owned.binary_search(id).is_ok())
                    .map(|id| (*id, UNSENT)),
            );
        }
    }

    fn settle_left(&mut self) {
        let time = self.server.now();
        for (_, sent) in self.left.values_mut().filter(|(_, sent)| *sent == UNSENT) {
            *sent = time;
        }
        let heard = (self.clients.iter())
            .filter(|c| c.player.is_some())
            .map(|c| c.heard)
            .fold(f64::INFINITY, f64::min);
        let since = heard.max(time - LEFT_FOR);
        self.left.retain(|_, (_, sent)| *sent > since);
    }

    /// Remote calls the server's scripts made since the last call, by the
    /// client each goes to. An invoke to a player with no client fails at
    /// once.
    pub fn outgoing(&mut self) -> Vec<(usize, ToClient)> {
        let mut out = Vec::new();
        self.send_outgoing(|index, msg| out.push((index, msg)));
        out
    }

    pub(crate) fn send_outgoing(&mut self, mut send: impl FnMut(usize, ToClient)) {
        self.drain_kick_requests();
        for (index, msg) in std::mem::take(&mut self.pending) {
            send(index, msg);
        }
        let active = self.active();
        // Each connected client hears what it owns when that changes.
        for &i in &active {
            let Some(player) = self.clients[i].player else {
                continue;
            };
            let mut owned = rook_lua::owned_by(&mut self.server.runtime().world_mut(), player);
            self.keep_simulated(i, &mut owned.parts);
            if owned != self.clients[i].owned {
                let link = &mut self.clients[i];
                let had = &link.owned.parts;
                let new = owned.parts.iter().filter(|p| had.binary_search(p).is_err());
                link.handed.extend(new);
                link.owned = owned.clone();
                send(i, ToClient::Owned(owned));
            }
            let link = &mut self.clients[i];
            let character = (link.owned.character)
                .then(|| (self.server.runtime().world().dom).ref_property(player, "Character"))
                .flatten();
            link.source.set_owned(&link.owned.parts, character);
        }
        // Effect calls go to the clients' renderers: those each step moved
        // into the server's render changes, then any made since. Without
        // clients (Run mode) the server's own renderer takes them.
        if !active.is_empty() {
            let mut calls = std::mem::take(&mut self.server.render_changes.effect_calls);
            calls.append(&mut self.server.runtime().world_mut().effect_calls);
            if !calls.is_empty() {
                // Copied for each client but the last, which takes them.
                let (&last, rest) = active.split_last().expect("active is not empty");
                for &i in rest {
                    send(i, ToClient::Effects(calls.clone()));
                }
                send(last, ToClient::Effects(calls));
            }
        } else if !self.server.drawn() {
            // No client and no renderer of its own: nobody draws them.
            self.server.render_changes.effect_calls.clear();
            self.server.runtime().world_mut().effect_calls.clear();
        }
        // Every connected client hears of a look put on, after the updates
        // that carry it.
        for dressed in std::mem::take(&mut self.dressed) {
            for &i in &active {
                send(i, ToClient::Dressed(dressed));
            }
        }
        let slots = self.server.runtime().take_material_slot_changes();
        if !slots.is_empty() {
            for &i in &active {
                send(i, ToClient::MaterialSlots(slots.clone()));
            }
        }
        // A server script's activation reaches the client whose character
        // holds the Tool.
        for activation in self.server.runtime().take_tool_activations() {
            let w = self.server.runtime().world();
            let holder = w.dom.parent(activation.tool);
            let client = active.iter().copied().find(|&i| {
                let Some(player) = self.clients[i].player else {
                    return false;
                };
                holder.is_some() && w.dom.ref_property(player, "Character") == holder
            });
            if let Some(i) = client {
                send(i, ToClient::ActivateTool(activation));
            }
        }
        self.route_outbox(&active, &mut send);
    }

    fn active(&self) -> Vec<usize> {
        self.clients
            .iter()
            .enumerate()
            .filter(|(_, c)| c.player.is_some())
            .map(|(i, _)| i)
            .collect()
    }

    fn replicate_until(&mut self, index: usize, at: u64, send: &mut dyn FnMut(usize, ToClient)) {
        self.restream(index..index + 1);
        let w = self.server.runtime().world();
        let link = &mut self.clients[index];
        if link.player.is_none() {
            return;
        }
        let updates = link.source.updates_until(&w.dom, at);
        if !updates.is_empty() {
            let time = w.scheduler.now();
            send(index, ToClient::Updates { time, updates });
        }
    }

    fn tell_clips(&mut self, active: &[usize], send: &mut dyn FnMut(usize, ToClient)) {
        for &i in active {
            let link = &mut self.clients[i];
            let Some(player) = link.player else {
                continue;
            };
            for clip in self
                .server
                .runtime()
                .offered_clips(player, &link.told_clips)
            {
                link.told_clips.insert(clip.id.clone());
                send(i, ToClient::Clip(Arc::new(clip)));
            }
        }
    }

    fn route_outbox(&mut self, active: &[usize], send: &mut dyn FnMut(usize, ToClient)) {
        self.tell_clips(active, send);
        let mut sends: Vec<(usize, RemoteKind)> = Vec::new();
        let outbox = self.server.runtime().take_outbox_at();
        if !outbox.is_empty() {
            self.note_changes();
        }
        for (at, msg) in outbox {
            let RemoteMessage { remote, kind, args } = msg;
            let mut queue = |index: usize, kind: RemoteKind| sends.push((index, kind));
            match kind {
                RemoteKind::FireClient { player } => {
                    for &i in active {
                        if self.clients[i].player == Some(player) {
                            queue(i, RemoteKind::FireClient { player });
                        }
                    }
                }
                RemoteKind::FireAllClients => {
                    for &i in active {
                        queue(i, RemoteKind::FireAllClients);
                    }
                }
                RemoteKind::InvokeClient { player, call } => {
                    match active
                        .iter()
                        .copied()
                        .find(|&i| self.clients[i].player == Some(player))
                    {
                        Some(i) => {
                            self.pending_invokes.insert(call, i);
                            queue(i, RemoteKind::InvokeClient { player, call });
                        }
                        None => self.server.runtime().deliver_reply(
                            call,
                            false,
                            &[NetValue::String(b"Player is not connected".to_vec())],
                        ),
                    }
                }
                RemoteKind::Reply { call, ok } => {
                    if let Some((index, original)) = self.calls.remove(&call)
                        && active.contains(&index)
                    {
                        queue(index, RemoteKind::Reply { call: original, ok });
                    }
                }
                RemoteKind::FireServer | RemoteKind::InvokeServer { .. } => {}
            }
            // The arguments are copied for each client but the last, which
            // takes them.
            for &(index, _) in &sends {
                self.replicate_until(index, at, send);
            }
            let last = sends.pop();
            for (index, kind) in sends.drain(..) {
                let message = RemoteMessage {
                    remote,
                    kind,
                    args: args.clone(),
                };
                send(index, ToClient::Remote(message));
            }
            if let Some((index, kind)) = last {
                let message = RemoteMessage { remote, kind, args };
                send(index, ToClient::Remote(message));
            }
        }
    }

    /// Take client `index`'s simulation of its character: the assembly of
    /// `part` moves there, as a script's move would, if its player's client
    /// owns it. One the server anchored is the server's: a pose the client
    /// sent before it heard so would undo the server's moves. Other clients see the move; the sender isn't sent its own
    /// move back (its later changes by the server's scripts do reach it).
    /// Physics writes fire no Changed signals, and neither does this.
    pub(super) fn apply_pose(
        &mut self,
        index: usize,
        player: InstanceId,
        part: InstanceId,
        cframe: rook_types::CFrame,
        [linear, angular]: [glam::Vec3; 2],
    ) {
        profiling::scope!("Server::apply_pose");
        self.note_changes();
        if self.clients[index].moved.contains_key(&part) {
            return;
        }
        let mut w = self.server.runtime().world_mut();
        // Found once for all of it: a vehicle's is hundreds of parts, and
        // its client sends a pose every frame.
        let Some(asm) = rook_physics::assembly::Assembly::of(&w.dom, part) else {
            return;
        };
        if rook_lua::assembly_owner(&mut w, &asm, part) != Some(player) {
            return;
        }
        let source = &self.clients[index].source;
        if !source.visible(&w.dom, part)
            && !(rook_physics::assembly::mechanism(&w.dom, part).into_iter())
                .any(|p| source.visible(&w.dom, p))
        {
            return;
        }
        let linear = (asm.members.iter().map(|m| m.part))
            .find(|p| self.written.contains(p))
            .and_then(|p| w.dom.vector3_property(p, "AssemblyLinearVelocity"))
            .unwrap_or(linear);
        let start = w.dom.journal().end();
        {
            let w = &mut *w;
            w.physics.note_ownership(&w.dom);
        }
        let moved =
            rook_physics::assembly::take_pose(&mut w.dom, &asm, part, cframe, [linear, angular]);
        if let Err(e) = moved {
            tracing::warn!("a client's character move failed: {e}");
        }
        {
            let w = &mut *w;
            w.physics.pass_over_owner_writes(&w.dom);
        }
        let source = &mut self.clients[index].source;
        for change in w.dom.journal().since(start) {
            if let rook_dom::Change::Property { id, property } = change
                && let Some(value) = w.dom.property(*id, *property)
            {
                source.echo(*id, *property, value);
            }
        }
        self.noted = w.dom.journal().end();
    }

    pub fn deliver(&mut self, index: usize, mut message: ToServer) {
        if self.player(index).is_none() {
            return;
        }
        self.note_changes();
        let Some(Admitted { kind, bytes }) = self.admit(index, &mut message, true) else {
            return;
        };
        let lanes = &mut self.clients[index].lanes;
        match kind {
            Some(kind) if !lanes.admits_now(kind) => self.put_off(index, kind, message, bytes),
            _ => self.receive(index, message, bytes),
        }
    }

    fn admit(&mut self, index: usize, message: &mut ToServer, arriving: bool) -> Option<Admitted> {
        let player = self.player(index)?;
        let admitted = {
            let w = self.server.runtime().world();
            let source = &self.clients[index].source;
            let sees = |id: InstanceId| {
                w.dom.contains(id)
                    && (!arriving
                        || source.visible(&w.dom, id)
                        || (self.left.get(&id)).is_some_and(|(to, _)| to.includes(player)))
            };
            admission::admit(&w.dom, &self.server.network, player, &sees, message)
        };
        match admitted {
            Ok(admitted) => Some(admitted),
            Err(why) => {
                if let ToServer::Remote(RemoteMessage { kind, .. }) = message {
                    match *kind {
                        RemoteKind::InvokeServer { call } => self.refuse(index, call, why),
                        RemoteKind::Reply { call, .. } => {
                            self.answer(index, call, false, &[NetValue::String(why.into())]);
                        }
                        _ => {}
                    }
                }
                None
            }
        }
    }

    fn refuse(&mut self, index: usize, call: u64, why: &str) {
        let reply = RemoteMessage {
            remote: None,
            kind: RemoteKind::Reply { call, ok: false },
            args: vec![NetValue::String(why.into())],
        };
        self.pending.push((index, ToClient::Remote(reply)));
    }

    fn answer(&mut self, index: usize, call: u64, ok: bool, args: &[NetValue]) {
        if self.pending_invokes.get(&call) == Some(&index) {
            self.pending_invokes.remove(&call);
            self.server.runtime().deliver_reply(call, ok, args);
        }
    }

    fn put_off(&mut self, index: usize, kind: Kind, message: ToServer, bytes: usize) {
        if kind == Kind::Unreliable {
            return;
        }
        let link = &mut self.clients[index];
        if link.held.take(bytes, &self.server.network) {
            link.lanes.wait(kind, message, bytes);
            return;
        }
        if let ToServer::Remote(RemoteMessage {
            remote: Some(remote),
            kind,
            ..
        }) = message
        {
            let invoke = match kind {
                RemoteKind::InvokeServer { call } => Some(call),
                _ => None,
            };
            self.discard(index, remote, invoke);
        }
    }

    fn discard(&mut self, index: usize, remote: InstanceId, invoke: Option<u64>) {
        if self.clients[index].held.tell_once() {
            waiting::tell_discarded(self.server.runtime(), remote, invoke.is_some());
        }
        if let Some(call) = invoke {
            self.refuse(index, call, "Remote function invocation discarded");
        }
    }

    fn receive_waiting(&mut self) {
        let now = self.server.now();
        for index in 0..self.clients.len() {
            let link = &mut self.clients[index];
            link.lanes.refill(now, &self.server.network);
            while let Some((mut message, bytes)) = self.clients[index].lanes.next() {
                self.clients[index].held.free(bytes);
                if self.admit(index, &mut message, false).is_some() {
                    self.receive(index, message, bytes);
                }
            }
        }
        for (from, bytes) in self.unheard.connected() {
            if let Some((index, _)) = from {
                self.clients[index].held.free(bytes);
            }
        }
        for remote in self.unheard.remotes() {
            if !waiting::is_there(self.server.runtime(), remote) {
                for call in self.unheard.remove(remote) {
                    self.release(&call);
                    self.refuse_call(&call, admission::NOT_REPLICATED);
                }
                continue;
            }
            while let Some(call) = self.unheard.next(self.server.runtime(), remote) {
                self.release(&call);
                call.run(self.server.runtime(), remote);
            }
        }
    }

    fn release(&mut self, call: &Call) {
        if let Some((index, _)) = call.from {
            self.clients[index].held.free(call.bytes);
        }
    }

    fn refuse_call(&mut self, call: &Call, why: &str) {
        if let Some((index, original)) = call.invoke.and_then(|call| self.calls.remove(&call)) {
            self.refuse(index, original, why);
        }
    }

    fn call(&mut self, index: usize, remote: InstanceId, call: Call) {
        let rt = self.server.runtime();
        if !waiting::is_there(rt, remote) {
            self.refuse_call(&call, admission::NOT_REPLICATED);
        } else if !self.unheard.queues(rt, remote, &call) {
            call.run(rt, remote);
        } else if (self.clients[index].held).take(call.bytes, &self.server.network) {
            self.unheard.push(remote, call);
        } else {
            let invoke = (call.invoke)
                .and_then(|call| self.calls.remove(&call))
                .map(|(_, original)| original);
            self.discard(index, remote, invoke);
        }
    }

    fn receive(&mut self, index: usize, msg: ToServer, bytes: usize) {
        let Some(player) = self.player(index) else {
            return;
        };
        let rt = self.server.runtime();
        match msg {
            ToServer::Heard { time } => {
                let now = self.server.now();
                let link = &mut self.clients[index];
                link.heard = link.heard.max(time.min(now));
                link.moved.retain(|_, sent| *sent > link.heard);
                rt.player_loaded(player);
            }
            ToServer::Click { detector, event } => {
                if let Ok(ud) = rt.push_instance(player) {
                    rt.fire_event(detector, event, ud);
                    rt.drain_deferred();
                }
            }
            ToServer::MoveTool { tool, parent, grip } => {
                let made = rt.repeat_tool_move(player, tool, parent);
                rt.drain_deferred();
                if let (Some(server), Some(client)) = (made, grip) {
                    self.clients[index].source.adopt(server, client);
                }
            }
            ToServer::ActivateTool(activation) => {
                rt.deliver_tool_activation(Some(player), activation);
            }
            ToServer::Prompt(action) => rt.deliver_prompt_action(player, action),
            ToServer::LeaveSeat { seat } => rt.leave_seat(player, seat),
            ToServer::HumanoidState(reported) => rt.client_humanoid_state(player, reported),
            ToServer::Sit { seat } => rt.sit_on_seat(player, seat),
            ToServer::Drive { seat, controls } => rt.drive_seat(player, seat, controls),
            ToServer::Pose {
                part,
                cframe,
                linear,
                angular,
            } => self.apply_pose(index, player, part, cframe, [linear, angular]),
            ToServer::Kick { message } => rt.request_kick(player, message),
            ToServer::Track(track) => rt.apply_track(Some(player), &track),
            ToServer::Clip(clip) => rt.receive_clip(Some(player), &clip),
            ToServer::DragStart {
                detector,
                clicked_part,
                ray,
                view_frame,
                hit_frame,
                mode_switch,
            } => {
                rt.world_drag_start(
                    player,
                    detector,
                    clicked_part,
                    ray,
                    view_frame,
                    hit_frame,
                    mode_switch,
                );
            }
            ToServer::DragContinue {
                detector,
                ray,
                view_frame,
                mode_switch,
            } => {
                rt.world_drag_continue(player, detector, ray, view_frame, mode_switch);
            }
            ToServer::DragEnd { detector } => {
                rt.world_drag_end(player, detector);
            }
            ToServer::Remote(RemoteMessage { remote, kind, args }) => {
                let invoke = match kind {
                    RemoteKind::FireServer => None,
                    RemoteKind::InvokeServer { call } => {
                        self.next_call += 1;
                        self.calls.insert(self.next_call, (index, call));
                        Some(self.next_call)
                    }
                    RemoteKind::Reply { call, ok } => return self.answer(index, call, ok, &args),
                    RemoteKind::FireClient { .. }
                    | RemoteKind::FireAllClients
                    | RemoteKind::InvokeClient { .. } => return,
                };
                if let Some(remote) = remote {
                    let from = Some((index, player));
                    let call = Call {
                        from,
                        invoke,
                        args,
                        bytes,
                    };
                    self.call(index, remote, call);
                }
            }
        }
    }
}

fn stamp(changes: &mut FxHashMap<InstanceId, f64>, time: f64) {
    for sent in changes.values_mut().filter(|sent| **sent == UNSENT) {
        *sent = time;
    }
}

/// StarterPlayer's properties a joining Player copies, as (StarterPlayer
/// name, Player name).
pub const STARTER_PLAYER_COPIES: [(&str, &str); 13] = [
    ("CameraMaxZoomDistance", "CameraMaxZoomDistance"),
    ("CameraMinZoomDistance", "CameraMinZoomDistance"),
    ("CameraMode", "CameraMode"),
    ("DevCameraOcclusionMode", "DevCameraOcclusionMode"),
    ("DevComputerCameraMovementMode", "DevComputerCameraMode"),
    ("DevComputerMovementMode", "DevComputerMovementMode"),
    ("DevTouchCameraMovementMode", "DevTouchCameraMode"),
    ("DevTouchMovementMode", "DevTouchMovementMode"),
    ("EnableMouseLockOption", "DevEnableMouseLock"),
    ("AutoJumpEnabled", "AutoJumpEnabled"),
    ("HealthDisplayDistance", "HealthDisplayDistance"),
    ("NameDisplayDistance", "NameDisplayDistance"),
    // Confirmed: creator-docs Player.CanLoadCharacterAppearance.
    ("LoadCharacterAppearance", "CanLoadCharacterAppearance"),
];
