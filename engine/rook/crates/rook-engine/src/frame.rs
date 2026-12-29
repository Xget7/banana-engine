use super::*;
use rook_lua_characters::prelude::*;
use rook_lua_interface::InterfaceRuntime;
use rook_lua_services::ServicesRuntime;
use rook_lua_space::SpaceRuntime;

/// How many instances and properties of the models scripts load go in each
/// frame: about 4 ms at the ~185 ns each measured on a 5,000-instance
/// model, Unity's per-frame integration budget at below-normal background
/// loading priority. Counted rather than timed, so runs repeat exactly.
/// A browser takes four times as long for each.
pub(crate) const PLACED_PER_FRAME: usize = if cfg!(target_os = "emscripten") {
    5_000
} else {
    20_000
};

impl DataModel {
    /// Run one frame.
    ///
    /// Order (`docs/behavior/scripting/waiting.md#where-in-the-frame`):
    /// legacy resumption (`wait`, `spawn`, `delay`), PreAnimation and the
    /// Animators' step, Stepped/PreSimulation, [physics], PostSimulation,
    /// `task` resumption, Heartbeat, the messages logged so far; then a
    /// server's tweens or, on a client, the render step with its messages,
    /// tweens and GUI layout, just before it's drawn.
    pub fn step(&mut self) {
        self.step_frame(None);
    }

    /// Run one frame `dt` seconds long, as a client drawn at any rate
    /// does: Roblox runs one frame per drawn frame, its physics in 240 Hz
    /// steps within it.
    pub fn step_by(&mut self, dt: f64) {
        self.step_frame(Some(dt));
    }

    fn step_frame(&mut self, dt: Option<f64>) {
        profiling::scope!("DataModel::step");
        let (now, dt) = {
            let mut w = self.runtime.world_mut();
            let dt = match dt {
                Some(dt) => w.scheduler.begin_frame_by(dt),
                None => w.scheduler.begin_frame(),
            };
            (w.scheduler.now(), dt)
        };
        let simulated = f64::from(dt as f32);
        if self.role == Role::Client {
            self.drain_virtual_input();
            self.step_gestures();
            self.fire_mice("Idle");
        }
        let rs = self.run_service;
        if self.role == Role::Server {
            // Inference: before scripts resume, so one that waited a frame
            // sees its players moved off a removed or recolored team.
            self.runtime.keep_teams();
            self.runtime.game_clock_moved();
        }
        if self.role == Role::Server {
            self.lay_out_gui();
        }
        self.update_content();
        self.update_web();
        self.advance_sounds(dt);
        self.update_audio(dt);
        self.runtime.resume_due(Queue::Legacy);
        // Animators pose their rigs after PreAnimation and before
        // PreSimulation (Confirmed: creator-docs RunService.PreAnimation).
        self.fire(rs, "PreAnimation", simulated);
        self.runtime.step_run_service_animation(dt);
        self.runtime.step_animations(dt);
        let swimmers = self.runtime.swimmers_yet_to_jump();
        self.fire(rs, "Stepped", (now, dt));
        self.runtime.replace_characters();
        self.fire(rs, "PreSimulation", simulated);
        self.runtime.step_controls(dt);
        self.runtime.keep_seats();
        self.runtime.step_run_service_simulation(dt);
        self.runtime.lose_jumps(&swimmers);
        self.runtime.step_world_drags(dt);
        let stepped = self.simulate(dt);
        self.runtime.zero_dead_health();
        self.fire(rs, "PostSimulation", simulated);
        if std::mem::take(&mut self.greet_npcs) {
            self.runtime.npcs_arrived();
        }
        self.runtime.step_heartbeat(dt);
        if self.role == Role::Server {
            self.runtime.step_tweens();
        }
        if self.role == Role::Client {
            // A client's frame ends as Roblox's begins, with what's drawn:
            // the render step, then GUI, so the camera script sees the
            // pose this frame's physics left and the drawing shows the
            // same (Roblox: RenderStepped, draw, physics, each frame).
            self.render_phase(dt);
            // `GetMouseDelta` is the movement since the last frame: none
            // until the mouse moves again (creator-docs
            // UserInputService:GetMouseDelta).
            self.runtime.world_mut().input.mouse_delta = (0.0, 0.0);
        }
        self.advance_humanoids(stepped);
        self.runtime.process_deaths();
        {
            // Scripts' terrain edits, for the renderer and replication.
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            w.physics.write_terrain(&mut w.dom);
        }
        if self.auto_trim {
            self.trim_journal();
        } else {
            // The session trims once the replicator has read the frame.
            self.read_journal();
        }
    }

