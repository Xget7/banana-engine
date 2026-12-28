//! Assemblies the server simulates, on a client: their replicated poses
//! are played back a little behind the newest, between updates, as
//! Roblox's client shows them (docs/behavior/replication.md#physics). The
//! standard snapshot interpolation: each update is kept with the server's
//! time, and every step moves the body, as a kinematic target, to where
//! the updates around the playback time put it (cubic Hermite between
//! their positions and velocities). Contacts, a floor's velocity under a
//! Humanoid, drawing and scripts all see that motion.

use std::collections::VecDeque;

use super::*;
use crate::joints::part_joints;

/// How far behind the newest update the client shows a server's assembly.
/// Measured in Studio: a part the server moved at a steady speed was shown
/// 0.127 to 0.164 s (median 0.146) behind the server's newest update the
/// client had, which arrived about 30 times a second.
const DELAY: f64 = 0.146;

const PLACED_HOLD: f64 = 0.185;

/// Past the server's newest frame (its updates are late), a track goes on
/// at its velocity for at most this long, then waits (Inference: the delay
/// is there to cover late updates, so a gap longer than it is a stop).
const EXTRAPOLATE: f64 = DELAY;

/// The playback clock closes the gap to its target over about this long,
/// so updates arriving unevenly (the server falling behind and catching
/// up) don't jerk what's shown; further off than [`JUMP`], it jumps there.
const CATCH_UP: f64 = 1.0;
const JUMP: f64 = 0.5;

/// How far past a simulated body's box something must be for that body
/// not to feel it within a frame, beyond how far the two move: a
/// Humanoid's floor and climbing rays reach 2 studs past its body
/// (`humanoid/floor.rs`, `humanoid/climb.rs`), doubled for slack.
const REACH: f32 = 4.0;

/// One update of an assembly: where its body was and how fast it moved.
#[derive(Debug, Clone, Copy)]
struct Snapshot {
    time: f64,
    pose: CFrame,
    /// The velocity of the body's origin (the root part's place), from
    /// the assembly's (its center of mass's) and its spin.
    linear: glam::Vec3,
    angular: glam::Vec3,
}

#[derive(Debug, Clone, Copy)]
struct Placed {
    sent: Snapshot,
    shown: Snapshot,
}

#[derive(Debug, Clone)]
struct Track {
    snapshots: VecDeque<Snapshot>,
    lead: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Playback {
    tracks: FxHashMap<RigidBodyHandle, Track>,
    released: FxHashMap<RigidBodyHandle, (glam::Vec3, glam::Vec3)>,
    /// The server time shown now.
    clock: Option<f64>,
    /// The newest update's server time.
    newest: f64,
    previous: f64,
    pub(crate) written: FxHashMap<InstanceId, Written>,
    /// The server time of the updates being applied.
    receiving: Option<f64>,
    /// The assemblies those updates moved, with the part each update
    /// wrote.
    received: Vec<(RigidBodyHandle, InstanceId)>,
    placements: Vec<InstanceId>,
    placed: FxHashMap<RigidBodyHandle, Placed>,
    carrying: Vec<RigidBodyHandle>,
    /// The far ones put somewhere new after the last frame, in handle
    /// order: the only ones to write.
    moved: Vec<RigidBodyHandle>,
    /// The last frame played assemblies back without stepping: nothing
    /// here is simulated (see [`Physics::step`]).
    pub(crate) only: bool,
    /// The played assemblies a body this world simulates could touch or
    /// sense this frame, which move at every step.
    near: FxHashSet<RigidBodyHandle>,
    /// The others, with how fast they moved over the frame's last step.
    /// They sleep in Rapier, so steps cost nothing for them (it works out
    /// every awake body's colliders and boxes at each step, moved or not),
    /// and are put where the updates have them once, after the frame:
    /// nothing feels them in between, and what reads them (drawing,
    /// scripts, queries, the DOM) reads them after the frame or between
    /// its last two steps. A kinematic body's velocity is how it moved
    /// over a step, so theirs are kept here, as Rapier keeps none for one
    /// asleep.
    far: FxHashMap<RigidBodyHandle, (glam::Vec3, glam::Vec3)>,
}

impl Playback {
    pub(crate) fn forget(&mut self, h: RigidBodyHandle) {
        self.tracks.remove(&h);
        self.released.remove(&h);
        self.placed.remove(&h);
        self.near.remove(&h);
        self.far.remove(&h);
        self.moved.retain(|&m| m != h);
    }

