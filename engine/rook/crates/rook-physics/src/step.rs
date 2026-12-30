use std::time::{Duration, Instant};

use glam::Vec2;

use super::*;
use crate::assembly::bodies::{SLEEP_ACCELERATION, SLEEP_ACCELERATION_OVER};

/// Whether the server's step is split by stage into the work counters
/// (the `counters` feature, for `--bench`): Rapier's stage timers and
/// Rook's own clock reads, left out of other builds.
const STAGED: bool = cfg!(feature = "counters");

const TARGET_REACH: f32 = 0.1;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Quarantined {
    Body,
    Collider,
}

#[derive(Debug, Default)]
pub(crate) struct Slide {
    pub(crate) depth: f32,
    steady: u32,
    remainder: Vector,
}

const STEADY_BRAKING: u32 = STEP_HZ as u32 / 4;
const FAST_SLIDE: f32 = 20.0;
const SWEPT_PAST: f32 = 400.0;

pub(crate) fn look_ahead(speed: f32, h: f32) -> f32 {
    if speed > SWEPT_PAST { speed * h } else { 0.0 }
}

impl Physics {
    /// Advance the simulation by `dt` seconds in whole 240 Hz steps, the
    /// rest carried to the next call: the standard fixed-timestep loop, so
    /// what happens doesn't depend on the frame rate. Measured: scripts
    /// read parts moved by whole steps (3, 4 or 5 in frames of uneven
    /// length), so the DOM gets the stepped state; what's drawn between
    /// steps is [`Physics::drawn_poses`].
    pub fn step(&mut self, dt: f64) {
        profiling::scope!("Physics::step");
        self.last_dt = dt;
        if dt.is_finite() && dt > 0.0 {
            self.fps_window.0 += 1;
            self.fps_window.1 += dt;
            if self.fps_window.1 >= 0.25 {
                self.real_physics_fps = f64::from(self.fps_window.0) / self.fps_window.1;
                self.fps_window = (0, 0.0);
            }
        }
        if !self.moves_anything() {
            self.pending = 0.0;
            self.before_last_step.clear();
            self.kicks.clear();
            return;
        }
        let due = self.pending + dt;
        let steps = (due * STEP_HZ + 1e-6).floor() as u32;
        self.pending = (due - f64::from(steps) / STEP_HZ).max(0.0);
        if steps == 0 {
            return;
        }
        self.apply_kicks();
        let dt = f64::from(steps) / STEP_HZ;
        let h = self.world.integration_parameters.dt;
        if !self.simulates_anything() {
            self.placed.clear();
            self.rehung.clear();
            self.play_only(steps, h);
            return;
        }
        self.playback.only = false;
        let staged = STAGED && self.serves();
        self.world.physics_pipeline.counters.enabled = staged;
        let clock = staged.then(Instant::now);
        self.awake.clear();
        self.awake.extend(self.world.islands.active_bodies());
        self.build_terrain_near_bodies(dt as f32);
        self.drive_joints(dt, steps);
        let pivoting = self.drive_wheels(0);
        let events = contacts::Collector::default();
        self.find_played_near(dt);
        if let Some(t) = clock {
            rook_types::count!(ServerPhysicsBeforeUs, t.elapsed().as_micros());
        }
        for i in 0..steps {
            if i > 0 && pivoting {
                self.drive_wheels(i);
            }
            let clock = staged.then(Instant::now);
            let last = i + 1 == steps;
            if last {
                self.remember_poses();
                self.remember_far_played();
            }
            self.keep_seated_vehicle_seats_awake();
            if !self.movers.is_empty() || !self.forced.is_empty() {
                movers::apply(
                    &mut self.world,
                    self.movers.values(),
                    h,
                    &mut self.forced,
                    &mut self.held_thrusts,
                );
            }
            self.steer_managed(h);
            self.float_bodies(h);
            if !self.stepped.is_empty() {
                self.step_constraints();
            }
            if !self.pivots.is_empty() {
                self.drag_pivots(h);
            }
            self.play_remote(h);
            self.steer_humanoids(h);
            self.before_step.clear();
            for handle in self.world.islands.active_bodies() {
                let rb = &self.world.bodies[handle];
                self.before_step.push((handle, rb.linvel(), rb.angvel()));
            }
            self.look_ahead_of_fast_bodies(h);
            self.notice_sliding();
            self.touch.summaries.advance(f64::from(h));
            let recording = self.touch.summaries.recording();
            if recording {
                self.prepare_collision_summaries();
            }
            let placed = self.take_placed();
            self.snap_joints(&placed);
            self.lean_vehicles();
            let mixer = contacts::Mixer {
                gravity: self.world.gravity,
                flying: &self.flying,
                upright: &self.upright,
                landed: &self.landed,
                sliding: &self.sliding,
                passing: &self.passing,
                bounced: &self.bounced,
                parts: &self.colliders,
                wheels: &self.wheels,
                leans: &self.leans,
            };
            let before = clock.map(|t| t.elapsed());
            self.world.step_with_events(&mixer, &events);
            self.brake_sliding_wheels(h);
            let gravity = self.world.gravity;
            contacts::leave_bounces(
                &mut self.bounced,
                &mut self.world.bodies,
                &self.world.impulse_joints,
                &self.before_step,
                gravity,
                h,
            );
            self.notice_quarantine();
            self.part_sunk_bodies(&placed);
            let clock = staged.then(Instant::now);
            if recording {
                self.record_collision_summaries();
            }
            self.keep_accelerating_awake(h);
            self.notice_flight(h);
            self.update_humanoids(h, last);
            if let (Some(before), Some(t)) = (before, clock) {
                self.count_stages(before + t.elapsed());
            }
        }
        if staged {
            self.gauge_work();
        }
        // Stepping put every collider in place, but for the far played
        // assemblies', placed after it.
        self.stale.clear();
        self.stale_statics.clear();
        self.place_far_played(h);
        let far = !self.playback.moved().is_empty();
        if far || self.world.islands.active_bodies().next().is_some() {
            self.generation += 1;
        }
        for m in self.movers.values() {
            if let Some(inside) = movers::rocket_arrived(&self.world, m)
                && let Some(was) = self.rockets.get_mut(&m.id)
            {
                if inside && !*was {
                    self.reached.push(m.id);
                }
                *was = inside;
            }
        }
        self.notice_arrivals();
        let parts = &self.parts;
        self.touch
            .record(events.take(), &self.colliders, |p| parts.contains_key(&p));
    }

