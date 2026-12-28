//! Each Humanoid's controller run against its root part's body: found as
//! Humanoids appear, driven by the client's input, stepped with the world
//! and reported back.

use super::*;

impl Physics {
    /// Humanoids in Workspace's world, in id order.
    pub fn humanoids(&mut self, dom: &Dom) -> Vec<InstanceId> {
        let ws = dom.find_service("Workspace");
        self.humanoid_ids.retain(|&h| {
            !dom.is_destroyed(h)
                && ws.is_some_and(|ws| crate::shape::in_workspace_world(dom, ws, h))
        });
        let mut ids: Vec<InstanceId> = self.humanoid_ids.iter().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub(crate) fn notice_humanoid(&mut self, dom: &Dom, id: InstanceId) {
        match dom.class_name(id) {
            "Humanoid" => {
                self.humanoid_ids.insert(id);
            }
            "TrussPart" => {
                self.trusses.insert(id);
            }
            _ => {}
        }
    }

    /// The controller's state for `humanoid`, if this world drives it.
    pub fn humanoid_state(&self, humanoid: InstanceId) -> Option<State> {
        self.controllers.get(&humanoid).map(|c| c.shown)
    }

    pub fn server_states(&self) -> impl Iterator<Item = (InstanceId, State)> + '_ {
        (self.controllers.values())
            .filter(|c| !c.drive.client)
            .map(|c| (c.drive.humanoid, c.shown))
    }