    /// The far played assemblies the last frame put somewhere new.
    pub(crate) fn moved(&self) -> &[RigidBodyHandle] {
        &self.moved
    }

    /// Whether `h` is played and asleep in Rapier this frame (see `far`).
    pub(crate) fn far(&self, h: RigidBodyHandle) -> bool {
        self.far.contains_key(&h)
    }

    pub(crate) fn release(&mut self, h: RigidBodyHandle, velocity: (glam::Vec3, glam::Vec3)) {
        self.released.insert(h, velocity);
    }

    pub(crate) fn plays(&self, h: RigidBodyHandle) -> bool {
        self.tracks.contains_key(&h)
    }

    pub(crate) fn is_receiving(&self) -> bool {
        self.receiving.is_some()
    }

    pub(crate) fn any(&self) -> bool {
        !self.tracks.is_empty()
    }

    pub(crate) fn leads(&self, h: RigidBodyHandle) -> bool {
        self.placed
            .get(&h)
            .is_some_and(|p| p.shown.time > p.sent.time)
    }

    /// Advance the clock by a step of `h` seconds.
    fn advance(&mut self, h: f64) -> f64 {
        let target = self.newest - DELAY;
        let clock = match self.clock {
            Some(c) if (target - (c + h)).abs() <= JUMP => {
                let c = c + h;
                c + (target - c) * (h / CATCH_UP).min(1.0)
            }
            _ => target,
        };
        self.clock = Some(clock);
        clock
    }