    fn look_ahead_of_fast_bodies(&mut self, h: f32) {
        for &(handle, linear, _) in &self.before_step {
            let reach = look_ahead(linear.length(), h);
            if self.world.bodies[handle].soft_ccd_prediction() != reach
                && let Some(rb) = self.world.bodies.get_mut(handle)
            {
                rb.set_soft_ccd_prediction(reach);
            }
        }
    }

    fn notice_sliding(&mut self) {
        self.sliding
            .retain(|&b, _| self.world.bodies.get(b).is_some());
        for i in 0..self.before_step.len() {
            let (handle, v, _) = self.before_step[i];
            let slides = Vec2::new(v.x, v.z).length_squared() > contacts::SLIDING.powi(2)
                && self.world.bodies[handle].is_dynamic();
            let changed = if slides {
                let depth = self.standing_depth(handle);
                let entry = self.sliding.entry(handle);
                let new = matches!(entry, std::collections::hash_map::Entry::Vacant(_));
                entry.or_default().depth = depth;
                new
            } else {
                self.sliding.remove(&handle).is_some()
            };
            if changed {
                self.set_body_hooks(handle);
            }
        }
    }

    fn brake_sliding_wheels(&mut self, h: f32) {
        if self.sliding.is_empty() || self.world.impulse_joints.is_empty() {
            return;
        }
        let substep = h / self.world.integration_parameters.num_solver_iterations as f32;
        for &(body, before, spin) in &self.before_step {
            let Some(slide) = self.sliding.get_mut(&body) else {
                continue;
            };
            let rb = &self.world.bodies[body];
            let after = rb.linvel();
            let loss = (before - after).with_y(0.0);
            if spin.length() > 0.1
                || before.y.abs() > 0.1
                || after.y.abs() > 0.1
                || before.dot(loss) <= 0.0
                || loss.length() > self.world.gravity.length() * h
            {
                slide.steady = 0;
                continue;
            }
            let supported_wheel = |b: RigidBodyHandle| {
                let wheel = &self.world.bodies[b];
                wheel.angvel().length() <= 0.1
                    && wheel.colliders().iter().any(|&c| {
                        self.world.colliders[c].shape().as_cylinder().is_some()
                            && self
                                .world
                                .narrow_phase
                                .contact_pairs_with(c)
                                .flat_map(rapier3d::geometry::ContactPair::solver_manifolds)
                                .any(|m| {
                                    m.data.normal.y.abs() > 0.5
                                        && !m.data.solver_contacts.is_empty()
                                })
                    })
            };
            if !self
                .world
                .impulse_joints
                .attached_joints(body)
                .any(|(a, b, _, j)| {
                    j.data.locked_axes == JointAxesMask::LOCKED_REVOLUTE_AXES
                        && (supported_wheel(a) || supported_wheel(b))
                })
            {
                slide.steady = 0;
                continue;
            }
            if before.length() > FAST_SLIDE {
                slide.steady = 0;
            }
            let span = if !self.fixed_stepping && slide.steady > STEADY_BRAKING {
                4.0 * h
            } else {
                h
            };
            slide.steady = slide.steady.saturating_add(1);
            let correction = slide.remainder - loss * (0.5 * (span - substep));
            let start = rb.translation();
            let end = start + correction;
            slide.remainder = correction - (end - start);
            self.world.bodies[body].set_translation(end, false);
        }
    }