    pub fn server_swimmers(&self) -> impl Iterator<Item = InstanceId> + '_ {
        (self.controllers.values())
            .filter(|c| c.state == State::Swimming && !c.drive.client)
            .map(|c| c.drive.humanoid)
    }

    /// The last velocity at the point where this root stood on its floor.
    pub fn humanoid_floor_velocity(&self, humanoid: InstanceId, root: InstanceId) -> glam::Vec3 {
        self.controllers
            .get(&humanoid)
            .filter(|c| c.drive.root == root)
            .map_or(glam::Vec3::ZERO, |c| c.last_floor_velocity)
    }

    /// `Humanoid:ChangeState`: the controller moves to `state` at its next
    /// step, if the state is enabled.
    pub fn change_humanoid_state(&mut self, humanoid: InstanceId, state: State) {
        if let Some(c) = self.controllers.get_mut(&humanoid) {
            c.requested = Some(match state {
                State::RunningNoPhysics | State::StrafingNoPhysics => State::Running,
                other => other,
            });
        } else if state == State::Dead {
            self.early_deaths.insert(humanoid);
        }
    }

    pub fn reenter_humanoid(&mut self, humanoid: InstanceId) {
        if let Some(c) = self.controllers.get_mut(&humanoid) {
            c.fresh = true;
        }
    }

    /// Take this frame's drives: Humanoids missing from `drives` are no
    /// longer controlled, and their bodies may turn freely again.
    pub fn drive_humanoids(&mut self, drives: Vec<Drive>) {
        let mut old = std::mem::take(&mut self.controllers);
        for drive in drives {
            let id = drive.humanoid;
            let mut c = match old.remove(&id) {
                Some(mut c) => {
                    if c.drive.root != drive.root {
                        c.floor = None;
                        c.last_floor_velocity = glam::Vec3::ZERO;
                    }
                    let held = std::mem::replace(&mut c.drive, drive);
                    if c.state != State::Seated {
                        c.drive.jump = held.jump;
                    }
                    c
                }
                None => {
                    let mut c = Controller::new(drive);
                    c.requested = self.early_deaths.contains(&id).then_some(State::Dead);
                    c
                }
            };
            if !c.drive.evaluate {
                (c.floor, c.climb, c.water) = (None, None, None);
                c.afloat = false;
            }
            if let Some(r) = self.rooted(c.drive.root) {
                let holds = c.drive.evaluate && !c.about_to_sit();
                self.hold(r.body, holds.then_some(c.state), c.afloat);
                if c.drive.evaluate && c.floor.is_none() {
                    self.sense(&mut c, &r);
                }
            }
            self.controllers.insert(id, c);
        }
        self.early_deaths.clear();
        for c in old.values() {
            if let Some(r) = self.rooted(c.drive.root) {
                self.hold(r.body, None, false);
            }
        }
    }

    pub(crate) fn swimming_r6(&self) -> Vec<RigidBodyHandle> {
        (self.controllers.values())
            .filter(|c| (c.state == State::Swimming || c.afloat) && c.drive.r6)
            .filter_map(|c| self.rooted(c.drive.root))
            .map(|r| r.body)
            .collect()
    }

    /// The root body of `root`, when this world simulates it.
    pub(crate) fn rooted(&self, root: InstanceId) -> Option<Rooted> {
        let body = self.body_of(root)?;
        let b = self.bodies.get(&body)?;
        if b.remote || b.asm.anchored {
            return None;
        }
        let offset = b.asm.members.iter().find(|m| m.part == root)?.offset;
        Some(Rooted { body, offset })
    }

    /// Hold the body as `state` does: upright states lock its tilt (it may
    /// still turn about Y) and take over its gravity, but for Swimming,
    /// which water and gravity move; the rest leave it to physics. Rapier's locks only stop forces: velocity already about X
    /// or Z still turns the body, and its gyroscopic pass makes more out of
    /// a spin about Y whenever the mass sits off to one side, as a tool or
    /// a hat puts it. So a locked body has neither.
    pub(super) fn hold(&mut self, body: RigidBodyHandle, state: Option<State>, afloat: bool) {
        let upright = state.is_some_and(State::upright);
        let rb = &mut self.world.bodies[body];
        let tilt = LockedAxes::ROTATION_LOCKED_X | LockedAxes::ROTATION_LOCKED_Z;
        if upright != rb.locked_axes().contains(tilt) {
            rb.set_enabled_rotations(!upright, true, !upright, true);
            rb.enable_gyroscopic_forces(!upright);
        }
        let floats = state == Some(State::Swimming) || afloat && state == Some(State::Freefall);
        let held = upright && !floats;
        let gravity = if held { 0.0 } else { 1.0 };
        if rb.gravity_scale() != gravity {
            rb.set_gravity_scale(gravity, true);
        }
        let spin = rb.angvel();
        if upright && (spin.x != 0.0 || spin.z != 0.0) {
            rb.set_angvel(Vector::new(0.0, spin.y, 0.0), true);
        }
    }

    pub(crate) fn root_pose(&self, r: &Rooted) -> CFrame {
        cframe_of(self.world.bodies[r.body].position()) * r.offset
    }

    /// Steer every controlled body for one step of `h` seconds.
    pub(crate) fn steer_humanoids(&mut self, h: f32) {
        if self.controllers.is_empty() {
            return;
        }
        let mut controllers = std::mem::take(&mut self.controllers);
        let steered = |c: &&mut Controller| c.drive.evaluate && !c.about_to_sit();
        for c in controllers.values_mut().filter(steered) {
            if let Some(r) = self.rooted(c.drive.root) {
                self.launch(c, &r);
                self.steer(c, &r, h);
            }
        }
        self.controllers = controllers;
    }

    /// After each step: sense the surroundings and move through the
    /// states, as Roblox's controller runs with its 240 Hz physics. Once a
    /// frame, the steps between steered by a floor up to a frame old, so
    /// over uneven ground the legs bobbed more the slower the frames.
    pub(crate) fn update_humanoids(&mut self, dt: f32, ends_frame: bool) {
        if self.controllers.is_empty() {
            return;
        }
        let mut controllers = std::mem::take(&mut self.controllers);
        for c in controllers.values_mut() {
            if c.drive.evaluate
                && let Some(r) = self.rooted(c.drive.root)
            {
                self.sense(c, &r);
                let before = c.state;
                self.transition(c, &r, dt, ends_frame);
                if c.state != before {
                    self.hold(r.body, Some(c.state), c.afloat);
                }
                // After the states, which see how far it leaned before
                // righting takes any of that back.
                if c.state.upright() {
                    self.right(&r, dt);
                }
            }
        }
        self.controllers = controllers;
    }

    /// Sense the floor, a truss or ladder ahead and water. Seated feels
    /// none of them (measured: FloorMaterial is Air, on a seat or the
    /// floor).
    pub(super) fn sense(&self, c: &mut Controller, r: &Rooted) {
        if c.state == State::Seated {
            (c.floor, c.climb, c.water) = (None, None, None);
            c.dropped = false;
            return;
        }
        let root = self.root_pose(r);
        c.floor = self.sense_floor(c, r.body, &root);
        c.dropped =
            (c.state == State::Freefall || c.state.grounded()) && (c.dropped || c.floor.is_none());
        if c.state.grounded()
            && let Some(floor) = c.floor
        {
            c.last_floor_velocity = floor.velocity;
        }
        let height = c.drive.standing_height;
        c.rising &= c
            .floor
            .is_some_and(|f| f.y + height - root.position.y > states::STOOD_UP);
        c.climb = self.sense_climb(c, r.body, &root);
        let reach = if c.drive.torso {
            0.0
        } else {
            rook_terrain::VOXEL_STUDS
        };
        c.water = self.water_surface(root.position + glam::Vec3::Y * reach);
        c.afloat = !c.drive.torso && self.water_surface(root.position).is_some();
    }

    pub fn controlled(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.controllers.keys().copied()
    }

    pub fn advance_humanoids(
        &mut self,
        dom: &Dom,
        disabled: impl Fn(InstanceId) -> u32,
    ) -> Vec<Report> {
        let mut controllers = std::mem::take(&mut self.controllers);
        for c in controllers.values_mut() {
            if !c.drive.evaluate {
                c.take_request();
                continue;
            }
            let id = c.drive.humanoid;
            let set = |name| dom.bool_property(id, name) == Some(true);
            c.drive.disabled = disabled(id);
            c.drive.jump = set("Jump") && !c.clear_jump;
            c.pinned_off = c.drive.jump
                && !c.drive.client
                && !c.enabled(State::Jumping)
                && self.network_setting(dom, c.drive.root) == Some(None);
            c.avatar = c.pinned_off
                && dom.find_service("Players").is_some_and(|players| {
                    (dom.children(players).iter())
                        .any(|&p| dom.ref_property(p, "Character") == dom.parent(id))
                });
            c.drive.sit = set("Sit") && !c.clear_sit;
            c.drive.platform_stand = set("PlatformStand");
            c.drive.dead = dom
                .number_property(id, "Health_XML")
                .is_some_and(|health| health <= 0.0)
                && c.drive.disabled & super::UNDYING == 0
                && !(c.drive.client && c.drive.anchored);
            if let Some(r) = self.rooted(c.drive.root) {
                c.command();
                if c.floor.is_none() && c.changes.iter().any(|&(old, _)| old == State::Seated) {
                    self.sense(c, &r);
                }
            } else {
                c.transition_held();
            }
        }
        self.controllers = controllers;
        self.humanoid_reports(dom)
    }

    /// What each Humanoid did since the last call.
    pub fn humanoid_reports(&mut self, dom: &Dom) -> Vec<Report> {
        self.reports(dom, |_| true)
    }

    pub fn take_unseated(&mut self) -> Vec<Unseated> {
        self.controllers
            .values_mut()
            .filter_map(|c| {
                std::mem::take(&mut c.unseated).then(|| Unseated {
                    humanoid: c.drive.humanoid,
                    clear_jump: std::mem::take(&mut c.clear_jump),
                    clear_sit: std::mem::take(&mut c.clear_sit),
                })
            })
            .collect()
    }

    pub fn early_reports(&mut self, dom: &Dom) -> Vec<Report> {
        self.reports(dom, |c| c.early)
    }

    fn reports(&mut self, dom: &Dom, wanted: impl Fn(&Controller) -> bool) -> Vec<Report> {
        let mut controllers = std::mem::take(&mut self.controllers);
        let reports = controllers
            .values_mut()
            .filter(|c| wanted(c))
            .map(|c| {
                c.early = false;
                c.shown = c.state;
                let floor_material = c
                    .floor
                    .as_ref()
                    .filter(|_| c.shows_floor())
                    .map(|f| self.material_of(dom, f.collider, f.part));
                c.shown = c.state;
                Report {
                    humanoid: c.drive.humanoid,
                    changes: std::mem::take(&mut c.changes),
                    state: c.state,
                    floor_material,
                    speed: self.state_speed(c),
                    clear_jump: std::mem::take(&mut c.clear_jump),
                    clear_sit: std::mem::take(&mut c.clear_sit),
                }
            })
            .collect();
        self.controllers = controllers;
        reports
    }

    pub(super) fn state_speed(&self, c: &Controller) -> f32 {
        let Some(r) = self.rooted(c.drive.root) else {
            return 0.0;
        };
        let v = self.world.bodies[r.body].linvel();
        let floor = c.floor.as_ref().map_or(glam::Vec3::ZERO, |f| f.velocity);
        match c.state {
            State::Climbing => v.y,
            State::Swimming => v.length(),
            _ => horizontal(v - floor).length(),
        }
    }
}

impl Controller {
    pub(super) fn shows_floor(&self) -> bool {
        !(self.dropped
            || (self.airborne && self.state == State::Freefall)
            || matches!(
                self.state,
                State::GettingUp
                    | State::FallingDown
                    | State::Ragdoll
                    | State::Physics
                    | State::PlatformStanding
                    | State::Seated
                    | State::Swimming
                    | State::Dead
            ))
    }
}
