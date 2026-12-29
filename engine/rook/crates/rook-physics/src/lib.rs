//! Roblox physics semantics over Rapier. Each world simulates the
//! assemblies its machine owns ([`Authority`]); the rest follow where
//! replication puts them. Findings are in `docs/behavior/physics/`.

pub mod assembly;
mod buoyancy;
pub mod contacts;
mod convert;
mod explosion;
pub mod fluid;
pub mod geometry;
pub mod humanoid;
pub mod joints;
mod manager;
pub mod ownership;
pub mod query;
mod remote;
mod sensing;
mod shape;
mod step;
mod sync;

use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::{FxHashMap, FxHashSet};

use rapier3d::prelude::*;
use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::PropertyId;
use rook_types::{CFrame, Value, Vector3};

pub use shape::terrain::{TerrainChunk, TerrainTriangle, terrain_slabs, terrain_workers};
pub use shape::{
    in_workspace_world, is_part, is_world_model, part_box, part_shape, workspace_parts,
};

pub use explosion::Blast;
pub use query::{CastShape, Filter, Hit, Region, Sweep};

use assembly::bodies::{Body, Home, Static};
use assembly::{Assembly, is_massless};
use contacts::groups::CollisionGroups;
use convert::{between, cframe_of, pose_of};
use joints::constraints::{Drive, Spec, apply_drive, revolute_angle, slide_position};
use joints::drives::{BuiltConstraint, DriveSource, Driven};
use joints::movers::Mover;
use joints::readings::Reading;
use joints::{Joint, JointKind, active_joint, endpoints, is_joint};
use sync::props::Props;

use contacts::{groups, materials};
pub use joints::constraints::joined_without_collision;
use joints::{constraints, movers};
pub use manager::{Readied, Sensed};
pub use shape::mesh::{MeshHulls, box_hull, mesh_hulls};
pub use shape::saved::saved_blob;
use shape::{saved, terrain};

/// Roblox simulates at 240 Hz (creator-docs "Adaptive timestepping": 240,
/// 120 or 60 Hz per assembly; Rook always uses 240, an Approximation).
pub const STEP_HZ: f64 = 240.0;

/// Size the worker threads collision detection and the solver use. The
/// engine gives physics its share of the machine (half the cores), so a
/// server stepping physics leaves the rest to the client, the renderer and
/// content decoding; without a call, Rayon's default (every core) stands.
/// Only the first call counts. It's Rayon's global pool, not
/// a pool of the world's own: Rapier hands a whole step to a world's own
/// pool, a cross-thread wake-up per 240 Hz step that made small places
/// slower. Rapier lays the parallel work out the same whatever the pool's
/// size, so results don't depend on it.
pub fn size_worker_pool(threads: usize) {
    static SIZED: std::sync::Once = std::sync::Once::new();
    SIZED.call_once(|| {
        // Fails only if something else built the global pool first; then
        // that size stands.
        let _ = rapier3d::rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .thread_name(|i| format!("physics-{i}"))
            .build_global();
    });
}

/// Workspace.Gravity's default, in studs/s² (creator-docs Workspace.Gravity).
const DEFAULT_GRAVITY: f32 = 196.2;

/// Workspace.FallenPartsDestroyHeight's default (creator-docs).
const DEFAULT_FALLEN_HEIGHT: f32 = -500.0;

const FALLEN_HEIGHT_LIMIT: f32 = 50_000.0;

/// A part's volume, from its shape and Size: a truss, or a union or
/// MeshPart without saved geometry, is its box.
pub fn part_volume(dom: &Dom, part: InstanceId) -> f32 {
    match dom.vector3_property(part, "Size") {
        Some(s) => part_shape(dom, part).volume(s.max(glam::Vec3::splat(shape::MIN_PART_SIZE))),
        None => 0.0,
    }
}

/// Script requests physics carries out at its next step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    FireRocket(InstanceId),
    AbortRocket(InstanceId),
}

const DEAD_ROOT_MASS: f32 = 10.0;