    fn standing_depth(&self, body: RigidBodyHandle) -> f32 {
        let narrow = &self.world.narrow_phase;
        let colliders = self.world.bodies[body].colliders().iter();
        colliders
            .flat_map(|&own| narrow.contact_pairs_with(own))
            .flat_map(rapier3d::geometry::ContactPair::solver_manifolds)
            .filter(|m| m.data.normal.y.abs() > 0.5)
            .flat_map(|m| &m.points)
            .fold(0.0, |deepest: f32, p| deepest.max(-p.dist))
            .min(contacts::SKIN)
    }

    fn notice_quarantine(&mut self) {
        let quarantine = self.world.quarantine();
        for body in quarantine.bodies() {
            let lost = self.bodies.get(body);
            let root = lost.map(|b| b.asm.root());
            self.lost
                .extend(lost.iter().flat_map(|b| &b.asm.members).map(|m| m.part));
            self.quarantined.push((Quarantined::Body, root));
        }
        for collider in quarantine.colliders() {
            let part = self.colliders.get(collider).copied();
            self.quarantined.push((Quarantined::Collider, part));
        }
    }

    fn report_quarantine(&mut self, dom: &Dom) {
        for (what, part) in self.quarantined.drain(..) {
            let name = part
                .filter(|&p| !dom.is_destroyed(p))
                .map_or_else(|| "a part that is gone".to_owned(), |p| dom.full_name(p));
            match what {
                Quarantined::Body => tracing::error!(
                    target: "physics",
                    "{name}: its assembly got a NaN or infinite position or velocity, so it was removed from the world"
                ),
                Quarantined::Collider => tracing::error!(
                    target: "physics",
                    "{name}: its collision shape got a NaN or infinite place or size, so physics stopped colliding it"
                ),
            }
        }
    }