    fn advance_humanoids(&self, stepped: u64) {
        let (unseated, reports) = {
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            let disabled: rustc_hash::FxHashMap<_, _> = w
                .physics
                .controlled()
                .map(|id| (id, rook_lua_characters::humanoid_disabled_states(w, id)))
                .collect();
            let mut reports = w.physics.advance_humanoids(&w.dom, |id| disabled[&id]);
            w.physics
                .sense_edited_floors(&mut w.dom, stepped, &mut reports);
            (w.physics.take_unseated(), reports)
        };
        self.runtime.humanoids_unseated(&unseated);
        self.runtime.humanoids_stepped(&reports);
        self.runtime.humanoids_announced(&reports);
    }

    /// Before the frame is drawn (creator-docs RunService.PreRender;
    /// RenderStepped is its older name), after the functions bound to the
    /// render step; then tweens (Measured: the handlers still see last
    /// frame's values) and GUI.
    fn render_phase(&mut self, dt: f64) {
        let rs = self.run_service;
        self.runtime.render_step(dt);
        self.fire(rs, "RenderStepped", dt);
        self.fire(rs, "PreRender", dt);
        self.runtime.deliver_messages();
        self.runtime.step_tweens();
        // Inference: the engine's own camera moves come after the
        // scripts', just before drawing.
        self.runtime.step_cameras();
        // The camera is final: a character that faces it turns now, so
        // it's drawn facing this camera, not the last frame's.
        rook_lua_characters::face_camera(&mut self.runtime.world_mut());
        // Scripts set MouseBehavior in the render step; the mouse the
        // frame's Mouse.Hit looks through is held from now.
        self.hold_mouse();
        self.place_drawn();
        // A script may have replaced the current camera.
        self.sync_viewport_size();
        // Prompts follow the settled camera, before GUI is laid out, so
        // the GUI their handlers make is drawn this frame.
        self.runtime.update_prompts();
        self.ease_scrolls();
        self.step_gestures();
        self.runtime.world_mut().gui.blink_caret(dt);
        self.lay_out_gui();
        self.runtime.sync_overheads();
        self.refresh_gui_hover();
    }

    /// Measured: GUI is laid out after RenderStepped. Styles apply first,
    /// as they decide where and how big things are.
    fn lay_out_gui(&self) {
        self.runtime.restyle();
        self.runtime.sync_gui();
    }

    /// Content and sounds, just before `wait()` resumption: sounds that
    /// changed last frame are looked at, files go to the loader, and what
    /// finished is delivered (PreloadAsync callbacks, sounds' `Loaded`).
    fn update_content(&mut self) {
        let start = self.runtime.world().dom.journal().end();
        self.runtime.record_dispatches();
        let mut events = Vec::new();
        let sound_files = self.apply_sound_changes(&mut events);
        for (r, outcome) in self.run_loader(sound_files) {
            self.sound_loaded(r, outcome, &mut events);
        }
        self.fire_sound_events(start, events);
    }

    /// Send scripts' new web requests and deliver the answers that came
    /// back, all of them when runs must repeat exactly (as for sounds).
    fn update_web(&mut self) {
        self.exchange_web(self.content.wait_for_sounds);
    }

    /// Send scripts' new web requests and wait for the answer to every
    /// request in flight, each bounded by the network's timeout, delivering
    /// them: for a run stepped when told, whose simulated time would
    /// otherwise outrun an answer something waits on.
    pub fn wait_for_web(&mut self) {
        self.exchange_web(true);
    }

    /// Whether each frame waits, while a character's look is loading, for
    /// every content download in flight (each bounded by the network's
    /// timeout): for a run stepped when told, so the look goes on in the
    /// same frame every run.
    pub fn set_wait_for_looks(&mut self, on: bool) {
        self.content.wait_for_looks = on;
    }

