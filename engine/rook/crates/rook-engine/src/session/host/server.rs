//! The server end: the server DataModel, a link per joined client, and
//! what each client is sent and delivers.

use super::*;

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
    /// A leaving client still gets the frame that removes its player.
    pub(super) final_updates: bool,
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
    dressed: Vec<rook_lua::Dressed>,
    /// Stepped only when told ([`ServerHost::set_lockstep`]).
    lockstep: bool,
    /// Session key counter: each joined client gets a fresh connection key.
    next_session: u64,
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
        self.spawning.retain(|(p, _)| *p != player);
        self.dead.retain(|_, (p, _)| *p != player);
        let character = self.server.runtime().remove_player(player, reason.value());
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
        let mut source = Source::new(Some(player));
        let (snapshot, signal_behavior) = {
            let w = self.server.runtime().world();
            (source.snapshot(&w.dom), w.signal_behavior)
        };
        let dressed = self.server.runtime().dressed();
        self.clients.push(Link {
            source,
            player: Some(player),
            replicator: Some(replicator),
            owned: rook_lua::OwnedHere::default(),
            final_updates: false,
        });
        Ok((
            self.clients.len() - 1,
            Joined {
                snapshot,
                player,
                signal_behavior,
                dressed,
                session_key,
            },
        ))
    }

    /// One frame of the server: players whose looks arrived and dead ones
    /// whose `Players.RespawnTime` passed spawn first, and characters that
    /// died during it are noticed after.
    pub fn step(&mut self) {
        self.drain_kick_requests();
        let now = self.server.now();
        let mut due = Vec::new();
        if self.lockstep && self.waiting_on_avatars() {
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

    /// Fire `Died` for players' Humanoids whose health reached 0, and set
    /// their respawn (creator-docs Players.RespawnTime; measured in Studio
    /// 0.744: the new character came 5.3 s after Died with the default 5).
    /// Approximation: the body stays whole until health and death (M9
    /// step 4) break its joints.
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
                    let health = dom.number_property(humanoid, "Health_XML")?;
                    (health <= 0.0 && !self.dead.contains_key(&humanoid))
                        .then(|| (humanoid, player, auto_loads.then_some(now + respawn_time)))
                })
                .collect()
        };
        for (humanoid, player, respawn) in died {
            self.dead.insert(humanoid, (player, respawn));
            self.server.runtime().fire_event(humanoid, "Died", ());
            self.server.runtime().drain_deferred();
        }
    }

    /// The replicated changes since the last call, for each client in turn.
    /// Afterwards the server's journal is trimmed.
    pub fn updates(&mut self) -> Vec<ToClient> {
        let updates = {
            let w = self.server.runtime().world();
            let time = w.scheduler.now();
            self.clients
                .iter_mut()
                .map(|c| {
                    let send = c.player.is_some() || c.final_updates;
                    c.final_updates = false;
                    ToClient::Updates {
                        time,
                        updates: if send {
                            c.source.updates(&w.dom)
                        } else {
                            Vec::new()
                        },
                    }
                })
                .collect()
        };
        self.server.trim_journal();
        // What the looks put on wear is in these updates, so the clients
        // can hear of them from now.
        self.dressed.extend(self.server.runtime().take_dressed());
        updates
    }

    /// Remote calls the server's scripts made since the last call, by the
    /// client each goes to. An invoke to a player with no client fails at
    /// once.
    pub fn outgoing(&mut self) -> Vec<(usize, ToClient)> {
        self.drain_kick_requests();
        let mut out = std::mem::take(&mut self.pending);
        let active: Vec<usize> = self
            .clients
            .iter()
            .enumerate()
            .filter(|(_, c)| c.player.is_some())
            .map(|(i, _)| i)
            .collect();
        // Each connected client hears what it owns when that changes.
        for &i in &active {
            let Some(player) = self.clients[i].player else {
                continue;
            };
            let owned = rook_lua::owned_by(&mut self.server.runtime().world_mut(), player);
            if owned != self.clients[i].owned {
                self.clients[i].owned = owned.clone();
                out.push((i, ToClient::Owned(owned)));
            }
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
                    out.push((i, ToClient::Effects(calls.clone())));
                }
                out.push((last, ToClient::Effects(calls)));
            }
        } else if !self.server.drawn() {
            // No client and no renderer of its own: nobody draws them.
            self.server.render_changes.effect_calls.clear();
            self.server.runtime().world_mut().effect_calls.clear();
        }
        // Every connected client hears of a look put on, after the updates
        // that carry it.
        for dressed in std::mem::take(&mut self.dressed) {
            out.extend(active.iter().map(|&i| (i, ToClient::Dressed(dressed))));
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
                out.push((i, ToClient::ActivateTool(activation)));
            }
        }
        let mut sends: Vec<(usize, RemoteKind)> = Vec::new();
        for msg in self.server.runtime().take_outbox() {
            let RemoteMessage { remote, kind, args } = msg;
            let mut send = |index: usize, kind: RemoteKind| sends.push((index, kind));
            match kind {
                RemoteKind::FireClient { player } => {
                    for &i in &active {
                        if self.clients[i].player == Some(player) {
                            send(i, RemoteKind::FireClient { player });
                        }
                    }
                }
                RemoteKind::FireAllClients => {
                    for &i in &active {
                        send(i, RemoteKind::FireAllClients);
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
                            send(i, RemoteKind::InvokeClient { player, call });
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
                        send(index, RemoteKind::Reply { call: original, ok });
                    }
                }
                RemoteKind::FireServer | RemoteKind::InvokeServer { .. } => {}
            }
            // The arguments are copied for each client but the last, which
            // takes them.
            let last = sends.pop();
            for (index, kind) in sends.drain(..) {
                let message = RemoteMessage {
                    remote,
                    kind,
                    args: args.clone(),
                };
                out.push((index, ToClient::Remote(message)));
            }
            if let Some((index, kind)) = last {
                let message = RemoteMessage { remote, kind, args };
                out.push((index, ToClient::Remote(message)));
            }
        }
        out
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
        let mut w = self.server.runtime().world_mut();
        // Found once for all of it: a vehicle's is hundreds of parts, and
        // its client sends a pose every frame.
        let Some(asm) = rook_physics::assembly::Assembly::of(&w.dom, part) else {
            return;
        };
        if rook_lua::assembly_owner(&mut w, &asm, part) != Some(player) {
            return;
        }
        let start = w.dom.journal().end();
        let moved =
            rook_physics::assembly::take_pose(&mut w.dom, &asm, part, cframe, [linear, angular]);
        if let Err(e) = moved {
            tracing::warn!("a client's character move failed: {e}");
        }
        let source = &mut self.clients[index].source;
        for change in w.dom.journal().since(start) {
            if let rook_dom::Change::Property { id, property } = change
                && let Some(value) = w.dom.property(*id, *property)
            {
                source.echo(*id, *property, value);
            }
        }
    }

    pub fn deliver(&mut self, index: usize, msg: ToServer) {
        let Some(player) = self.player(index) else {
            return;
        };
        let rt = self.server.runtime();
        match msg {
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
            ToServer::Drive { seat, controls } => rt.drive_seat(player, seat, controls),
            ToServer::Pose {
                part,
                cframe,
                linear,
                angular,
            } => self.apply_pose(index, player, part, cframe, [linear, angular]),
            ToServer::Kick { message } => rt.request_kick(player, message),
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
            ToServer::Remote(RemoteMessage { remote, kind, args }) => match kind {
                RemoteKind::FireServer => {
                    if let Some(r) = remote {
                        rt.deliver_event(r, Some(player), &args);
                    }
                }
                RemoteKind::InvokeServer { call } => {
                    self.next_call += 1;
                    self.calls.insert(self.next_call, (index, call));
                    if let Some(r) = remote {
                        self.server.runtime().deliver_invoke(
                            r,
                            Some(player),
                            self.next_call,
                            &args,
                        );
                    }
                }
                RemoteKind::Reply { call, ok } => {
                    self.pending_invokes.remove(&call);
                    rt.deliver_reply(call, ok, &args);
                }
                RemoteKind::FireClient { .. }
                | RemoteKind::FireAllClients
                | RemoteKind::InvokeClient { .. } => {}
            },
        }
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
