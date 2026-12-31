//! A client end: its DataModel, the replication sink mapping its
//! instances to the server's, and what it sends back.

use super::waiting::{Call, Held, Unheard};
use super::*;
use rook_lua_characters::prelude::*;
use rook_lua_characters::{WalkGoal, WalkOrder};
use rook_lua_space::SpaceRuntime;

/// A client end: its DataModel and how its instances map to the server's.
#[derive(Debug)]
pub struct ClientHost {
    pub(super) client: DataModel,
    pub(super) sink: Sink,
    /// Invokes from the server delivered here, by our number: the server's
    /// number for the call.
    pub(super) calls: FxHashMap<u64, u64>,
    pub(super) next_call: u64,
    /// Effect calls on instances that hadn't replicated yet (created and
    /// called in the same server frame), tried again after the next
    /// updates.
    pub(super) early_effects: Vec<(InstanceId, EffectCall)>,
    /// The pose last sent for each assembly the client owns, by the
    /// server's id of its root, so a still one sends nothing.
    pub(super) last_poses: FxHashMap<InstanceId, ToServer>,
    rested: rustc_hash::FxHashSet<InstanceId>,
    /// The VehicleSeat driven and its controls, as last sent.
    last_driving: Option<(InstanceId, [f32; 2])>,
    /// What the server last said this client owns, by the server's ids.
    pub(super) owned: rook_lua::OwnedHere,
    /// ClickDetector hovers the frame's own mouse refresh found, to send.
    pub(super) hover_out: Vec<ToServer>,
    /// Set once the server disconnects or kicks this client: it stops
    /// simulating, accepting input and sending messages.
    disconnected: Option<Disconnect>,
    /// The ClientReplicator this connection created, until torn down.
    replicator: Option<InstanceId>,
    heard: Option<f64>,
    updated: bool,
    unheard: Unheard,
    held: Held,
}

impl ClientHost {
    /// A client DataModel built from what the server sent on joining, with
    /// its LocalScripts started. `present` is the input devices already
    /// there, such as pads plugged in before launch: the client hears them
    /// before its scripts start, as Studio lists a pad plugged in before
    /// launch from the start (measured). Roblox's own scripts need it: the
    /// shortcut bar reads each button's picture once, when it starts.
    pub fn new(
        joined: &Joined,
        options: &Options,
        present: &[InputEvent],
    ) -> Result<Self, EngineError> {
        let mut client = DataModel::new_client(options)?;
        client.set_auto_trim(false);
        let mut sink = Sink::new();
        let mut replicator = None;
        let mut replicator_player = None;
        let join_data = client
            .runtime()
            .lua()
            .create_table()
            .map_err(|e| EngineError::Lua(e.to_string()))?;
        {
            let mut w = client.runtime().world_mut();
            sink.snapshot(&joined.snapshot, &mut w.dom);
            w.signal_behavior = joined.signal_behavior;
            w.session_key = Some(joined.session_key);
            if let Some(local) = sink.client_id(joined.player) {
                w.join_data.insert(local, join_data);
            }
            let can_chat = sink
                .client_id(joined.player)
                .and_then(|id| w.dom.number_property(id, "UserId"))
                .is_some_and(|id| {
                    w.chat_permissions
                        .as_ref()
                        .is_some_and(|p| p.groups.contains_key(&(id as i64)))
                });
            let dom = &mut w.dom;
            dom.journal_mut().set_enabled(false);
            if let (Some(local), Some(players)) =
                (sink.client_id(joined.player), dom.find_service("Players"))
            {
                if let Some(pid) = dom.property_id(players, "LocalPlayer") {
                    dom.load_property(players, pid, Value::Ref(Some(local.to_ref())));
                }
                if can_chat {
                    crate::chat::set_up_local_player(dom, local);
                }
                // PlayerScripts exists only on the client.
                if let Ok(ps) = dom.create_by_name("PlayerScripts") {
                    dom.attach_unchecked(ps, local);
                    let starter = dom
                        .find_service("StarterPlayer")
                        .and_then(|sp| dom.find_first_child(sp, "StarterPlayerScripts", false));
                    if let Some(starter) = starter {
                        for child in dom.children(starter).to_vec() {
                            let copy = dom.copy_instance(child);
                            dom.attach_unchecked(copy, ps);
                        }
                    }
                }
                if let Some(network) = dom.find_service("NetworkClient")
                    && let Ok(created) = dom.create_by_name("ClientReplicator")
                {
                    dom.attach_unchecked(created, network);
                    replicator = Some(created);
                    replicator_player = Some(local);
                }
            }
            dom.journal_mut().set_enabled(true);
            if let (Some(created), Some(player)) = (replicator, replicator_player) {
                w.network_replicators.insert(created, Some(player));
            }
        }
        client.reset_cursors();
        client.ensure_mouse();
        if let Some((width, height)) = options.window {
            client.set_viewport(width, height);
        }
        for event in present {
            client.input(event.clone());
        }
        let starter = options
            .core_scripts
            .as_ref()
            .and_then(|patch| patch.install(&client));
        client.note_camera_scripts();
        // Looks already on when the snapshot was taken are loaded here
        // from the start; nobody hears of them.
        for &character in &joined.dressed {
            if let Some(character) = sink.client_id(character) {
                client
                    .runtime()
                    .look_replicated(rook_lua_characters::Dressed {
                        character,
                        player: None,
                    });
            }
        }
        replicate_slots(&client, &sink, &joined.material_slots);
        let unheard = Unheard::default();
        unheard.share_with(client.runtime());
        if let Some(args) = &joined.studio_test {
            client.begin_studio_test(args)?;
        }
        client.start_with_core_script(starter);
        Ok(Self {
            client,
            sink,
            calls: FxHashMap::default(),
            next_call: 0,
            early_effects: Vec::new(),
            last_poses: FxHashMap::default(),
            rested: Default::default(),
            last_driving: None,
            owned: rook_lua::OwnedHere::default(),
            hover_out: Vec::new(),
            disconnected: None,
            replicator,
            heard: None,
            updated: false,
            unheard,
            held: Held::default(),
        })
    }