    fn notice_arrivals(&mut self) {
        for m in self.movers.values() {
            let movers::Kind::Position { target, .. } = m.kind else {
                continue;
            };
            if self.arrived.get(&m.id).is_some_and(|at| *at != target) {
                self.arrived.remove(&m.id);
            }
            let Some(body) = self.world.bodies.get(m.at.0).filter(|b| b.is_dynamic()) else {
                continue;
            };
            let at = (cframe_of(body.position()) * m.at.1).position;
            if at.distance(target) <= TARGET_REACH && !self.arrived.contains_key(&m.id) {
                self.arrived.insert(m.id, target);
                self.reached.push(m.id);
            }
        }
    }

    /// Add the step just taken to the server's stage counters: Rapier's
    /// stage timers, and `around`, Rook's own work around it.
    fn count_stages(&self, around: Duration) {
        let c = &self.world.physics_pipeline.counters;
        let us = |d: Duration| d.as_micros();
        rook_types::count!(ServerPhysicsSteps, 1);
        rook_types::count!(ServerPhysicsUs, us(c.step_time.time()));
        rook_types::count!(
            ServerPhysicsBroadUs,
            us(c.cd.broad_phase_time.time() + c.cd.final_broad_phase_time.time())
        );
        rook_types::count!(ServerPhysicsNarrowUs, us(c.cd.narrow_phase_time.time()));
        rook_types::count!(
            ServerPhysicsIslandsUs,
            us(c.stages.island_construction_time.time()
                + c.stages.island_constraints_collection_time.time())
        );
        rook_types::count!(ServerPhysicsSolverUs, us(c.stages.solver_time.time()));
        rook_types::count!(ServerPhysicsUpdateUs, us(c.stages.update_time.time()));
        rook_types::count!(ServerPhysicsUserChangesUs, us(c.stages.user_changes.time()));
        rook_types::count!(ServerPhysicsAroundUs, us(around));
    }

    /// What the server's steps worked on, after the frame's last: bodies
    /// awake and their colliders, collider pairs overlapping and
    /// touching, and joints with an awake body.
    fn gauge_work(&self) {
        let w = &self.world;
        let awake = |b| {
            w.bodies
                .get(b)
                .is_some_and(|rb| rb.is_dynamic() && !rb.is_sleeping())
        };
        rook_types::gauge!(ServerPhysicsAwake, w.islands.active_bodies().count());
        let touching = w
            .narrow_phase
            .contact_pairs()
            .filter(|p| p.has_any_active_contact());
        rook_types::gauge!(ServerPhysicsTouching, touching.count());
        let joints =
            (w.impulse_joints.iter()).filter(|(_, j)| awake(j.body1()) || awake(j.body2()));
        rook_types::gauge!(ServerPhysicsJoints, joints.count());
        rook_types::gauge!(ServerPhysicsPairs, w.narrow_phase.contact_pairs().count());
        let colliders = (w.islands.active_bodies()).map(|b| w.bodies[b].colliders().len());
        rook_types::gauge!(ServerPhysicsAwakeColliders, colliders.sum::<usize>());
    }

    /// Whether a step has anything to simulate: an unanchored assembly of
    /// this world's, a server's assembly a client simulates, or a mover
    /// or push to apply. Played assemblies alone aren't: they go where
    /// their updates have them.
    fn simulates_anything(&self) -> bool {
        let [local, remote] = self.moving;
        local > 0
            || (self.serves() && remote > 0)
            || !self.movers.is_empty()
            || !self.forced.is_empty()
    }

    /// A frame of `steps` steps of `h` seconds with nothing to simulate
    /// (a client without a character): no Rapier step runs, which would
    /// cost its fixed share each time for bodies that only play back. The
    /// playback clock moves on and each played assembly is put where its
    /// updates have it, as far ones always are. The colliders stay stale
    /// for queries to place.
    fn play_only(&mut self, steps: u32, h: f32) {
        self.playback.only = true;
        self.awake.clear();
        // Nothing simulated is near one: every played assembly sleeps.
        self.find_played_near(f64::from(steps) / STEP_HZ);
        for i in 0..steps {
            if i + 1 == steps {
                self.before_last_step.clear();
                self.remember_far_played();
            }
            self.play_remote(h);
        }
        self.place_far_played(h);
        if !self.playback.moved().is_empty() {
            self.generation += 1;
        }
    }