/// Which unanchored assemblies a world simulates (network ownership). An
/// assembly belongs to an instance when one of its parts is that instance
/// or inside it: a character's model, or a part a script set the owner of.
/// The instances are sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Authority {
    /// Every one but those of these instances, which clients simulate and
    /// send (a server).
    Except(Vec<InstanceId>),
    /// Only those of these instances (a client: its own character, and
    /// what it was made the owner of). With none, the world never steps
    /// and only answers queries.
    Only(Vec<InstanceId>),
    Client(Vec<InstanceId>),
}

impl Default for Authority {
    fn default() -> Self {
        Self::Except(Vec::new())
    }
}

impl Authority {
    /// Whether this world simulates the assembly holding `parts`.
    fn simulates(&self, dom: &Dom, parts: impl IntoIterator<Item = InstanceId>) -> bool {
        match self {
            Self::Except(models) => !in_models(dom, models, parts),
            Self::Only(models) => in_models(dom, models, parts),
            Self::Client(models) => {
                let mut all_local = true;
                let mut owned = false;
                for part in parts {
                    all_local &= dom
                        .get(part)
                        .is_some_and(|instance| !instance.is_replicated());
                    owned |= in_models(dom, models, [part]);
                }
                owned || all_local
            }
        }
    }
}

fn in_models(
    dom: &Dom,
    models: &[InstanceId],
    parts: impl IntoIterator<Item = InstanceId>,
) -> bool {
    if models.is_empty() {
        return false;
    }
    parts.into_iter().any(|part| {
        let mut cur = Some(part);
        while let Some(c) = cur {
            if models.binary_search(&c).is_ok() {
                return true;
            }
            cur = dom.parent(c);
        }
        false
    })
}