    /// Whether this client is still connected and simulating.
    pub fn is_connected(&self) -> bool {
        self.disconnected.is_none()
    }

    /// What disconnected this client, with the notice to show (no message
    /// means the default notice).
    pub fn disconnect_notice(&self) -> Option<&Disconnect> {
        self.disconnected.as_ref()
    }

    /// Hand effect calls to the client's renderer, by the client's ids;
    /// with `keep`, those on instances it doesn't have yet wait for the
    /// next updates.
    pub(super) fn effect_calls(
        client: &DataModel,
        sink: &Sink,
        early: &mut Vec<(InstanceId, EffectCall)>,
        calls: &[(InstanceId, EffectCall)],
        keep: bool,
    ) {
        let mut w = client.runtime().world_mut();
        for (id, call) in calls {
            match sink.client_id(*id) {
                Some(local) => w.note_effect(local, call.clone()),
                None if keep => early.push((*id, call.clone())),
                None => {}
            }
        }
    }

    pub fn client(&self) -> &DataModel {
        &self.client
    }

    pub fn client_mut(&mut self) -> &mut DataModel {
        &mut self.client
    }

    /// One frame of the client.
    pub fn step(&mut self) {
        if self.disconnected.is_some() {
            return;
        }
        self.receive_waiting();
        self.greet_npcs();
        self.client.step();
        self.virtual_clicks();
        self.drag_inputs();
        self.settle();
        self.hover();
    }

    /// One frame of the client, `dt` seconds long.
    pub fn step_by(&mut self, dt: f64) {
        if self.disconnected.is_some() {
            return;
        }
        self.receive_waiting();
        self.greet_npcs();
        self.client.step_by(dt);
        self.virtual_clicks();
        self.drag_inputs();
        self.settle();
        self.hover();
    }

    fn greet_npcs(&mut self) {
        self.client.greet_npcs |= std::mem::take(&mut self.updated);
    }

    fn settle(&mut self) {
        {
            let rt = self.client.runtime();
            let w = rt.world();
            self.sink.observe_local(&w.dom);
        }
        self.client.trim_journal();
        self.forget_freed();
    }

    /// Fire ClickDetectors virtual input this frame touched, sending the
    /// server its copies.
    fn virtual_clicks(&mut self) {
        let clicks = self.client.take_virtual_clicks();
        if clicks.is_empty() {
            return;
        }
        let out = self.fire_clicks(clicks);
        self.hover_out.extend(out);
    }

    fn drag_inputs(&mut self) {
        let messages = self.drag_messages();
        self.hover_out.extend(messages);
    }