    fn exchange_web(&mut self, wait: bool) {
        for (id, request) in self.runtime.take_web_requests() {
            self.web.send(id, request);
        }
        for (id, answer) in self.web.finished(wait) {
            self.runtime.deliver_web(id, answer);
        }
    }

    /// Hand scripts' new content requests and sounds' files to the loader
    /// and deliver what finished on the engine thread (docs/design/architecture/threads-and-frames.md#threading-and-data-flow
    /// "Content"); finished sound files are returned. Nothing happens
    /// unless scripts or sounds asked for content.
    fn run_loader(
        &mut self,
        sound_files: Vec<rook_content::ContentRef>,
    ) -> Vec<(
        rook_content::ContentRef,
        Result<rook_content::Fetched, rook_content::Failure>,
    )> {
        let looks = self.content.wait_for_looks && self.runtime.looks_loading();
        let requests = self.runtime.take_content_requests();
        let mut results = self.runtime.take_content_answers();
        let assets = self.runtime.take_asset_requests();
        let versions = self.runtime.take_asset_version_requests();
        let animations = self.runtime.take_animation_requests();
        let fonts = self.runtime.world_mut().gui.take_font_requests();
        let content = &mut self.content;
        let mut sounds_done = Vec::new();
        if requests.is_empty()
            && results.is_empty()
            && assets.is_empty()
            && versions.is_empty()
            && animations.is_empty()
            && sound_files.is_empty()
            && fonts.is_empty()
            && content.tickets.is_empty()
            && content.assets.is_empty()
            && content.animations.is_empty()
            && content.fonts.is_empty()
            && content.placing.is_empty()
            && self.sounds.tickets.is_empty()
        {
            return sounds_done;
        }
        profiling::scope!("update_content");
        let loader = content.loader.get_or_insert_with(|| {
            let resolver = content.resolver.clone().unwrap_or_else(|| {
                Arc::new(rook_content::Resolver::new(
                    crate::settings::content_config(false),
                ))
            });
            rook_content::Loader::new(resolver)
        });
        let preloads_sound = requests
            .iter()
            .any(|(_, _, want)| *want == rook_content::Want::Audio);
        for (request, reference, want) in requests {
            content
                .tickets
                .insert(loader.request_as(reference, want), request);
        }
        let mut assets_done = Vec::new();
        let mut meshes_done = Vec::new();
        for (request, id) in assets {
            match u64::try_from(id).ok().filter(|&id| id > 0) {
                Some(id) => {
                    let r = rook_content::ContentRef::Asset { id, version: None };
                    let ticket = loader.request_as(r, rook_content::Want::Model);
                    content.assets.insert(ticket, request);
                }
                None => assets_done.push((request, Err(rook_content::FailureKind::NotFound))),
            }
        }
        for (request, id) in versions {
            match u64::try_from(id).ok().filter(|&id| id > 0) {
                Some(id) => {
                    let r = rook_content::ContentRef::AssetVersion(id);
                    let ticket = loader.request_as(r, rook_content::Want::Model);
                    content.assets.insert(ticket, request);
                }
                None => assets_done.push((request, Err(rook_content::FailureKind::NotFound))),
            }
        }
        for asset in animations {
            match u64::try_from(asset).ok().filter(|&id| id > 0) {
                Some(id) => {
                    let r = rook_content::ContentRef::Asset { id, version: None };
                    let ticket = loader.request_as(r, rook_content::Want::Animation);
                    content.animations.insert(ticket, asset);
                }
                None => self.runtime.deliver_animation(asset, None),
            }
        }
        for r in sound_files {
            let ticket = loader.request_as(r.clone(), rook_content::Want::Audio);
            self.sounds.tickets.insert(ticket, r);
        }
        for url in fonts {
            match rook_content::ContentRef::parse(&url) {
                Some(r) => {
                    content.fonts.insert(loader.request(r), url);
                }
                None => self.runtime.deliver_font(&url, None),
            }
        }
        // Runs that must repeat exactly wait for fonts and preloaded sounds
        // as for sounds, and for looks' assets.
        let waiting =
            preloads_sound || !self.sounds.tickets.is_empty() || !content.fonts.is_empty();
        let finished = if content.wait_for_sounds && waiting || looks {
            loader.wait_all()
        } else {
            loader.poll()
        };
        for (ticket, outcome) in finished {
            if let Some(request) = content.tickets.remove(&ticket) {
                let mesh = outcome.as_ref().ok().and_then(|f| f.mesh.clone());
                meshes_done.push((request, mesh, outcome.is_ok()));
            } else if let Some(request) = content.assets.remove(&ticket) {
                assets_done.push((request, read_asset(outcome)));
            } else if let Some(asset) = content.animations.remove(&ticket) {
                let clip = outcome.ok().map(|f| f.bytes);
                self.runtime.deliver_animation(asset, clip.as_deref());
            } else if let Some(r) = self.sounds.tickets.remove(&ticket) {
                sounds_done.push((r, outcome));
            } else if let Some(url) = content.fonts.remove(&ticket) {
                let bytes = outcome.ok().map(|f| f.bytes);
                self.runtime.deliver_font(&url, bytes);
            }
        }
        for (request, mesh, ok) in meshes_done {
            if !self.runtime.deliver_mesh(request, mesh.as_deref()) {
                results.push((request, ok));
            }
        }
        self.runtime.deliver_content(&results);
        for (request, loaded) in assets_done {
            match loaded {
                Ok(loaded) => {
                    let model = (self.runtime.world_mut().dom)
                        .create_by_name("Model")
                        .expect("Model is a class");
                    let placing = rook_formats::Placing::new(loaded, model);
                    self.content.placing.push((request, model, placing));
                }
                Err(kind) => self.runtime.deliver_asset(request, Err(kind)),
            }
        }
        self.place_assets();
        sounds_done
    }