    /// Keep [`Physics::flying`]: the bodies only gravity moved over the step
    /// just taken. A body on anything feels its push too, so one at rest or
    /// driving along costs nothing here, and keeps Rapier's contact reuse.
    /// A body that stops flying keeps its hooks one step more
    /// ([`Physics::landed`]).
    fn notice_flight(&mut self, h: f32) {
        self.flying.retain(|&b| self.world.bodies.get(b).is_some());
        let mut changed = std::mem::take(&mut self.landed);
        let fall = self.world.gravity * h;
        for i in 0..self.before_step.len() {
            let (handle, v, _) = self.before_step[i];
            let Some(rb) = self.world.bodies.get(handle) else {
                continue;
            };
            let felt = rb.linvel() - v - fall * rb.gravity_scale();
            // Humanoids' controllers take over the gravity of those they hold.
            let falls = rb.is_dynamic() && rb.gravity_scale() > 0.0;
            let flying = falls && felt.length() < fall.length() * 0.1;
            if flying == self.flying.contains(&handle) {
                continue;
            }
            if flying {
                self.flying.insert(handle);
                changed.push(handle);
            } else {
                self.flying.remove(&handle);
                self.steady.remove(&handle);
                self.landed.push(handle);
            }
        }
        for handle in changed.into_iter().chain(self.landed.clone()) {
            self.set_body_hooks(handle);
        }
    }

    /// Re-read which VehicleSeats have a live Humanoid occupant, so their
    /// assemblies stay awake (creator-docs physics/sleep-system.md).
    pub(crate) fn refresh_seated_vehicle_seats(&mut self, dom: &Dom) {
        self.seated_vehicle_seats.clear();
        let Some(class) = rook_reflection::database().class_by_name("VehicleSeat") else {
            return;
        };
        let Some(seats) = dom.instances_of(class.id) else {
            return;
        };
        for seat in seats {
            if dom.is_destroyed(seat) {
                continue;
            }
            let occupied = dom.ref_property(seat, "Occupant").is_some_and(|humanoid| {
                !dom.is_destroyed(humanoid) && dom.is_a(humanoid, "Humanoid")
            });
            if !occupied {
                continue;
            }
            if let Some(&Home::Body(handle)) = self.parts.get(&seat)
                && self
                    .bodies
                    .get(&handle)
                    .is_some_and(|body| !body.remote && !body.asm.anchored)
            {
                self.seated_vehicle_seats.insert(handle);
            }
        }
    }

    /// Prevent a seated VehicleSeat's assembly from sleeping for one step.
    fn keep_seated_vehicle_seats_awake(&mut self) {
        for handle in &self.seated_vehicle_seats {
            if let Some(body) = self.world.bodies.get_mut(*handle)
                && body.is_dynamic()
            {
                body.wake_up(true);
            }
        }
    }

    /// Restart the sleep timer of each body that speeds up or slows down
    /// at [`SLEEP_ACCELERATION`] or more, as Roblox keeps such an assembly
    /// awake however slow it moves. Its acceleration is how far its
    /// velocity has got from the running mean of the last
    /// [`SLEEP_ACCELERATION_OVER`] seconds.
    fn keep_accelerating_awake(&mut self, h: f32) {
        let over = SLEEP_ACCELERATION_OVER.max(h);
        let most = SLEEP_ACCELERATION * over;
        // Rebuilt from the bodies awake for this step, so one that slept
        // starts afresh when it wakes.
        let was = std::mem::take(&mut self.steady);
        self.steady.reserve(self.before_step.len());
        for &(handle, v, w) in &self.before_step {
            let Some(rb) = self.world.bodies.get_mut(handle) else {
                continue;
            };
            let (mean_v, mean_w) = was.get(&handle).copied().unwrap_or((v, w));
            let (dv, dw) = (rb.linvel() - mean_v, rb.angvel() - mean_w);
            let reach = rb.mass_properties().max_extent();
            if dv.length() + dw.length() * reach >= most {
                rb.activation_mut().time_since_can_sleep = 0.0;
            }
            let blend = h / over;
            self.steady
                .insert(handle, (mean_v + dv * blend, mean_w + dw * blend));
        }
    }