    fn drag_messages(&mut self) -> Vec<ToServer> {
        let drags = self.client.take_drag_input();
        let sink = &self.sink;
        drags
            .into_iter()
            .filter_map(|drag| match drag {
                crate::bridges::input::DragInput::Start {
                    detector,
                    clicked_part,
                    ray,
                    view_frame,
                    hit_frame,
                    mode_switch,
                } => Some(ToServer::DragStart {
                    detector: sink.server_id(detector)?,
                    clicked_part: sink.server_id(clicked_part)?,
                    ray,
                    view_frame,
                    hit_frame,
                    mode_switch,
                }),
                crate::bridges::input::DragInput::Continue {
                    detector,
                    ray,
                    view_frame,
                    mode_switch,
                } => Some(ToServer::DragContinue {
                    detector: sink.server_id(detector)?,
                    ray,
                    view_frame,
                    mode_switch,
                }),
                crate::bridges::input::DragInput::End { detector } => Some(ToServer::DragEnd {
                    detector: sink.server_id(detector)?,
                }),
            })
            .collect()
    }

    /// Copies the client's scripts destroyed and its trim freed are no
    /// longer the server's instances' (their slots may be reused).
    pub(super) fn forget_freed(&mut self) {
        let freed = self.client.take_freed();
        if freed.is_empty() {
            return;
        }
        for id in freed {
            self.sink.forget(id);
        }
    }

    /// The mouse sees what's under it after the frame moved the camera and
    /// the world, as Mouse.Hit follows the camera in Roblox while the
    /// mouse holds still.
    pub(super) fn hover(&mut self) {
        let clicks = self.client.refresh_hover();
        let out = self.fire_clicks(clicks);
        self.hover_out.extend(out);
    }

    pub fn deliver(&mut self, msg: &ToClient) {
        self.deliver_shared(msg, None);
    }