    /// Put in the models scripts loaded, [`PLACED_PER_FRAME`] instances
    /// and properties a frame in the order they came, and hand each to its
    /// script once it's whole.
    fn place_assets(&mut self) {
        let mut budget = PLACED_PER_FRAME;
        while budget > 0
            && let Some((request, model, placing)) = self.content.placing.first_mut()
        {
            let mut world = self.runtime.world_mut();
            if placing.place(&mut world.dom, &mut budget).is_none() {
                break;
            }
            drop(world);
            let (request, model) = (*request, *model);
            self.content.placing.remove(0);
            self.runtime.deliver_asset(request, Ok(model));
        }
    }

    /// Step physics and write the results into the DOM. Each side
    /// simulates what it owns (`rook_lua::authority`): a client its own
    /// character, the server the rest, with Explosions going off first.
    /// Parts that fell below Workspace.FallenPartsDestroyHeight are
    /// destroyed on the server, which kills a Humanoid that loses its
    /// head or torso that way.
    fn simulate(&mut self, dt: f64) -> u64 {
        let server = self.role == Role::Server;
        if server {
            let now = self.runtime.world().scheduler.now();
            rook_lua::assign_nearby_owners(&mut self.runtime.world_mut(), now);
        }
        let authority = rook_lua::authority(&mut self.runtime.world_mut());
        if authority == rook_physics::Authority::Only(Vec::new()) {
            // A client with no character: its world only answers queries.
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            if w.physics.is_built() {
                w.physics.sync_for_step(&mut w.dom);
            }
            return w.physics.generation();
        }
        if server {
            self.age_explosions(dt);
            self.set_off_explosions();
        }
        let (readied, fallen, touches, reached, early, unseated, stepped) = {
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            w.physics.set_authority(&w.dom, authority);
            w.physics.sync_for_step(&mut w.dom);
            let readied = w.physics.ready_managers(&mut w.dom);
            let drives = rook_lua_characters::humanoid_drives(w);
            w.physics.drive_humanoids(drives);
            w.physics.step(dt);
            let fallen = w.physics.write_back(&mut w.dom);
            let unseated = w.physics.take_unseated();
            let early = w.physics.early_reports(&w.dom);
            (
                readied,
                fallen,
                w.physics.take_touches(&w.dom),
                w.physics.take_reached(),
                early,
                unseated,
                w.physics.generation(),
            )
        };
        for (controller, active) in readied.active {
            self.set_property(controller, "Active", Value::Bool(active));
        }
        for sensor in readied.sensors {
            self.runtime.update_sensor(sensor);
        }
        for sensor in readied.first {
            self.runtime.sense_first(sensor);
        }
        self.runtime.humanoids_unseated(&unseated);
        self.runtime.humanoids_stepped(&early);
        self.runtime.humanoids_announced(&early);
        let listening = if touches.is_empty() {
            Default::default()
        } else {
            self.runtime.humanoids_listening_for_touches()
        };
        // Both parts fire, the lower id first (observed: the part made
        // first fired first in Studio; the real order is unknown).
        for t in touches {
            let events = if t.began {
                ["Touched", "LocalSimulationTouched"]
            } else {
                ["TouchEnded", "StoppedTouching"]
            };
            for (part, other) in [(t.part, t.other), (t.other, t.part)] {
                for event in events {
                    if let Ok(other) = self.runtime.push_instance(other) {
                        self.runtime.fire_event(part, event, other);
                    }
                }
                if t.began && !listening.is_empty() {
                    self.humanoid_touched(&listening, part, other);
                }
                let is_spawn = self.runtime.world().dom.is_a(part, "SpawnLocation");
                if server && t.began && is_spawn {
                    self.runtime.spawn_touched(part, other);
                }
                if server && t.began {
                    self.runtime.tool_touched(part, other);
                }
                if server {
                    self.runtime.seat_touched(part, other, t.began);
                }
            }
        }
        for rocket in reached {
            self.runtime.fire_event(rocket, "ReachedTarget", ());
        }
        self.runtime.drain_deferred();
        for id in fallen {
            let local = || {
                let w = self.runtime.world();
                w.dom.get(id).is_some_and(|part| !part.is_replicated())
            };
            if server || local() {
                let humanoid = self.humanoid_needing(id);
                self.runtime.destroy_fallen(id);
                if let Some(humanoid) = humanoid {
                    self.set_property(humanoid, "Health_XML", Value::Float32(0.0));
                }
            }
        }
        stepped
    }