    fn shown_at(&self, time: f64) -> f64 {
        let due = time - DELAY;
        self.clock
            .filter(|clock| (due - clock).abs() <= JUMP)
            .unwrap_or(due)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Written {
    at: CFrame,
    linear: glam::Vec3,
    angular: glam::Vec3,
}

impl Written {
    fn named(dom: &Dom, part: InstanceId) -> Option<Self> {
        let vector = |name| dom.vector3_property(part, name).unwrap_or_default();
        Some(Self {
            at: dom.cframe_property(part, "CFrame")?,
            linear: vector("AssemblyLinearVelocity"),
            angular: vector("AssemblyAngularVelocity"),
        })
    }

    pub(crate) fn read(dom: &Dom, props: &Props, part: InstanceId) -> Option<Self> {
        let Some(Value::CFrame(at)) = dom.property(part, props.cframe) else {
            return None;
        };
        let vector = |p| match dom.property(part, p) {
            Some(Value::Vector3(v)) => v.0,
            _ => glam::Vec3::ZERO,
        };
        Some(Self {
            at,
            linear: vector(props.linear_velocity),
            angular: vector(props.angular_velocity),
        })
    }
}

#[derive(Debug, Default)]
pub(crate) struct Carried {
    bodies: Vec<CarriedBody>,
    parts: FxHashMap<InstanceId, (usize, CFrame)>,
}

#[derive(Debug)]
struct CarriedBody {
    track: Track,
    shown: CFrame,
    velocity: (glam::Vec3, glam::Vec3),
}

impl Snapshot {
    fn ahead(self, seconds: f32) -> CFrame {
        let spin = glam::Quat::from_scaled_axis(self.angular * seconds);
        let turn = spin * glam::Quat::from_mat3(&self.pose.rotation);
        CFrame {
            position: self.pose.position + self.linear * seconds,
            rotation: glam::Mat3::from_quat(turn.normalize()),
        }
    }

    fn moved(self, to: CFrame) -> bool {
        self.pose.position.distance(to.position) > 1e-3
            || !self.pose.rotation.abs_diff_eq(to.rotation, 1e-3)
    }

    fn moved_to(self, offset: CFrame) -> Self {
        let lever = self.pose.rotation * offset.position;
        Self {
            pose: self.pose * offset,
            linear: self.linear + self.angular.cross(lever),
            ..self
        }
    }
}

impl Track {
    fn moved_to(&self, offset: CFrame) -> Self {
        Self {
            snapshots: self.snapshots.iter().map(|s| s.moved_to(offset)).collect(),
            lead: self.lead,
        }
    }

    fn rests(&self) -> bool {
        self.snapshots.len() == 1
            && self.snapshots[0].linear == glam::Vec3::ZERO
            && self.snapshots[0].angular == glam::Vec3::ZERO
    }

    fn at(&self, clock: f64) -> CFrame {
        sample(&self.snapshots, clock + self.lead)
    }
}

fn arrived(dom: &Dom, from: u64) -> FxHashSet<InstanceId> {
    (dom.journal().since(from).iter())
        .filter_map(|change| match change {
            Change::Reparented { subtree, .. } => Some(subtree),
            _ => None,
        })
        .flatten()
        .copied()
        .collect()
}

/// Where a track has its body at `t`.
fn sample(track: &VecDeque<Snapshot>, t: f64) -> CFrame {
    let Some(i) = track.iter().position(|s| s.time > t) else {
        let last = track.back().expect("tracks aren't empty");
        return last.ahead((t - last.time).clamp(0.0, EXTRAPOLATE) as f32);
    };
    let Some(a) = i.checked_sub(1).map(|i| track[i]) else {
        return track[0].pose;
    };
    let b = track[i];
    let span = (b.time - a.time) as f32;
    let s = ((t - a.time) as f32 / span).clamp(0.0, 1.0);
    let (s2, s3) = (s * s, s * s * s);
    let position = a.pose.position * (2.0 * s3 - 3.0 * s2 + 1.0)
        + a.linear * span * (s3 - 2.0 * s2 + s)
        + b.pose.position * (-2.0 * s3 + 3.0 * s2)
        + b.linear * span * (s3 - s2);
    let turn =
        glam::Quat::from_mat3(&a.pose.rotation).slerp(glam::Quat::from_mat3(&b.pose.rotation), s);
    CFrame {
        position,
        rotation: glam::Mat3::from_quat(turn.normalize()),
    }
}

fn sent_velocity(
    track: &VecDeque<Snapshot>,
    t: f64,
    center: glam::Vec3,
) -> (glam::Vec3, glam::Vec3) {
    let at = |s: &Snapshot| {
        let linear = s.linear + s.angular.cross(s.pose.rotation * center);
        (linear, s.angular)
    };
    let Some(i) = track.iter().position(|s| s.time > t) else {
        let last = track.back().expect("tracks aren't empty");
        if t - last.time > EXTRAPOLATE {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        }
        return at(last);
    };
    let b = &track[i];
    let a = &track[i.saturating_sub(1)];
    let span = (b.time - a.time).max(f64::EPSILON);
    let s = ((t - a.time) / span).clamp(0.0, 1.0) as f32;
    (at(a).0.lerp(at(b).0, s), a.angular.lerp(b.angular, s))
}

impl Physics {
    pub fn receive_placements(&mut self, parts: Vec<InstanceId>) {
        self.playback.placements = parts;
    }

    /// Apply what arrived from the server in one of its frames, at server
    /// time `time`: the server's assemblies keep their new poses to play
    /// back rather than jump there, and the DOM keeps showing where they
    /// are now, so scripts never see the newest pose ahead of time.
    pub fn receive_updates(&mut self, dom: &mut Dom, time: f64) {
        // Built now if no query has yet: an assembly's update carries only
        // the part that moved, and playback places the rest.
        self.playback.previous = self.playback.newest;
        self.playback.newest = self.playback.newest.max(time);
        let placements: Vec<(InstanceId, Written)> =
            (std::mem::take(&mut self.playback.placements).into_iter())
                .filter_map(|part| Some((part, Written::named(dom, part)?)))
                .collect();
        for h in std::mem::take(&mut self.playback.carrying) {
            self.set_surface_velocity(h, glam::Vec3::ZERO);
        }
        let rejoining = self.rejoining(dom, &placements);
        self.playback.receiving = Some(time);
        self.sync(dom);
        self.playback.receiving = None;
        for (h, p) in std::mem::take(&mut self.playback.placed) {
            if p.shown.time > p.sent.time {
                let snapshots = VecDeque::from([Snapshot {
                    time,
                    linear: glam::Vec3::ZERO,
                    angular: glam::Vec3::ZERO,
                    ..p.sent
                }]);
                let track = Track {
                    snapshots,
                    lead: 0.0,
                };
                self.playback.tracks.insert(h, track);
            }
        }
        // An assembly this frame didn't move held still at its last pose:
        // the server sends only changes, and a part coming to rest may
        // last have sent a velocity it no longer has.
        for Track {
            snapshots: track, ..
        } in self.playback.tracks.values_mut()
        {
            if let Some(&last) = track.back()
                && last.time < time
                && (last.linear != glam::Vec3::ZERO || last.angular != glam::Vec3::ZERO)
            {
                track.push_back(Snapshot {
                    time,
                    linear: glam::Vec3::ZERO,
                    angular: glam::Vec3::ZERO,
                    ..last
                });
            }
        }
        // Only the parts the updates wrote show anything else than where
        // they are now; the rest of each assembly already does.
        let mut received = std::mem::take(&mut self.playback.received);
        received.sort_unstable_by_key(|(h, part)| (h.into_raw_parts(), *part));
        received.dedup();
        if let Some(props) = self.props.take() {
            for (part, at) in placements {
                if rejoining
                    .iter()
                    .any(|&(p, root)| p == part && self.root_of(p) == Some(root))
                {
                    continue;
                }
                if let Some(h) = self.put_placed(dom, &props, part, at, time) {
                    received.retain(|&(body, _)| body != h);
                }
            }
            rook_types::count!(PhysicsBodiesTouched, received.len());
            for &(h, part) in &received {
                self.restore_part(dom, &props, h, part);
            }
            self.props = Some(props);
        }
        received.clear();
        self.playback.received = received;
        self.cursor = dom.journal().end();
    }

    fn rejoining(
        &self,
        dom: &Dom,
        placements: &[(InstanceId, Written)],
    ) -> Vec<(InstanceId, InstanceId)> {
        if placements.is_empty() {
            return Vec::new();
        }
        let joined = arrived(dom, self.cursor);
        (placements.iter())
            .filter_map(|&(part, _)| Some((part, self.root_of(part)?)))
            .filter(|&(part, root)| {
                part != root
                    && part_joints(dom, part)
                        .iter()
                        .any(|j| joined.contains(&j.id))
            })
            .collect()
    }

    fn put_placed(
        &mut self,
        dom: &mut Dom,
        props: &Props,
        part: InstanceId,
        at: Written,
        time: f64,
    ) -> Option<RigidBodyHandle> {
        let h = self.body_of(part)?;
        let body = self.bodies.get(&h).filter(|b| b.remote)?;
        rook_dom::ignore_stale(dom.set_property(part, props.cframe, Value::CFrame(at.at)));
        for m in &body.asm.members {
            let linear = Value::Vector3(Vector3(at.linear));
            let angular = Value::Vector3(Vector3(at.angular));
            dom.load_property(m.part, props.linear_velocity, linear);
            dom.load_property(m.part, props.angular_velocity, angular);
        }
        self.playback.forget(h);
        self.teleport(dom, props, h, part);
        if at.linear != glam::Vec3::ZERO
            && let Some(rb) = self.world.bodies.get(h)
        {
            let pose = cframe_of(rb.position());
            let com = pose.rotation * rb.local_center_of_mass();
            let snapshot = Snapshot {
                time,
                pose,
                linear: at.linear - at.angular.cross(com),
                angular: at.angular,
            };
            let placed = Placed {
                sent: snapshot,
                shown: snapshot,
            };
            self.playback.placed.insert(h, placed);
        }
        self.set_surface_velocity(h, at.linear);
        self.playback.carrying.push(h);
        Some(h)
    }

    fn set_surface_velocity(&mut self, h: RigidBodyHandle, velocity: glam::Vec3) {
        let Some(rb) = self.world.bodies.get_mut(h) else {
            return;
        };
        rb.user_data = contacts::pack_velocity(velocity);
        self.set_body_hooks(h);
    }

    pub(crate) fn carry_track(&self, h: RigidBodyHandle, carried: &mut Carried) {
        let (Some(body), Some(rb)) = (self.bodies.get(&h), self.world.bodies.get(h)) else {
            return;
        };
        let track = match self.playback.tracks.get(&h) {
            Some(track) => track.clone(),
            None if self.receives(h) => Track {
                snapshots: VecDeque::from([Snapshot {
                    time: self.playback.previous,
                    pose: cframe_of(rb.position()),
                    linear: glam::Vec3::ZERO,
                    angular: glam::Vec3::ZERO,
                }]),
                lead: 0.0,
            },
            None => return,
        };
        let at = carried.bodies.len();
        carried.bodies.push(CarriedBody {
            track,
            shown: cframe_of(rb.position()),
            velocity: self.velocity_of(h),
        });
        let members = body.asm.members.iter();
        carried
            .parts
            .extend(members.map(|m| (m.part, (at, m.offset))));
    }

    pub(crate) fn resume_track(
        &mut self,
        dom: &mut Dom,
        props: &Props,
        h: RigidBodyHandle,
        carried: &Carried,
    ) {
        let Some(root) = self
            .bodies
            .get(&h)
            .filter(|b| b.remote)
            .map(|b| b.asm.root())
        else {
            return;
        };
        let Some(&(at, offset)) = carried.parts.get(&root) else {
            return;
        };
        let CarriedBody {
            track,
            shown,
            velocity,
        } = &carried.bodies[at];
        let updated = (self.bodies[&h].asm.members.iter())
            .any(|m| self.playback.written.contains_key(&m.part));
        if !updated && track.rests() {
            return;
        }
        let Some(rb) = self.world.bodies.get_mut(h) else {
            return;
        };
        rb.set_position(pose_of(&(*shown * offset)), false);
        rb.sleep();
        self.playback.released.remove(&h);
        self.playback.tracks.insert(h, track.moved_to(offset));
        self.playback.far.insert(h, *velocity);
        self.write_body(dom, props, h);
    }

    /// Whether a move of `h` in the changes being applied is a server
    /// update, which playback shows when its time comes rather than now.
    pub(crate) fn receives(&self, h: RigidBodyHandle) -> bool {
        self.playback.receiving.is_some() && self.bodies.get(&h).is_some_and(|b| b.remote)
    }

    /// A replicated move of the server's assembly `h`: keep it to play
    /// back. Anything else moving it (a local script) puts it there at
    /// once, as on Roblox, until the next update.
    pub(crate) fn replicated_move(
        &mut self,
        dom: &Dom,
        props: &Props,
        h: RigidBodyHandle,
        part: InstanceId,
    ) -> bool {
        let Some(time) = self.playback.receiving else {
            return false;
        };
        let (Some(body), Some(rb)) = (self.bodies.get(&h), self.world.bodies.get(h)) else {
            return false;
        };
        if !body.remote {
            return false;
        }
        // The part the server sent, usually its root: the others follow
        // it by this client's copy of the joints.
        let Some(Written {
            at: cf,
            linear,
            angular,
        }) =
            (self.playback.written.get(&part).copied()).or_else(|| Written::read(dom, props, part))
        else {
            return false;
        };
        let pose = cf * body.asm.offset_of(part).unwrap_or_default().inverse();
        let com = pose.rotation * rb.local_center_of_mass();
        let linear = linear - angular.cross(com);
        let placed = self.playback.placed.remove(&h);
        if placed.is_some_and(|p| !p.sent.moved(pose)) {
            return false;
        }
        let previous = self.playback.previous;
        let clock = self.playback.shown_at(time);
        let pose_now = cframe_of(rb.position());
        let released = self.playback.released.remove(&h);
        let (from, (linear_now, angular_now)) = match released {
            Some(v) if previous >= clock && previous < time => {
                let center = pose_now.rotation * rb.local_center_of_mass();
                (previous, (v.0 - v.1.cross(center), v.1))
            }
            _ => (clock, self.velocity_of(h)),
        };
        let current = Snapshot {
            time: from,
            pose: pose_now,
            linear: linear_now,
            angular: angular_now,
        };
        let Track {
            snapshots: track,
            lead,
        } = self.playback.tracks.entry(h).or_insert_with(|| {
            // Played on from where it's shown.
            let (first, lead) =
                placed.map_or((current, from - clock), |p| (p.shown, DELAY - PLACED_HOLD));
            Track {
                snapshots: VecDeque::from([first]),
                lead,
            }
        });
        let held = clock + *lead;
        if let Some(&last) = track.back()
            && last.time < held
            && held < time
            && last.linear == glam::Vec3::ZERO
            && last.angular == glam::Vec3::ZERO
        {
            track.push_back(Snapshot { time: held, ..last });
        }
        // Updates of one server frame arrive together; the last counts.
        if track.back().is_some_and(|s| s.time >= time) {
            track.pop_back();
        }
        track.push_back(Snapshot {
            time,
            pose,
            linear,
            angular,
        });
        self.playback.received.push((h, part));
        true
    }

    /// Put back what an update wrote into `part` (of the played body
    /// `h`): where it's shown now, and how fast it moves.
    fn restore_part(&self, dom: &mut Dom, props: &Props, h: RigidBodyHandle, part: InstanceId) {
        let (Some(body), Some(rb)) = (self.bodies.get(&h), self.world.bodies.get(h)) else {
            return;
        };
        let Some(offset) = body.asm.offset_of(part) else {
            return;
        };
        let (linear, angular) = self.exposed_velocity(h);
        let cf = Value::CFrame(cframe_of(rb.position()) * offset);
        rook_dom::ignore_stale(dom.set_property(part, props.cframe, cf));
        dom.load_property(part, props.linear_velocity, Value::Vector3(Vector3(linear)));
        dom.load_property(
            part,
            props.angular_velocity,
            Value::Vector3(Vector3(angular)),
        );
    }

    pub(crate) fn exposed_velocity(&self, h: RigidBodyHandle) -> (glam::Vec3, glam::Vec3) {
        if self.playback.leads(h)
            && let Some(p) = self.playback.placed.get(&h)
            && let Some(rb) = self.world.bodies.get(h)
        {
            let center = p.shown.pose.rotation * rb.local_center_of_mass();
            let linear = p.shown.linear + p.shown.angular.cross(center);
            return (linear, p.shown.angular);
        }
        let played = (self.playback.tracks.get(&h))
            .zip(self.playback.clock)
            .zip(self.world.bodies.get(h));
        let Some(((track, clock), rb)) = played else {
            return self.velocity_of(h);
        };
        sent_velocity(
            &track.snapshots,
            clock + track.lead,
            rb.local_center_of_mass(),
        )
    }

    /// How fast body `h` moves: a far played one's kept velocity, else
    /// Rapier's.
    pub(crate) fn velocity_of(&self, h: RigidBodyHandle) -> (glam::Vec3, glam::Vec3) {
        if let Some(&v) = self.playback.far.get(&h) {
            return v;
        }
        (self.world.bodies.get(h)).map_or((glam::Vec3::ZERO, glam::Vec3::ZERO), |rb| {
            (rb.linvel(), rb.angvel())
        })
    }

    /// Before a frame of `dt` seconds of steps: find the played
    /// assemblies near a body this world simulates (see `near`), by the
    /// broad phase's boxes, each simulated body's grown by how far it and
    /// the fastest played assembly can close in the frame, plus [`REACH`].
    /// Those wake; the rest (`far`) sleep.
    pub(crate) fn find_played_near(&mut self, dt: f64) {
        self.playback.near.clear();
        if !self.playback.any() {
            self.playback.far.clear();
            return;
        }
        let dt = dt as f32;
        let speed = |rb: &RigidBody, linear: glam::Vec3, angular: glam::Vec3| {
            linear.length() + angular.length() * rb.mass_properties().max_extent()
        };
        let mut fastest = 0.0f32;
        for (handle, track) in &self.playback.tracks {
            if let Some(rb) = self.world.bodies.get(*handle) {
                for s in &track.snapshots {
                    fastest = fastest.max(speed(rb, s.linear, s.angular));
                }
            }
        }
        let pipeline = self.world.query_pipeline();
        for handle in self.world.islands.active_bodies() {
            let rb = &self.world.bodies[handle];
            let simulated = rb.is_dynamic() && self.bodies.get(&handle).is_some_and(|b| !b.remote);
            if !simulated {
                continue;
            }
            let mut colliders = rb.colliders().iter();
            let Some(first) = colliders.next().and_then(|c| self.world.colliders.get(*c)) else {
                continue;
            };
            let mut aabb = first.compute_aabb();
            for co in colliders.filter_map(|c| self.world.colliders.get(*c)) {
                aabb.merge(&co.compute_aabb());
            }
            let grow = (speed(rb, rb.linvel(), rb.angvel()) + fastest) * dt + REACH;
            let aabb = aabb.loosened(grow);
            for (_, co) in pipeline.intersect_aabb_conservative(aabb) {
                if let Some(parent) = co.parent()
                    && self.playback.tracks.contains_key(&parent)
                {
                    self.playback.near.insert(parent);
                }
            }
        }
        let Playback {
            tracks, near, far, ..
        } = &mut self.playback;
        for handle in tracks.keys() {
            let Some(rb) = self.world.bodies.get_mut(*handle) else {
                continue;
            };
            if near.contains(handle) {
                far.remove(handle);
                rb.wake_up(true);
            } else if !far.contains_key(handle) {
                far.insert(*handle, (rb.linvel(), rb.angvel()));
                rb.sleep();
            }
        }
    }

    /// Before the frame's last step: where each far played assembly is
    /// then, for drawing between the last two steps.
    pub(crate) fn remember_far_played(&mut self) {
        let Some(clock) = self.playback.clock else {
            return;
        };
        for (handle, track) in &self.playback.tracks {
            if self.playback.far.contains_key(handle) {
                (self.before_last_step).insert(*handle, pose_of(&track.at(clock)));
            }
        }
    }

    /// After a frame whose last step was `h` seconds: put each far played
    /// assembly where its updates have it now, its colliders too, moving
    /// at what it covered over that step, as Rapier works out a moved
    /// kinematic body's velocity. One holding still is left as it is.
    pub(crate) fn place_far_played(&mut self, h: f32) {
        self.playback.moved.clear();
        let Some(clock) = self.playback.clock else {
            return;
        };
        let Playback {
            tracks, far, moved, ..
        } = &mut self.playback;
        for (handle, v) in far.iter_mut() {
            let (Some(track), Some(rb)) = (tracks.get(handle), self.world.bodies.get_mut(*handle))
            else {
                continue;
            };
            let now = pose_of(&track.at(clock));
            let before = self.before_last_step.get(handle).copied().unwrap_or(now);
            let step = RigidBodyPosition {
                position: before,
                next_position: now,
            };
            let vels = step.interpolate_velocity(1.0 / h, rb.local_center_of_mass());
            let velocity = (vels.linvel, vels.angvel);
            if *rb.position() == now && *v == velocity {
                continue;
            }
            *v = velocity;
            rook_types::count!(PhysicsPlayedMoves, 1);
            rb.set_position(now, false);
            self.stale.insert(*handle);
            moved.push(*handle);
        }
        moved.sort_unstable_by_key(|h| h.into_raw_parts());
    }

    /// Before a step of `h` seconds: move each played assembly near
    /// something simulated to where its updates have it at the step's end.
    pub(crate) fn play_remote(&mut self, h: f32) {
        self.lead_supports(h);
        if !self.playback.any() {
            return;
        }
        let clock = self.playback.advance(f64::from(h));
        let Playback { tracks, near, .. } = &mut self.playback;
        for (handle, track) in tracks {
            // Keep the update before the clock, for the span it's in.
            let holding = track.lead < 0.0
                && (track.snapshots.front()).is_some_and(|s| clock + track.lead < s.time);
            if !holding {
                track.lead = track.lead.max(0.0);
                track.lead -= track.lead * (f64::from(h) / CATCH_UP).min(1.0);
            }
            let shown = clock + track.lead;
            while track.snapshots.len() > 1 && track.snapshots[1].time <= shown {
                track.snapshots.pop_front();
            }
            if near.contains(handle)
                && let Some(rb) = self.world.bodies.get_mut(*handle)
            {
                rook_types::count!(PhysicsPlayedMoves, 1);
                rb.set_next_kinematic_position(pose_of(&track.at(clock)));
            }
        }
    }

    fn lead_supports(&mut self, h: f32) {
        if self.playback.placed.is_empty() {
            return;
        }
        let supports: FxHashSet<_> = (self.supports())
            .filter_map(|part| self.body_of(part))
            .collect();
        for body in supports {
            let (Some(placed), Some(rb)) = (
                self.playback.placed.get_mut(&body),
                self.world.bodies.get_mut(body),
            ) else {
                continue;
            };
            let time = placed.shown.time + f64::from(h);
            if time - placed.sent.time > EXTRAPOLATE {
                continue;
            }
            placed.shown.pose = placed.shown.ahead(h);
            placed.shown.time = time;
            rb.set_position(pose_of(&placed.shown.pose), true);
        }
    }
}