    pub(crate) fn deliver_shared(
        &mut self,
        msg: &ToClient,
        shared: Option<&mut dyn rook_dom::PropertySharing>,
    ) {
        if self.disconnected.is_some() {
            match msg {
                ToClient::Updates { updates, .. } if !updates.is_empty() => {}
                _ => return,
            }
        }
        let rt = self.client.runtime();
        match msg {
            &ToClient::Updates { time, ref updates } => {
                let connected = self.disconnected.is_none();
                let (start, local, before, removing) = {
                    let w = rt.world();
                    let start = w.dom.journal().end();
                    let local = connected.then(|| w.dom.local_player()).flatten();
                    let character =
                        |dom: &rook_dom::Dom| local.and_then(|p| dom.ref_property(p, "Character"));
                    let before = character(&w.dom);
                    let replaces = connected
                        && before.is_some_and(|old| {
                            let server_local = local.and_then(|p| self.sink.server_id(p));
                            let server_old = self.sink.server_id(old);
                            server_old.is_some()
                                && updates.iter().any(|u| match u {
                                    Update::Hide(id) | Update::Destroying(id) => {
                                        Some(*id) == server_old
                                    }
                                    Update::Property { id, value, .. } => {
                                        Some(*id) == server_local
                                            && match value {
                                                Value::Ref(r) => {
                                                    r.map(InstanceId::from_ref) != server_old
                                                }
                                                _ => false,
                                            }
                                    }
                                    _ => false,
                                })
                        });
                    (
                        start,
                        local,
                        before,
                        (replaces && before.is_some()).then_some(before).flatten(),
                    )
                };
                if let (Some(old), Some(player)) = (removing, local)
                    && let Ok(ud) = rt.push_instance(old)
                {
                    rt.fire_event(player, "CharacterRemoving", ud);
                    rt.drain_deferred();
                }
                let others: Vec<_> = other_characters(rt)
                    .into_iter()
                    .map(|(player, old)| (player, old, old.and_then(|c| rt.push_instance(c).ok())))
                    .collect();
                let (mut batch, deaths) = {
                    let mut w = rt.world_mut();
                    let mut deaths = Vec::new();
                    for update in updates {
                        if let Update::Property { id, property, .. } = update
                            && w.dom.database().property(*property).name == "Health_XML"
                            && let Some(h) = self.sink.client_id(*id)
                            && w.dom.is_a(h, "Humanoid")
                            && w.dom
                                .number_property(h, "Health_XML")
                                .is_some_and(|v| v > 0.0)
                            && !deaths.contains(&h)
                        {
                            deaths.push(h);
                        }
                    }
                    (self.sink.begin_shared(&mut w.dom, shared), deaths)
                };
                let mut unheard = start;
                loop {
                    let hidden = self
                        .sink
                        .resume(&mut batch, updates, &mut rt.world_mut().dom);
                    let Some(hidden) = hidden else {
                        break;
                    };
                    if connected && rt.hears_removing(hidden) {
                        self.sink.settle(&mut rt.world_mut().dom);
                        rt.dispatch_replicated(unheard);
                        self.sink.record(&mut batch, &rt.world().dom);
                        let (leaving, told) = rt.announce_hidden(hidden);
                        self.sink.announced(&mut batch, leaving, told);
                        unheard = rt.world().dom.journal().end();
                    }
                }
                let (local, added, deaths) = {
                    let mut w = rt.world_mut();
                    let mut deaths = deaths;
                    let character =
                        |dom: &rook_dom::Dom| local.and_then(|p| dom.ref_property(p, "Character"));
                    deaths.retain(|&h| {
                        w.dom.get(h).is_some()
                            && w.dom
                                .number_property(h, "Health_XML")
                                .is_some_and(|v| v <= 0.0)
                            && w.dom
                                .find_service("Workspace")
                                .is_some_and(|ws| w.dom.is_ancestor_of(ws, h))
                    });
                    let w = &mut *w;
                    if connected {
                        w.physics.receive_placements(self.sink.take_placed());
                        w.physics.receive_updates(&mut w.dom, time);
                        self.keep_owned_velocities(&mut w.dom, updates);
                    }
                    let after = character(&w.dom);
                    let added = (after != before).then_some(after).flatten();
                    (local, added, deaths)
                };
                if !connected {
                    return;
                }
                self.heard = Some(time);
                self.updated = true;
                rt.dispatch_replicated(unheard);
                let joined: Vec<InstanceId> = other_characters(rt)
                    .into_iter()
                    .map(|(player, _)| player)
                    .filter(|&p| others.iter().all(|&(known, ..)| known != p))
                    .collect();
                let players = rt.world().dom.find_service("Players");
                for player in joined {
                    if let Some(players) = players
                        && let Ok(ud) = rt.push_instance(player)
                    {
                        rt.fire_event(players, "PlayerAdded", ud);
                        rt.drain_deferred();
                    }
                }
                for (player, old, removed) in others {
                    let now = {
                        let w = rt.world();
                        if w.dom.is_destroyed(player) {
                            continue;
                        }
                        w.dom.ref_property(player, "Character")
                    };
                    if now == old {
                        continue;
                    }
                    if let Some(ud) = removed {
                        rt.fire_event(player, "CharacterRemoving", ud);
                        rt.drain_deferred();
                    }
                    if let Some(character) = now
                        && let Ok(ud) = rt.push_instance(character)
                    {
                        rt.fire_event(player, "CharacterAdded", ud);
                        rt.drain_deferred();
                    }
                }
                for humanoid in deaths {
                    rt.death_replicated(humanoid);
                }
                // Parts the client was told it owns before they arrived
                // are its own now.
                self.apply_owned();
                let early = std::mem::take(&mut self.early_effects);
                Self::effect_calls(
                    &self.client,
                    &self.sink,
                    &mut self.early_effects,
                    &early,
                    false,
                );
                // A local Character property change fires CharacterAdded
                // on the client too. CharacterRemoving already fired before
                // the update when an old character was there.
                if let (Some(local), Some(character)) = (local, added)
                    && let Ok(ud) = rt.push_instance(character)
                {
                    rt.fire_event(local, "CharacterAdded", ud);
                    rt.drain_deferred();
                    self.follow_character(character);
                }
            }
            &ToClient::PlayerLeft {
                player,
                character,
                reason,
            } => {
                let Some(player) = self.sink.client_id(player) else {
                    return;
                };
                rt.world_mut().join_data.remove(&player);
                let character = character.and_then(|c| self.sink.client_id(c));
                let other = rt.world().dom.local_player() != Some(player);
                if other
                    && let Some(character) = character
                    && rt.world().dom.ref_property(player, "Character") == Some(character)
                    && let Ok(ud) = rt.push_instance(character)
                {
                    let start = rt.world().dom.journal().end();
                    {
                        let mut w = rt.world_mut();
                        let _ = w.dom.set_parent(character, None);
                        let _ = w
                            .dom
                            .set_property_by_name(player, "Character", Value::Ref(None));
                    }
                    rt.dispatch_replicated(start);
                    rt.fire_event(player, "CharacterRemoving", ud);
                    rt.drain_deferred();
                }
                let players = rt.world().dom.find_service("Players");
                if let Some(players) = players {
                    let reason = rt
                        .push_enum_item("PlayerExitReason", reason.value())
                        .unwrap_or(mlua::Value::Nil);
                    if let Ok(ud) = rt.push_instance(player) {
                        rt.fire_event(players, "PlayerRemoving", (ud, reason));
                        rt.drain_deferred();
                    }
                }
                if !other
                    && let Some(character) = character
                    && let Ok(ud) = rt.push_instance(character)
                {
                    rt.fire_event(player, "CharacterRemoving", ud);
                    rt.drain_deferred();
                }
            }
            &ToClient::Disconnected {
                reason,
                ref message,
            } => {
                {
                    let mut w = rt.world_mut();
                    w.session_key = None;
                    if let Some(local) = w.dom.local_player() {
                        w.join_data.remove(&local);
                    }
                    if let Some(replicator) = self.replicator.take() {
                        w.network_replicators.remove(&replicator);
                        drop(w);
                        rt.destroy(replicator);
                    }
                }
                self.disconnected = Some(Disconnect {
                    reason,
                    message: message.clone(),
                });
                self.owned = rook_lua::OwnedHere::default();
                self.hover_out.clear();
                self.last_poses.clear();
                self.rested.clear();
                self.early_effects.clear();
                self.calls.clear();
                self.unheard.clear();
                self.held = Held::default();
                self.clear_local_player();
            }
            ToClient::HumanoidStates(states) => {
                for &(server, state) in states {
                    if let Some(humanoid) = self.sink.client_id(server) {
                        rt.state_replicated(humanoid, state);
                    }
                }
            }
            ToClient::Walks(orders) => {
                for order in orders {
                    let goal = match order.goal {
                        WalkGoal::To { point, part } => WalkGoal::To {
                            point,
                            part: part.and_then(|part| self.sink.client_id(part)),
                        },
                        toward @ WalkGoal::Toward(_) => toward,
                    };
                    if let Some(humanoid) = self.sink.client_id(order.humanoid) {
                        rt.walk_ordered(WalkOrder {
                            humanoid,
                            goal,
                            ..*order
                        });
                    }
                }
            }
            ToClient::Died(humanoids) => {
                for &server in humanoids {
                    if let Some(humanoid) = self.sink.client_id(server) {
                        rt.death_replicated(humanoid);
                    }
                }
            }
            ToClient::Owned(owned) => {
                self.owned = owned.clone();
                self.apply_owned();
            }
            &ToClient::Dressed(dressed) => {
                // A character that went since isn't dressed here.
                if let Some(character) = self.sink.client_id(dressed.character) {
                    rt.look_replicated(rook_lua_characters::Dressed {
                        character,
                        player: dressed.player.and_then(|p| self.sink.client_id(p)),
                    });
                }
            }
            ToClient::Clip(clip) => rt.receive_clip(None, clip),
            ToClient::Tracks(tracks) => {
                for mut message in tracks.iter().cloned() {
                    if let TrackChange::Play {
                        ref mut animator, ..
                    } = message.change
                    {
                        let Some(local) = self.sink.client_id(*animator) else {
                            continue;
                        };
                        *animator = local;
                    }
                    rt.apply_track(None, &message);
                }
            }
            ToClient::MaterialSlots(changes) => {
                replicate_slots(&self.client, &self.sink, changes);
            }
            &ToClient::ActivateTool(activation) => {
                if let Some(tool) = self.sink.client_id(activation.tool) {
                    rt.deliver_tool_activation(None, ToolActivation { tool, ..activation });
                }
            }
            ToClient::Effects(calls) => {
                Self::effect_calls(
                    &self.client,
                    &self.sink,
                    &mut self.early_effects,
                    calls,
                    true,
                );
            }
            ToClient::Remote(RemoteMessage { remote, kind, args }) => {
                let args: Vec<NetValue> = args
                    .iter()
                    .cloned()
                    .map(|mut a| {
                        a.map_instances(&|id| self.sink.client_id(id));
                        a
                    })
                    .collect();
                let remote = remote.and_then(|r| self.sink.client_id(r));
                match kind {
                    RemoteKind::FireClient { .. } | RemoteKind::FireAllClients => {
                        if let Some(r) = remote {
                            self.call(r, None, args);
                        }
                    }
                    RemoteKind::InvokeClient { call, .. } => match remote {
                        Some(r) => {
                            self.next_call += 1;
                            self.calls.insert(self.next_call, *call);
                            self.call(r, Some(self.next_call), args);
                        }
                        None => self.refuse(*call, admission::NOT_REPLICATED),
                    },
                    RemoteKind::Reply { call, ok } => rt.deliver_reply(*call, *ok, &args),
                    RemoteKind::FireServer | RemoteKind::InvokeServer { .. } => {}
                }
            }
        }
    }