    fn humanoid_touched(
        &self,
        listening: &FxHashMap<InstanceId, InstanceId>,
        limb: InstanceId,
        other: InstanceId,
    ) {
        let humanoid = {
            let w = self.runtime.world();
            let dom = &w.dom;
            let Some(model) = dom.parent(limb) else {
                return;
            };
            let worn =
                |holder| dom.is_a(holder, "Accoutrement") && dom.parent(holder) == Some(model);
            let own = dom.parent(other).is_some_and(|p| p == model || worn(p));
            listening.get(&model).copied().filter(|_| !own)
        };
        if let Some(humanoid) = humanoid
            && let Ok(other) = self.runtime.push_instance(other)
            && let Ok(limb) = self.runtime.push_instance(limb)
        {
            self.runtime.fire_event(humanoid, "Touched", (other, limb));
        }
    }

    /// The Humanoid that dies without `part`: its Head, or the Torso or
    /// UpperTorso the Head must stay attached to (creator-docs Humanoid:
    /// "or the Humanoid will die immediately"), unless `RequiresNeck` is
    /// off.
    fn humanoid_needing(&self, part: InstanceId) -> Option<InstanceId> {
        let w = self.runtime.world();
        let dom = &w.dom;
        if !matches!(dom.name(part), "Head" | "Torso" | "UpperTorso") {
            return None;
        }
        let humanoid = dom.find_first_child_of_class(dom.parent(part)?, "Humanoid")?;
        (dom.bool_property(humanoid, "RequiresNeck") != Some(false)).then_some(humanoid)
    }
}

/// A fetched model asset, read on the loader's threads, for scripts that
/// load it: a function that moves its instances into the Model they get
/// (copies them, when the same file answered another request too).
fn read_asset(
    outcome: Result<rook_content::Fetched, rook_content::Failure>,
) -> Result<Arc<rook_formats::Loaded>, rook_content::FailureKind> {
    let fetched = outcome.map_err(|f| f.kind)?;
    fetched.model.ok_or(rook_content::FailureKind::Invalid)
}