pub struct Physics {
    world: PhysicsWorld,
    dead_roots: FxHashMap<InstanceId, glam::Vec3>,
    props: Option<Props>,
    pub(crate) bodies: FxHashMap<RigidBodyHandle, Body>,
    /// Bodies with motors inside, so stepping motors needn't visit every
    /// body (a place with 79k bodies spent milliseconds a frame finding its
    /// two).
    motored: FxHashSet<RigidBodyHandle>,
    wheels: FxHashMap<InstanceId, InstanceId>,
    leans: FxHashMap<InstanceId, contacts::Lean>,
    /// Unanchored bodies this world simulates, and those another machine
    /// does, so a step knows whether anything can move without visiting
    /// every body.
    moving: [usize; 2],
    parts: FxHashMap<InstanceId, Home>,
    /// Anchored parts on their own, with no joints and no velocity: most
    /// of a large place. Their colliders have no body at all, Rapier's
    /// (and PhysX's and Jolt's) static geometry: every body costs time each
    /// step, moving or not (84k fixed bodies took 1.4 ms a 240 Hz step),
    /// and every collider on a body is read again whenever one on it moves
    /// (267k colliders on one shared body made a script turning one
    /// anchored part cost 88 ms a step).
    statics: FxHashMap<InstanceId, Static>,
    /// An empty fixed body at the origin, which constraints and movers
    /// holding a static part are attached to, at the part's place.
    shared: RigidBodyHandle,
    /// Joints in the world and the parts they joined, so a changed joint's
    /// former parts are rebuilt too.
    joints: FxHashMap<InstanceId, [InstanceId; 2]>,
    hinges: FxHashMap<InstanceId, ImpulseJointHandle>,
    held_poses: Vec<InstanceId>,
    /// Journal position up to which changes have been applied.
    cursor: u64,
    unsettled: sync::settle::Unsettled,
    built: bool,
    pub(crate) fallen_height: f32,
    /// The last step's length, for advancing motors.
    last_dt: f64,
    /// Frames and seconds in the window [`Physics::real_physics_fps`]
    /// averages, and that average itself (the 60 Hz default before one).
    fps_window: (u32, f64),
    real_physics_fps: f64,
    /// Time carried over to the next step, less than one.
    pending: f64,
    /// The moving bodies' poses before the last step, which drawing
    /// interpolates from.
    before_last_step: FxHashMap<RigidBodyHandle, Pose>,
    /// The bodies awake when the last frame's steps began: those asleep
    /// after them are written once more, sleep having zeroed their
    /// velocities.
    awake: Vec<RigidBodyHandle>,
    /// The awake bodies' velocities before the step under way (linear,
    /// angular), to tell how fast each accelerates.
    before_step: Vec<(RigidBodyHandle, glam::Vec3, glam::Vec3)>,
    /// The awake bodies' velocities (linear, angular) as running means
    /// over [`assembly::bodies::SLEEP_ACCELERATION_OVER`], which their
    /// acceleration is told against. A body has none until its first step
    /// awake, and loses it when a script sets its velocity.
    steady: FxHashMap<RigidBodyHandle, (glam::Vec3, glam::Vec3)>,
    kicks: FxHashMap<InstanceId, assembly::moves::Kick>,
    quarantined: Vec<(step::Quarantined, Option<InstanceId>)>,
    lost: Vec<InstanceId>,
    /// Bodies gravity alone moved over the last step, about to land if
    /// they land at all: only these pay for [`contacts::Mixer`].
    flying: FxHashSet<RigidBodyHandle>,
    /// Bodies that stopped flying over the last step. They keep
    /// [`contacts::Mixer`] one step more, so the contacts Rapier goes on
    /// reusing once it's off are ones it made without the falling body's
    /// changes.
    landed: Vec<RigidBodyHandle>,
    /// Bodies moving across the ground, which [`contacts::Mixer`] keeps
    /// from catching on the side of the next floor.
    sliding: FxHashMap<RigidBodyHandle, step::Slide>,
    placed_at: FxHashMap<RigidBodyHandle, rapier3d::math::Pose>,
    rehung: FxHashSet<RigidBodyHandle>,
    bounced: contacts::Bounced,
    kicked: Vec<(RigidBodyHandle, rapier3d::math::Vector)>,
    /// Which part each collider belongs to.
    pub(crate) colliders: FxHashMap<ColliderHandle, InstanceId>,
    groups: CollisionGroups,
    /// Workspace.TouchEventsUseCollisionGroups, or TouchesUseCollisionGroups
    /// at its Default: whether groups that don't collide also don't touch.
    pub(crate) touches_use_groups: bool,
    touch: contacts::Tracker,
    passing: contacts::Passing,
    /// Mover instances seen in the world (some may have left it since).
    mover_ids: FxHashSet<InstanceId>,
    /// Movers acting now, in a stable order so forces add up the same
    /// way every run.
    movers: BTreeMap<InstanceId, Mover>,
    /// Bodies the movers pushed last step.
    forced: Vec<RigidBodyHandle>,
    /// Fired rockets, and whether each is within its target's radius.
    rockets: FxHashMap<InstanceId, bool>,
    held_thrusts: movers::Held,
    arrived: FxHashMap<InstanceId, glam::Vec3>,
    /// Rockets and BodyPositions that reached their target since the last call.
    reached: Vec<InstanceId>,
    constraint_ids: FxHashSet<InstanceId>,
    /// Movers and constraints to re-read at the next sync.
    dirty: FxHashSet<InstanceId>,
    attached: joints::attached::Attached,
    /// The constraints the last syncs re-read, for tests.
    #[cfg(test)]
    reread: Vec<InstanceId>,
    constraints: FxHashMap<InstanceId, BuiltConstraint>,
    stepped: BTreeSet<InstanceId>,
    pivots: BTreeSet<InstanceId>,
    fixed_stepping: bool,
    upright: FxHashSet<RigidBodyHandle>,
    changed_links: FxHashSet<RigidBodyHandle>,
    readings: BTreeMap<InstanceId, Reading>,
    parted: Vec<(InstanceId, Reading)>,
    /// Driven revolute joints: RotateV, RotateP and HingeConstraints.
    drives: FxHashMap<InstanceId, Driven>,
    soft_built: rustc_hash::FxHashSet<InstanceId>,
    /// Bodies added or moved since the last step, whose colliders queries
    /// must put in place first (Rapier does that when it steps).
    stale: FxHashSet<RigidBodyHandle>,
    placed: FxHashSet<RigidBodyHandle>,
    /// The same for [`Static`]s added or moved.
    stale_statics: FxHashSet<InstanceId>,
    /// Every part's `Size` box, for the queries that find parts by it.
    bounds: query::bounds::PartBounds,
    /// The WorldModels queried, each a world of its own.
    world_models: query::world_models::WorldModels,
    authority: Authority,
    ownership: ownership::Ownership,
    /// Parts whose assemblies change hands at the next sync.
    handed_over: Vec<InstanceId>,
    saved: saved::SavedShapes,
    terrain: terrain::Terrain,
    /// Terrain colliders were added since the last query.
    terrain_placed: bool,
    /// Counts changes to what queries see: parts added, removed, moved or
    /// changed, bodies stepped, terrain built.
    generation: u64,
    /// Humanoids seen in Workspace (some may have left it since).
    humanoid_ids: FxHashSet<InstanceId>,
    early_deaths: FxHashSet<InstanceId>,
    /// TrussParts seen in Workspace, which Humanoids climb.
    trusses: FxHashSet<InstanceId>,
    /// The Humanoids this world drives, in id order.
    controllers: BTreeMap<InstanceId, humanoid::Controller>,
    bystanders: Vec<humanoid::Bystander>,
    watched: FxHashMap<InstanceId, humanoid::State>,
    managers: manager::Managers,
    /// Assemblies holding a VehicleSeat with a live Humanoid occupant,
    /// kept awake as Roblox documents (creator-docs sleep system).
    seated_vehicle_seats: FxHashSet<RigidBodyHandle>,
    vehicles: BTreeMap<InstanceId, joints::vehicle::Vehicle>,
    #[cfg(test)]
    wheel_visits: std::cell::Cell<usize>,
    /// The server's assemblies' updates, on a client.
    playback: remote::Playback,
}