    fn call(&mut self, remote: InstanceId, invoke: Option<u64>, args: Vec<NetValue>) {
        let bytes = rook_lua::size_within(&args, usize::MAX).unwrap_or(0) + size_of::<Call>();
        let call = Call {
            from: None,
            invoke,
            args,
            bytes,
        };
        let rt = self.client.runtime();
        if !self.unheard.queues(rt, remote, &call) {
            call.run(rt, remote);
        } else if self.held.take(bytes, &self.client.network) {
            self.unheard.push(remote, call);
        } else {
            if self.held.tell_once() {
                waiting::tell_discarded(rt, remote, invoke.is_some());
            }
            if let Some(original) = invoke.and_then(|call| self.calls.remove(&call)) {
                self.refuse(original, "Remote function invocation discarded");
            }
        }
    }

    fn refuse(&mut self, call: u64, why: &str) {
        self.hover_out.push(ToServer::Remote(RemoteMessage {
            remote: None,
            kind: RemoteKind::Reply { call, ok: false },
            args: vec![NetValue::String(why.into())],
        }));
    }

    fn receive_waiting(&mut self) {
        for (_, bytes) in self.unheard.connected() {
            self.held.free(bytes);
        }
        for remote in self.unheard.remotes() {
            if !waiting::is_there(self.client.runtime(), remote) {
                for call in self.unheard.remove(remote) {
                    self.held.free(call.bytes);
                    if let Some(original) = call.invoke.and_then(|call| self.calls.remove(&call)) {
                        self.refuse(original, admission::NOT_REPLICATED);
                    }
                }
                continue;
            }
            while let Some(call) = self.unheard.next(self.client.runtime(), remote) {
                self.held.free(call.bytes);
                call.run(self.client.runtime(), remote);
            }
        }
    }