    /// Where the moving bodies this world simulates were before the last
    /// step, for drawing between it and the step before.
    fn remember_poses(&mut self) {
        self.before_last_step.clear();
        for h in self.world.islands.active_bodies() {
            if self.bodies.get(&h).is_some_and(|b| !b.remote) || self.playback.plays(h) {
                self.before_last_step
                    .insert(h, *self.world.bodies[h].position());
            }
        }
    }

    /// Where to draw the parts of the moving assemblies this world
    /// simulates or plays back: between their last two steps, by how far
    /// the carried time is into the next (the standard interpolation, one
    /// step behind at most). Every other part is drawn at its CFrame.
    pub fn drawn_poses(&self) -> impl Iterator<Item = (InstanceId, CFrame)> + '_ {
        let along = (self.pending * STEP_HZ).clamp(0.0, 1.0) as f32;
        self.before_last_step.iter().flat_map(move |(h, before)| {
            // One handed to another machine since is drawn where it is.
            let body = (self.bodies.get(h)).filter(|b| !b.remote || self.playback.plays(*h));
            let root = self
                .world
                .bodies
                .get(*h)
                .map(|rb| between(before, rb.position(), along));
            let members = body
                .zip(root)
                .map(|(b, root)| (b.asm.members.iter()).map(move |m| (m.part, root * m.offset)));
            members.into_iter().flatten()
        })
    }

    /// Turn motors toward their DesiredAngle, then write moving parts'
    /// CFrame and velocities into the DOM. Returns the parts that fell
    /// below Workspace.FallenPartsDestroyHeight or whose motion turned NaN or
    /// infinite (the caller destroys them, as Roblox does).
    ///
    /// The writes don't fire Changed: Roblox doesn't fire property signals
    /// for physics-driven CFrame and velocity changes (Inference from the
    /// creator-docs note on GetPropertyChangedSignal and physics).
    pub fn write_back(&mut self, dom: &mut Dom) -> Vec<InstanceId> {
        profiling::scope!("Physics::write_back");
        self.report_quarantine(dom);
        let Some(props) = self.props.take() else {
            return Vec::new();
        };
        self.step_motors(dom, &props);
        self.write_constraint_readings(dom, &props);
        let mut fallen = std::mem::take(&mut self.lost);
        let active = self.world.islands.active_bodies();
        let far = self.playback.moved().iter().copied();
        for handle in active.filter(|h| !self.playback.far(*h)).chain(far) {
            let Some(body) = self.bodies.get(&handle) else {
                continue;
            };
            let root = cframe_of(self.world.bodies[handle].position());
            if body.remote {
                // Its machine writes it; it falls out of the world here too.
                if root.position.y < self.fallen_height {
                    fallen.extend(body.asm.members.iter().map(|m| m.part));
                }
                if !self.playback.plays(handle) && !self.playback.leads(handle) {
                    continue;
                }
            } else {
                for m in &body.asm.members {
                    if (root * m.offset).position.y < self.fallen_height {
                        fallen.push(m.part);
                    }
                }
            }
            for m in &body.asm.members {
                self.bounds.mark(m.part);
            }
            rook_types::count!(PhysicsBodiesTouched, 1);
            self.write_body(dom, &props, handle);
        }
        // Gone to sleep in these steps: at rest, as Roblox reads them
        // (observed: a sleeping block's velocity reads zero).
        for handle in std::mem::take(&mut self.awake) {
            let asleep = self
                .world
                .bodies
                .get(handle)
                .is_some_and(RigidBody::is_sleeping);
            if asleep && self.bodies.get(&handle).is_some_and(|b| !b.remote) {
                self.write_body(dom, &props, handle);
            }
        }
        // Our own writes aren't changes to apply next time.
        self.cursor = dom.journal().end();
        self.props = Some(props);
        fallen
    }

    /// Write where body `h` is and how fast it moves into its parts.
    pub(crate) fn write_body(&self, dom: &mut Dom, props: &Props, h: RigidBodyHandle) {
        let (Some(body), Some(rb)) = (self.bodies.get(&h), self.world.bodies.get(h)) else {
            return;
        };
        let root = cframe_of(rb.position());
        let (linear, angular) = self.exposed_velocity(h);
        let linvel = Value::Vector3(Vector3(linear));
        let angvel = Value::Vector3(Vector3(angular));
        // When the root moves, its entry in the journal stands for the
        // whole assembly (readers that need the others ask
        // [`Physics::moved_with`]), so replication sends one pose per
        // assembly, as Roblox does, and readers look at one entry, not one
        // per part. A member a motor turns while the root holds still is
        // journaled itself.
        let root_moved = dom.property(body.asm.root(), props.cframe) != Some(Value::CFrame(root));
        let start = dom.journal().end();
        for (i, m) in body.asm.members.iter().enumerate() {
            let cf = Value::CFrame(root * m.offset);
            if i == 0 || !root_moved {
                rook_dom::ignore_stale(dom.set_property(m.part, props.cframe, cf));
            } else {
                dom.load_property(m.part, props.cframe, cf);
            }
            // No journal reader wants a moving part's velocities: no
            // Changed fires for them, nothing draws them, and replication
            // sends them with the pose. Journaled, they were two of every
            // three entries each frame, which every reader looked at.
            dom.load_property(m.part, props.linear_velocity, linvel.clone());
            dom.load_property(m.part, props.angular_velocity, angvel.clone());
        }
        dom.journal_mut().mark_motion(start);
    }

    fn write_constraint_readings(&mut self, dom: &mut Dom, props: &Props) {
        for (id, reading) in std::mem::take(&mut self.parted) {
            if !self.readings.contains_key(&id) {
                reading.clear(dom, &props.readable, id);
            }
        }
        for (&id, reading) in &mut self.readings {
            reading.write(dom, &props.readable, id, &self.world.bodies);
        }
        let dt = self.last_dt as f32;
        for &id in self.constraints.keys() {
            if reel(dom, id, dt) {
                self.dirty.insert(id);
            }
        }
    }

    fn step_motors(&mut self, dom: &mut Dom, props: &Props) {
        let dt = self.last_dt;
        let turned: Vec<RigidBodyHandle> = self
            .motored
            .iter()
            .filter(|h| {
                // Every motor steps, even after one has turned.
                self.bodies[*h].motors.iter().fold(false, |any, j| {
                    joints::drives::step_motor(dom, props, j, dt) | any
                })
            })
            .copied()
            .collect();
        for h in turned {
            self.refresh_offsets(dom, h);
        }
    }
}

const WINCH_ARRIVED: f32 = 1e-3;

fn reel(dom: &mut Dom, id: InstanceId, dt: f32) -> bool {
    if dom.class_name(id) != "RopeConstraint" || dom.bool_property(id, "WinchEnabled") != Some(true)
    {
        return false;
    }
    let number = |name| dom.float_property(id, name).unwrap_or(0.0);
    let (length, target) = (number("Length"), number("WinchTarget").max(0.0));
    let most = number("WinchSpeed").max(0.0) * dt;
    let sharp = number("WinchResponsiveness").max(0.0) / STEP_HZ as f32;
    let closes = (0.25 * sharp * sharp / (1.0 + sharp)).min(1.0);
    let left = (target - length) * (1.0 - closes).powf(dt * STEP_HZ as f32);
    let next = if left.abs() < WINCH_ARRIVED {
        target
    } else {
        target - left
    };
    let next = length + (next - length).clamp(-most, most);
    if next != length {
        rook_dom::ignore_stale(dom.set_property_by_name(id, "Length", Value::Float32(next)));
    }
    next != length
}