impl std::fmt::Debug for Physics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Physics")
            .field("parts", &self.parts.len())
            .field("bodies", &self.bodies.len())
            .field("cursor", &self.cursor)
            .finish_non_exhaustive()
    }
}

const SINK: f32 = 0.051;
const SINKING_TIME: f32 = 1.75e-5;

impl Default for Physics {
    fn default() -> Self {
        Self::new()
    }
}

impl Physics {
    pub fn new() -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -DEFAULT_GRAVITY, 0.0);
        world.integration_parameters.dt = (1.0 / STEP_HZ) as f32;
        world.integration_parameters.friction_model = FrictionModel::Coulomb;
        // No continuous collision: Roblox lets a fast part pass through a
        // thin one, and Rapier's sweeps cost ~19 ms a frame on 60k-part
        // places.
        world.integration_parameters.max_ccd_substeps = 0;
        world.integration_parameters.normalized_max_linear_velocity = f32::MAX;
        world
            .integration_parameters
            .contact_softness
            .natural_frequency = world
            .integration_parameters
            .static_contact_softness
            .natural_frequency;
        world.integration_parameters.contact_sink = Some(ContactSink {
            depth: SINK,
            creep: SINKING_TIME,
            share: 0.25,
        });
        world.integration_parameters.static_contact_sink = Some(ContactSink {
            depth: SINK,
            creep: SINKING_TIME,
            share: 0.06,
        });
        world.integration_parameters.contact_strike = Some(ContactStrike {
            speed: 1.0,
            depth: 3.0 * contacts::SKIN,
            gain: 0.2,
        });
        world
            .narrow_phase
            .set_query_dispatcher(contacts::Rolling::default());
        // At the origin, so a static part's place on it is its CFrame.
        let shared = world.insert_body(RigidBodyBuilder::fixed());
        Self {
            dead_roots: FxHashMap::default(),
            world,
            props: None,
            bodies: FxHashMap::default(),
            motored: FxHashSet::default(),
            wheels: FxHashMap::default(),
            leans: FxHashMap::default(),
            moving: [0; 2],
            parts: FxHashMap::default(),
            statics: FxHashMap::default(),
            shared,
            joints: FxHashMap::default(),
            hinges: FxHashMap::default(),
            held_poses: Vec::new(),
            cursor: 0,
            unsettled: sync::settle::Unsettled::default(),
            built: false,
            fallen_height: DEFAULT_FALLEN_HEIGHT,
            last_dt: 0.0,
            fps_window: (0, 0.0),
            real_physics_fps: 60.0,
            pending: 0.0,
            before_last_step: FxHashMap::default(),
            awake: Vec::new(),
            before_step: Vec::new(),
            steady: FxHashMap::default(),
            kicks: FxHashMap::default(),
            quarantined: Vec::new(),
            lost: Vec::new(),
            flying: FxHashSet::default(),
            landed: Vec::new(),
            sliding: FxHashMap::default(),
            placed_at: FxHashMap::default(),
            rehung: FxHashSet::default(),
            bounced: contacts::Bounced::default(),
            kicked: Vec::new(),
            colliders: FxHashMap::default(),
            groups: CollisionGroups::default(),
            touches_use_groups: false,
            touch: contacts::Tracker::default(),
            passing: contacts::Passing::default(),
            mover_ids: FxHashSet::default(),
            movers: BTreeMap::new(),
            forced: Vec::new(),
            rockets: FxHashMap::default(),
            held_thrusts: movers::Held::default(),
            arrived: FxHashMap::default(),
            reached: Vec::new(),
            constraint_ids: FxHashSet::default(),
            dirty: FxHashSet::default(),
            attached: Default::default(),
            #[cfg(test)]
            reread: Vec::new(),
            generation: 0,
            constraints: FxHashMap::default(),
            stepped: BTreeSet::new(),
            pivots: BTreeSet::new(),
            fixed_stepping: false,
            upright: FxHashSet::default(),
            changed_links: FxHashSet::default(),
            readings: BTreeMap::new(),
            parted: Vec::new(),
            drives: FxHashMap::default(),
            soft_built: rustc_hash::FxHashSet::default(),
            stale: FxHashSet::default(),
            placed: FxHashSet::default(),
            stale_statics: FxHashSet::default(),
            bounds: query::bounds::PartBounds::default(),
            world_models: Default::default(),
            authority: Authority::default(),
            ownership: ownership::Ownership::default(),
            handed_over: Vec::new(),
            saved: saved::SavedShapes::default(),
            terrain: terrain::Terrain::default(),
            terrain_placed: false,
            humanoid_ids: FxHashSet::default(),
            early_deaths: FxHashSet::default(),
            trusses: FxHashSet::default(),
            controllers: BTreeMap::new(),
            bystanders: Vec::new(),
            watched: FxHashMap::default(),
            managers: manager::Managers::default(),
            seated_vehicle_seats: FxHashSet::default(),
            vehicles: BTreeMap::new(),
            #[cfg(test)]
            wheel_visits: Default::default(),
            playback: remote::Playback::default(),
        }
    }

    /// A world that simulates only what `authority` gives it.
    pub fn with_authority(authority: Authority) -> Self {
        Self {
            authority,
            ..Self::new()
        }
    }

    /// Hand assemblies over: those that change hands are rebuilt at the
    /// next sync, simulated here or following the DOM.
    pub fn set_authority(&mut self, dom: &Dom, authority: Authority) {
        if authority == self.authority {
            return;
        }
        self.authority = authority;
        for body in self.bodies.values() {
            let parts = body.asm.members.iter().map(|m| m.part);
            if !body.asm.anchored && self.authority.simulates(dom, parts) == body.remote {
                self.handed_over.push(body.asm.root());
            }
        }
    }

    /// Whether stepping can move anything: an assembly this world
    /// simulates, or (on a server) one a client moves, for its touches.
    fn moves_anything(&self) -> bool {
        let touches_remote = self.serves();
        let [local, remote] = self.moving;
        local > 0 || (touches_remote && remote > 0) || self.playback.any()
    }

    /// Whether this is a server's world: it simulates every assembly but
    /// those clients were handed.
    pub(crate) fn serves(&self) -> bool {
        matches!(self.authority, Authority::Except(_))
    }

    /// Whether this world simulates `part`'s assembly (`false` for an
    /// anchored one or one outside the world).
    pub fn simulates(&self, part: InstanceId) -> bool {
        self.body_of(part)
            .is_some_and(|h| !self.bodies[&h].asm.anchored && !self.bodies[&h].remote)
    }

    /// Whether `part` is this world's to answer for: it simulates the
    /// part's assembly, or would if the assembly weren't anchored (a
    /// character welded to an anchored seat is still its client's).
    pub fn answers_for(&self, dom: &Dom, part: InstanceId) -> bool {
        match self.parts.get(&part) {
            Some(Home::Body(h)) if !self.bodies[h].asm.anchored => !self.bodies[h].remote,
            Some(_) => self.authority.simulates(dom, [part]),
            None => false,
        }
    }

    /// The body of `part`'s assembly; a static part has none.
    pub(crate) fn body_of(&self, part: InstanceId) -> Option<RigidBodyHandle> {
        match self.parts.get(&part)? {
            Home::Body(h) => Some(*h),
            Home::Static => None,
        }
    }

    /// Whether the world has been built from the DOM (by a sync).
    pub fn is_built(&self) -> bool {
        self.built
    }

    pub fn command(&mut self, command: Command) {
        match command {
            Command::FireRocket(id) => {
                self.rockets.insert(id, false);
                self.held_thrusts.remove(&id);
                self.mover_ids.insert(id);
                self.dirty.insert(id);
            }
            Command::AbortRocket(id) => {
                self.rockets.remove(&id);
                self.held_thrusts.remove(&id);
                self.dirty.insert(id);
            }
        }
    }

    /// Rockets and BodyPositions that reached their target since the last call, for their
    /// ReachedTarget events.
    pub fn take_reached(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.reached)
    }

    /// Touched and TouchEnded events since the last call, in order, each
    /// firing first on the part made first, as in Studio (whatever the
    /// order the parts entered Workspace in).
    pub fn take_touches(&mut self, dom: &Dom) -> Vec<contacts::Touch> {
        self.stand_on_floors();
        let mut touches = self.touch.take();
        for t in &mut touches {
            if dom.creation_order(t.other) < dom.creation_order(t.part) {
                std::mem::swap(&mut t.part, &mut t.other);
            }
        }
        touches
    }

    /// A number that changes whenever what queries see may have: compare
    /// it after a [`Physics::sync`] to know whether a query's answer can
    /// be reused.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    /// Simulated (unanchored) assemblies.
    pub fn body_count(&self) -> usize {
        self.moving.iter().sum()
    }

    /// `Workspace:GetNumAwakeParts()`: the parts of unanchored assemblies
    /// this world simulates whose Rapier body is awake, and of those another
    /// machine simulates that one of them touches (Studio 0.751). Approximation:
    /// touching isn't followed from one remote assembly to the next.
    pub fn awake_parts(&self) -> usize {
        self.bodies
            .iter()
            .filter(|(handle, body)| {
                !body.asm.anchored
                    && if body.remote {
                        self.touched_by_awake(body)
                    } else {
                        self.simulated_awake(**handle)
                    }
            })
            .map(|(_, body)| body.asm.members.len())
            .sum()
    }

    fn simulated_awake(&self, handle: RigidBodyHandle) -> bool {
        self.bodies.get(&handle).is_some_and(|b| !b.remote)
            && self
                .world
                .bodies
                .get(handle)
                .is_some_and(|rb| rb.is_dynamic() && !rb.is_sleeping())
    }

    fn touched_by_awake(&self, body: &Body) -> bool {
        (body.colliders.iter().flatten()).any(|&(own, _)| {
            (self.world.narrow_phase.contact_pairs_with(own))
                .filter(|pair| pair.has_any_active_contact())
                .filter_map(|pair| {
                    let other = if pair.collider1 == own {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    self.world.colliders.get(other)?.parent()
                })
                .any(|handle| self.simulated_awake(handle))
        })
    }

    /// `Workspace:GetRealPhysicsFPS()`: frames per second averaged over
    /// frame-length windows of at least a quarter second, 60 until the
    /// first window closes. Approximation: Rook uses the frame delta
    /// passed to [`Physics::step`], so its internal 240 Hz steps aren't
    /// what this reports.
    pub fn real_physics_fps(&self) -> f64 {
        self.real_physics_fps
    }

    /// The parts that move with `part` (its assembly's, `part` included):
    /// physics journals only the root's CFrame when a whole assembly moves
    /// ([`Physics::write_back`]). Empty for a part on its own.
    pub fn moved_with(&self, part: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
        let members = match self.parts.get(&part) {
            Some(Home::Body(h)) => self.bodies[h].asm.members.as_slice(),
            _ => &[],
        };
        members.iter().map(|m| m.part)
    }

    pub fn sleeps(&self, part: InstanceId) -> bool {
        self.body_of(part)
            .and_then(|h| self.world.bodies.get(h))
            .is_some_and(RigidBody::is_sleeping)
    }

    /// The root part of the assembly `part` is simulated in.
    pub fn root_of(&self, part: InstanceId) -> Option<InstanceId> {
        match self.parts.get(&part)? {
            Home::Body(h) => Some(self.bodies[h].asm.root()),
            Home::Static => Some(part),
        }
    }

    /// `BasePart:GetMass()`: volume × density (observed in Studio), a union's
    /// or MeshPart's volume being the one saved with its hulls.
    pub fn part_mass(&self, dom: &Dom, part: InstanceId) -> f32 {
        if let Some(&size) = self.dead_roots.get(&part)
            && dom.vector3_property(part, "Size") == Some(size)
        {
            return DEAD_ROOT_MASS;
        }
        let volume = dom
            .vector3_property(part, "Size")
            .and_then(|size| self.saved.mass(dom, part, size))
            .map_or_else(|| part_volume(dom, part), |m| m.volume);
        volume * materials::of_part(dom, part).density
    }

    pub fn weigh_dead_root(&mut self, dom: &Dom, part: InstanceId) {
        let Some(size) = dom.vector3_property(part, "Size") else {
            return;
        };
        self.dead_roots.insert(part, size);
        if let Some(props) = self.props.take() {
            self.refresh_surface(dom, &props, part);
            self.props = Some(props);
        }
    }

    /// Where `part`'s own center of mass is, in the world.
    pub(crate) fn part_center(&self, dom: &Dom, part: InstanceId, cf: CFrame) -> glam::Vec3 {
        let center = dom
            .vector3_property(part, "Size")
            .and_then(|size| self.saved.mass(dom, part, size))
            .map_or(glam::Vec3::ZERO, |m| m.center);
        cf.point_to_world_space(rook_types::Vector3(center)).0
    }

    pub fn sync_for_step(&mut self, dom: &mut Dom) {
        self.sync(dom);
        let mut posed = FxHashSet::default();
        for j in std::mem::take(&mut self.held_poses) {
            if !self.retune_soft(dom, j)
                && let Some(&[p0, _]) = self.joints.get(&j)
                && let Some(h) = self.body_of(p0)
                && posed.insert(h)
            {
                self.refresh_offsets(dom, h);
            }
        }
    }

    /// Bring the world up to date with the DOM: on the first call, add
    /// every Workspace part and build the terrain each loose one may
    /// touch; after that, apply the journal since last time.
    /// Parts are snapped to where their joints hold them.
    pub fn sync(&mut self, dom: &mut Dom) {
        profiling::scope!("Physics::sync");
        self.note_ownership(dom);
        if self.props.is_none() {
            self.props = Props::resolve(dom);
        }
        let Some(props) = self.props.take() else {
            return;
        };
        rook_types::gauge!(PhysicsParts, self.parts.len());
        let first = !self.built;
        if first && let Some(class) = rook_reflection::database().class_by_name("VehicleSeat") {
            dom.track_class(class.id);
        }
        if first {
            self.handed_over.clear();
            self.build(dom, &props);
        } else {
            self.apply_changes(dom, &props);
        }
        let handed_over = std::mem::take(&mut self.handed_over);
        if !handed_over.is_empty() {
            self.rebuild(dom, &props, handed_over);
        }
        self.refresh_terrain(dom);
        if first {
            // The terrain under the place's loose parts, which their first
            // step would otherwise build all at once.
            self.build_terrain_near_bodies(0.0);
        }
        let dirty = std::mem::take(&mut self.dirty);
        self.refresh_constraints(dom, &dirty);
        self.condition_joint_chains();
        self.refresh_movers(dom, &dirty);
        self.write_active(dom, &props, &dirty);
        self.refresh_seated_vehicle_seats(dom);
        self.refresh_vehicle_seats(dom);
        self.bounds.place_added(dom);
        self.unsettled.clear();
        // Our own snapping writes aren't changes to apply next time.
        self.cursor = dom.journal().end();
        self.props = Some(props);
    }
}

#[cfg(test)]
mod tests;