    /// Clear the client-side `Players.LocalPlayer` when this client is
    /// disconnected, so no script keeps a stale local player.
    fn clear_local_player(&self) {
        let rt = self.client.runtime();
        let mut w = rt.world_mut();
        if let Some(players) = w.dom.find_service("Players")
            && let Some(pid) = w.dom.property_id(players, "LocalPlayer")
        {
            w.dom.load_property(players, pid, Value::Ref(None));
        }
    }

    /// The camera follows a new character: after `CharacterAdded`, the
    /// current camera's CameraSubject becomes its Humanoid and its
    /// CameraType goes back to Custom (Observed, also after a script made
    /// it Scriptable; the PlayerModule sets neither).
    pub(super) fn follow_character(&self, character: InstanceId) {
        let humanoid = {
            let w = self.client.runtime().world();
            w.dom.find_first_child_of_class(character, "Humanoid")
        };
        let (Some(humanoid), Some(camera)) = (humanoid, self.client.current_camera()) else {
            return;
        };
        let custom = rook_reflection::database()
            .enum_by_name("CameraType")
            .and_then(|e| e.items.iter().find(|(name, _)| *name == "Custom"))
            .map(|&(_, value)| value);
        if let Some(custom) = custom {
            self.client
                .set_property(camera, "CameraType", Value::Enum(custom));
        }
        self.client
            .set_property(camera, "CameraSubject", Value::Ref(Some(humanoid.to_ref())));
    }

    fn keep_owned_velocities(&self, dom: &mut rook_dom::Dom, updates: &[Update]) {
        for update in updates {
            if let Update::Property {
                id,
                property,
                value,
            } = update
                && self.owned.parts.binary_search(id).is_ok()
                && matches!(
                    dom.database().property(*property).name,
                    "AssemblyLinearVelocity" | "AssemblyAngularVelocity"
                )
                && let Some(part) = self.sink.client_id(*id)
            {
                dom.load_property(part, *property, value.clone());
            }
        }
    }

    /// Give the client's world what it owns, by its own ids: those it
    /// has yet to hear of are taken when they arrive.
    fn apply_owned(&self) {
        let mut parts: Vec<InstanceId> = (self.owned.parts.iter())
            .filter_map(|&p| self.sink.client_id(p))
            .collect();
        parts.sort_unstable();
        let owned = rook_lua::OwnedHere {
            parts,
            character: self.owned.character,
        };
        let mut w = self.client.runtime().world_mut();
        if w.owned_here != owned {
            w.owned_here = owned;
        }
    }

    /// Where the client's simulation has each assembly it owns, by the
    /// server's ids: its root part's CFrame and its velocities.
    pub(crate) fn owned_poses(&mut self) -> (Vec<InstanceId>, Vec<ToServer>) {
        let w = self.client.runtime().world();
        let character = (w.dom.local_player()).and_then(|p| rook_lua::character_root(&w.dom, p));
        let mut roots: Vec<InstanceId> = (character.into_iter())
            .chain(
                w.owned_here
                    .parts
                    .iter()
                    .filter_map(|&p| w.physics.root_of(p)),
            )
            .filter(|&root| w.physics.simulates(root))
            .collect();
        roots.sort_unstable();
        roots.dedup();
        self.rested.retain(|root| roots.binary_search(root).is_ok());
        let poses = (roots.iter().copied())
            .filter(|&root| {
                if w.physics.sleeps(root) {
                    self.rested.insert(root)
                } else {
                    self.rested.remove(&root);
                    true
                }
            })
            .filter_map(|root| {
                let velocity = |name| w.dom.vector3_property(root, name).unwrap_or_default();
                Some(ToServer::Pose {
                    part: self.sink.server_id(root)?,
                    cframe: w.dom.cframe_property(root, "CFrame")?,
                    linear: velocity("AssemblyLinearVelocity"),
                    angular: velocity("AssemblyAngularVelocity"),
                })
            })
            .collect();
        let sent = roots.iter().filter_map(|&root| self.sink.server_id(root));
        let mut sent: Vec<InstanceId> = sent.collect();
        sent.sort_unstable();
        (sent, poses)
    }

    /// Remote calls, Tool moves and the character's pose since the last
    /// call (a pose only when it changed). An invoke of a RemoteFunction
    /// the server doesn't share fails at once.
    pub fn outgoing(&mut self) -> Vec<ToServer> {
        if self.disconnected.is_some() {
            return Vec::new();
        }
        let mut out = std::mem::take(&mut self.hover_out);
        out.extend(self.heard.take().map(|time| ToServer::Heard { time }));
        let local = self.client.runtime().world().dom.local_player();
        let kicks = self.client.runtime().take_kick_requests();
        for request in kicks {
            if Some(request.player) == local {
                out.push(ToServer::Kick {
                    message: request.message,
                });
            }
        }
        for reported in self.client.runtime().take_own_states() {
            if let Some(humanoid) = self.sink.server_id(reported.humanoid) {
                out.push(ToServer::HumanoidState(OwnState {
                    humanoid,
                    ..reported
                }));
            }
        }
        let (owned, poses) = self.owned_poses();
        self.last_poses
            .retain(|root, _| owned.binary_search(root).is_ok());
        for pose in poses {
            let ToServer::Pose { part, .. } = pose else {
                continue;
            };
            if self.last_poses.get(&part) != Some(&pose) {
                self.last_poses.insert(part, pose.clone());
                out.push(pose);
            }
        }
        for clip in self.client.runtime().take_registered_clips() {
            out.push(ToServer::Clip(Arc::new(clip)));
        }
        for changed in self.client.runtime().take_track_changes() {
            if changed.from.is_some() {
                continue;
            }
            let own = {
                let w = self.client.runtime().world();
                (w.dom.local_player())
                    .and_then(|p| w.dom.ref_property(p, "Character"))
                    .is_some_and(|c| w.dom.is_ancestor_of(c, changed.animator))
            };
            let mut message = changed.message;
            if !own || self.sink.server_id(changed.animator).is_none() {
                continue;
            }
            if let TrackChange::Play {
                ref mut animator, ..
            } = message.change
            {
                let Some(server) = self.sink.server_id(*animator) else {
                    continue;
                };
                *animator = server;
            }
            out.push(ToServer::Track(message));
        }
        for seat in self.client.runtime().take_seats_left() {
            if let Some(seat) = self.sink.server_id(seat) {
                out.push(ToServer::LeaveSeat { seat });
            }
        }
        for seat in self.client.runtime().take_seats_asked() {
            if let Some(seat) = self.sink.server_id(seat) {
                out.push(ToServer::Sit { seat });
            }
        }
        let driving = (self.client.runtime().driving())
            .and_then(|(seat, controls)| Some((self.sink.server_id(seat)?, controls)));
        if driving != self.last_driving {
            // Letting go of a seat needs no message: the server lets go of
            // its controls as its weld goes.
            if let Some((seat, controls)) = driving {
                out.push(ToServer::Drive { seat, controls });
            }
            self.last_driving = driving;
        }
        for ToolMove { tool, parent, grip } in self.client.runtime().take_tool_moves() {
            if let (Some(tool), Some(parent)) =
                (self.sink.server_id(tool), self.sink.server_id(parent))
            {
                if let Some(grip) = grip {
                    self.sink.offer(grip);
                }
                out.push(ToServer::MoveTool { tool, parent, grip });
            }
        }
        for activation in self.client.runtime().take_tool_activations() {
            if let Some(tool) = self.sink.server_id(activation.tool) {
                out.push(ToServer::ActivateTool(ToolActivation {
                    tool,
                    ..activation
                }));
            }
        }
        for action in self.client.runtime().take_prompt_actions() {
            if let Some(prompt) = self.sink.server_id(action.prompt) {
                out.push(ToServer::Prompt(rook_lua_characters::PromptAction {
                    prompt,
                    ..action
                }));
            }
        }
        for msg in self.client.runtime().take_outbox() {
            let RemoteMessage { remote, kind, args } = msg;
            let args: Vec<NetValue> = args
                .into_iter()
                .map(|mut a| {
                    a.map_instances(&|id| self.sink.server_id(id));
                    a
                })
                .collect();
            let remote = remote.and_then(|r| self.sink.server_id(r));
            let kind = match kind {
                RemoteKind::Reply { call, ok } => match self.calls.remove(&call) {
                    Some(original) => RemoteKind::Reply { call: original, ok },
                    None => continue,
                },
                RemoteKind::FireServer | RemoteKind::InvokeServer { .. } if remote.is_none() => {
                    continue;
                }
                kind @ (RemoteKind::FireServer | RemoteKind::InvokeServer { .. }) => kind,
                RemoteKind::FireClient { .. }
                | RemoteKind::FireAllClients
                | RemoteKind::InvokeClient { .. } => continue,
            };
            out.push(ToServer::Remote(RemoteMessage { remote, kind, args }));
        }
        out
    }

    /// Feed a window input event to the client. ClickDetector interactions
    /// fire here with the LocalPlayer, and come back as messages for the
    /// server (creator-docs ClickDetector: the events fire on both).
    pub fn input(&mut self, event: InputEvent) -> Vec<ToServer> {
        if self.disconnected.is_some() {
            return Vec::new();
        }
        let clicks = self.client.input(event);
        let mut out = self.fire_clicks(clicks);
        out.extend(self.drag_messages());
        out
    }

    /// Fire ClickDetector interactions here, and give the server's copies
    /// to send.
    pub(super) fn fire_clicks(
        &self,
        clicks: Vec<crate::bridges::input::ClickEvent>,
    ) -> Vec<ToServer> {
        let mut out = Vec::new();
        for click in clicks {
            let event = click.kind.event();
            let rt = self.client.runtime();
            let local = { rt.world().dom.local_player() };
            if let Some(local) = local
                && let Ok(ud) = rt.push_instance(local)
            {
                rt.fire_event(click.detector, event, ud);
                rt.drain_deferred();
            }
            if let Some(detector) = self.sink.server_id(click.detector) {
                out.push(ToServer::Click { detector, event });
            }
        }
        out
    }
}

fn replicate_slots(
    client: &DataModel,
    sink: &Sink,
    changes: &[rook_lua_space::MaterialSlotChange],
) {
    for change in changes {
        if let Some(terrain) = sink.client_id(change.terrain) {
            let mut change = change.clone();
            change.terrain = terrain;
            client.runtime().material_slot_replicated(change);
        }
    }
}

fn other_characters(rt: &rook_lua::Runtime) -> Vec<(InstanceId, Option<InstanceId>)> {
    let w = rt.world();
    let local = w.dom.local_player();
    let Some(players) = w.dom.find_service("Players") else {
        return Vec::new();
    };
    w.dom
        .children(players)
        .iter()
        .copied()
        .filter(|&p| Some(p) != local && w.dom.is_a(p, "Player"))
        .map(|p| (p, w.dom.ref_property(p, "Character")))
        .collect()
}
