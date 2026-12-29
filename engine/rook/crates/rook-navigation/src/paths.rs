use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{IVec2, Vec3};
use rook_dom::{Change, Dom, DomError, InstanceId};
use rook_physics::{Physics, TerrainChunk};
use rook_reflection::{PropertyId, database};
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::geometry::{
    Geometry, NavSnapshot, NavigationRegion, STEP, Support, WorldChange, query_region,
};
use crate::mesh::{self, MeshCache, Pins, Work};
use crate::modifiers::{self, Built, Modifier, Remembered};
use crate::{Action, Agent, JUMP, links, search};

const SUCCESS: u32 = 0;
const NO_PATH: u32 = 5;

#[derive(Debug)]
pub struct Waypoint {
    pub position: Vec3,
    pub action: u32,
    pub label: String,
}

#[derive(Debug)]
pub struct InvalidStart;

#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    near: bool,
    ahead: bool,
    covered: bool,
}

impl Standing {
    fn read(world: &Geometry, point: Vec3, next: Option<Vec3>) -> Self {
        let (near, ahead) = world.occupied_cells(point, next);
        Self {
            near,
            ahead,
            covered: world.covered(point),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

struct Job {
    path: InstanceId,
    search: Option<(Ticket, Vec3, Vec3)>,
    terrain: Vec<TerrainChunk>,
    seen: u64,
    pins: Pins,
    work: Option<Work>,
    again: bool,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Job")
    }
}

#[derive(Debug)]
struct PathState {
    agent: Agent,
    points: Vec<Vec3>,
    supports: Vec<Option<Support>>,
    actions: Vec<Action>,
    labels: Vec<Option<Arc<str>>>,
    blocked: Vec<bool>,
    buried: Vec<bool>,
    at_waypoint: Vec<Standing>,
    revision: u64,
    tracked: bool,
    retained: bool,
    grounded: bool,
    seen: u64,
    computed_at: f64,
}

#[derive(Debug)]
pub struct Transition {
    pub path: InstanceId,
    revision: u64,
    pub name: &'static str,
    pub index: usize,
}

#[derive(Clone, Copy)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn around(points: &[Vec3], start: Vec3, finish: Vec3) -> Self {
        let mut min = start.min(finish);
        let mut max = start.max(finish);
        for &p in points {
            min = min.min(p);
            max = max.max(p);
        }
        Self { min, max }
    }

    fn of_part(dom: &Dom, part: InstanceId) -> Option<Self> {
        let at = dom.cframe_property(part, "CFrame")?;
        let reach = at.box_reach(dom.vector3_property(part, "Size")?);
        Some(Self::around(&[], at.position - reach, at.position + reach))
    }

    fn overlaps(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
            && self.min.z <= other.max.z
            && other.min.z <= self.max.z
    }
}

fn alters_ground(dom: &Dom, change: &Change) -> bool {
    match change {
        Change::Voxels { .. } => true,
        Change::Property { id, property } => match dom.database().property(*property).name {
            "CFrame" | "Size" | "size" | "Shape" | "shape" | "CanCollide" | "Material"
            | "CollisionGroup" => dom.is_a(*id, "BasePart"),
            "CollisionGroupData" | "PassThrough" => true,
            _ => false,
        },
        Change::Reparented { subtree, .. } => subtree
            .iter()
            .any(|&id| dom.is_a(id, "BasePart") || dom.is_a(id, "PathfindingModifier")),
        _ => false,
    }
}

impl PathState {
    fn bounds(&self) -> Option<Bounds> {
        let first = *self.points.first()?;
        Some(Bounds::around(&self.points, first, first))
    }

    fn segments_reached(&self, parts: &[Bounds]) -> Vec<usize> {
        let reach = Vec3::new(self.agent.radius, 0.0, self.agent.radius);
        (0..self.points.len())
            .filter(|&i| {
                let (from, to) = (self.points[i.saturating_sub(1)], self.points[i]);
                let area = Bounds {
                    min: from.min(to) - reach + Vec3::Y * ABOVE_FLOOR,
                    max: from.max(to) + reach + Vec3::Y * self.agent.height,
                };
                parts.iter().any(|&part| area.overlaps(part))
            })
            .collect()
    }

    fn walked_runs(&self) -> Vec<Range<usize>> {
        let mut starts = vec![0];
        starts.extend(
            (1..self.points.len())
                .filter(|&i| matches!(self.actions.get(i), Some(Action::Custom(_)))),
        );
        let ends = starts[1..].iter().copied().chain([self.points.len()]);
        starts
            .iter()
            .copied()
            .zip(ends)
            .map(|(a, b)| a..b)
            .collect()
    }

    // Inference: an obstruction between two waypoints belongs to the
    // destination of that segment. Publish transitions in waypoint order.
    fn refresh(
        &mut self,
        id: InstanceId,
        dom: &mut Dom,
        physics: &mut Physics,
        openings: &[Modifier],
        reshaped: bool,
        events: &mut Vec<Transition>,
    ) {
        if self.points.is_empty() {
            return;
        }
        let occluder = Agent {
            radius: 0.0,
            radius_explicit: false,
            height: self.agent.height,
            can_jump: true,
            waypoint_spacing: self.agent.waypoint_spacing,
            costs: BTreeMap::new(),
        };
        for run in self.walked_runs() {
            let (first, end) = (run.start, run.end);
            let world = Geometry::read(
                dom,
                physics,
                &self.points[run.clone()],
                &occluder,
                STEP,
                openings,
            )
            .with_occlusion_coverage(self.agent.radius);
            for i in run {
                let from = self.points[i.saturating_sub(1).max(first)];
                let next = self.points[..end].get(i + 1).copied();
                let mut standing = Standing::read(&world, self.points[i], next);
                if !reshaped {
                    standing.near |= self.at_waypoint[i].near;
                    standing.ahead |= self.at_waypoint[i].ahead;
                    standing.covered |= self.at_waypoint[i].covered;
                }
                self.at_waypoint[i] = standing;
                let blocked = !world.clear(from, self.points[i]);
                if blocked != self.blocked[i] && (blocked || reshaped) {
                    self.blocked[i] = blocked;
                    if self.buried[i] {
                        continue;
                    }
                    events.push(Transition {
                        path: id,
                        revision: self.revision,
                        name: if blocked { "Blocked" } else { "Unblocked" },
                        index: i + 1,
                    });
                }
            }
        }
    }

    fn occluded(&self) -> Vec<bool> {
        let buried = self.buried.iter();
        (self.blocked.iter().zip(buried))
            .map(|(&blocked, &buried)| blocked || buried)
            .collect()
    }

    fn ground_span(&self) -> Option<(Vec3, Vec3)> {
        let low = self.points.iter().copied().reduce(Vec3::min)?;
        let high = self.points.iter().copied().reduce(Vec3::max)?;
        let span = Vec3::splat(REACH_AROUND);
        Some((low - span, high + span))
    }

    fn ground_blocked(&self, dom: &Dom, terrain: &[TerrainChunk], cache: &MeshCache) -> Vec<bool> {
        let Some((min, max)) = self.ground_span() else {
            return Vec::new();
        };
        let region = NavigationRegion { min, max };
        let moved = FxHashSet::default();
        let snapshot = NavSnapshot::capture_region(dom, region, &moved, Vec::new(), &[]);
        mesh::ground_blocked(
            cache,
            &snapshot,
            terrain,
            &self.points,
            &self.actions,
            &self.agent,
        )
    }

    fn refresh_contact(&mut self, dom: &mut Dom, physics: &mut Physics, openings: &[Modifier]) {
        if self.points.is_empty() || self.retained {
            return;
        }
        let occluder = Agent {
            radius: 0.0,
            height: self.agent.height,
            ..Agent::default()
        };
        for run in self.walked_runs() {
            let (first, end) = (run.start, run.end);
            let world = Geometry::read(
                dom,
                physics,
                &self.points[run.clone()],
                &occluder,
                STEP,
                openings,
            )
            .with_occlusion_coverage(self.agent.radius);
            for i in run {
                let from = self.points[i.saturating_sub(1).max(first)];
                let next = self.points[..end].get(i + 1).copied();
                self.at_waypoint[i] = Standing::read(&world, self.points[i], next);
                self.blocked[i] = world.initial_contact(from, self.points[i]);
            }
        }
        self.tracked = self.blocked.contains(&true);
    }
}

const REFRESH_THRESHOLD: f32 = 0.2;
const CONTACT_DELAY: f64 = 0.25;
const INSERTION_AGE: f64 = 0.3;
const ABOVE_FLOOR: f32 = 0.05;
const BUDGET: Duration = Duration::from_millis(4);
const REACH_AROUND: f32 = 128.0;

#[derive(Debug)]
struct CachedWorld {
    region: NavigationRegion,
    snapshot: NavSnapshot,
}

#[derive(Debug, Default)]
struct WorldCache {
    cached: Option<CachedWorld>,
}

impl WorldCache {
    fn forget(&mut self, id: InstanceId) {
        if let Some(cached) = &mut self.cached {
            cached.snapshot.remove(id);
        }
    }

    fn snapshot(
        &mut self,
        dom: &Dom,
        moved: &FxHashSet<InstanceId>,
        start: Vec3,
        finish: Vec3,
        agent: &Agent,
        kept: &[(InstanceId, Built)],
    ) -> &NavSnapshot {
        let links = links::capture(dom);
        let region = query_region(dom, start, finish, agent, &links);
        let mut current = NavSnapshot::capture_region(dom, region, moved, links, kept);
        match self.cached.take() {
            None => {
                self.cached = Some(CachedWorld {
                    region,
                    snapshot: current,
                });
            }
            Some(cached) => {
                let Some(overlap) = cached.region.intersection(region) else {
                    self.cached = Some(CachedWorld {
                        region,
                        snapshot: current,
                    });
                    return self
                        .cached
                        .as_ref()
                        .map(|cached| &cached.snapshot)
                        .expect("navigation snapshot");
                };
                let rebuild = match current.since_region(&cached.snapshot, overlap) {
                    WorldChange::Structural | WorldChange::FirstMove => true,
                    WorldChange::Translation(distance) => distance >= REFRESH_THRESHOLD,
                };
                if rebuild {
                    current.settle(&cached.snapshot, REFRESH_THRESHOLD);
                    self.cached = Some(CachedWorld {
                        region,
                        snapshot: current,
                    });
                } else {
                    let snapshot =
                        NavSnapshot::merge_region(&cached.snapshot, &current, region, overlap);
                    self.cached = Some(CachedWorld { region, snapshot });
                }
            }
        }
        self.cached
            .as_ref()
            .map(|cached| &cached.snapshot)
            .expect("navigation snapshot")
    }
}

#[derive(Debug, Default)]
pub struct Navigation {
    paths: FxHashMap<InstanceId, PathState>,
    used: bool,
    checked: u64,
    dirty: bool,
    reshaped: bool,
    dug: bool,
    altered: u64,
    opened: bool,
    contact_at: Option<f64>,
    world: WorldCache,
    mesh: MeshCache,
    moved: FxHashSet<InstanceId>,
    joined: FxHashSet<InstanceId>,
    shifted: FxHashSet<InstanceId>,
    inserted: FxHashSet<InstanceId>,
    now: f64,
    tallest: f32,
    remembered: Remembered,
    queue: VecDeque<Job>,
    finished: Vec<Ticket>,
    tickets: u64,
}

impl Navigation {
    fn insert(&mut self, path: InstanceId, agent: Agent) {
        self.used = true;
        self.paths.insert(
            path,
            PathState {
                agent,
                points: Vec::new(),
                supports: Vec::new(),
                actions: Vec::new(),
                labels: Vec::new(),
                blocked: Vec::new(),
                buried: Vec::new(),
                at_waypoint: Vec::new(),
                revision: 0,
                tracked: false,
                retained: false,
                grounded: false,
                seen: 0,
                computed_at: self.now,
            },
        );
    }

    pub fn ids(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.paths.keys().copied()
    }

    pub fn forget(&mut self, path: InstanceId) {
        self.moved.remove(&path);
        self.shifted.remove(&path);
        self.inserted.remove(&path);
        self.paths.remove(&path);
    }

    fn admit_joined(&mut self) {
        for id in self.joined.drain() {
            self.moved.remove(&id);
            self.world.forget(id);
        }
    }

    // Also called at trim so changes after the last task step survive it.
    pub fn note_changes(&mut self, dom: &Dom) {
        let end = dom.journal().end();
        let watching = !self.queue.is_empty() || self.paths.values().any(|path| path.grounded);
        for change in dom.journal().since(self.checked) {
            if watching && alters_ground(dom, change) {
                self.altered += 1;
            }
            match change {
                Change::Voxels { .. } => self.dug = true,
                Change::Property { id, property } if *property == cframe_prop() => {
                    self.moved.insert(*id);
                    self.shifted.insert(*id);
                }
                Change::Reparented { subtree, .. } => {
                    for id in subtree {
                        self.moved.remove(id);
                        self.shifted.remove(id);
                        self.inserted.insert(*id);
                        self.joined.insert(*id);
                    }
                }
                _ => {}
            }
        }
        if self.used && !self.reshaped && self.checked < end {
            let changes = dom.journal().since(self.checked);
            let arrived: FxHashSet<InstanceId> = changes
                .iter()
                .filter_map(|change| match change {
                    Change::Reparented { subtree, .. } => Some(subtree.iter().copied()),
                    _ => None,
                })
                .flatten()
                .collect();
            for change in changes {
                let reshaped = match change {
                    Change::Property { id, property } => {
                        match dom.database().property(*property).name {
                            "CFrame" | "Size" | "size" | "Shape" | "shape" | "CanCollide"
                            | "Material" | "CollisionGroup" => dom.is_a(*id, "BasePart"),
                            "CollisionGroupData" => true,
                            "PassThrough"
                                if dom.is_a(*id, "PathfindingModifier")
                                    && !arrived.contains(id) =>
                            {
                                self.shifted.extend(dom.parent(*id));
                                true
                            }
                            _ => false,
                        }
                    }
                    Change::Reparented { subtree, .. } => {
                        let part = subtree.iter().any(|&id| dom.is_a(id, "BasePart"));
                        if !part
                            && subtree
                                .iter()
                                .any(|&id| dom.is_a(id, "PathfindingModifier"))
                        {
                            (self.dirty, self.opened) = (true, true);
                        }
                        part
                    }
                    Change::Voxels { .. } => self.paths.values().any(|path| path.grounded),
                    _ => false,
                };
                if reshaped {
                    (self.reshaped, self.opened) = (true, false);
                }
            }
            self.dirty |= self.reshaped;
        }
        if self.remembered.any() && self.checked < end {
            let tiles = self.rebuilt_tiles(dom);
            self.remembered.rebuild(dom, &tiles);
        }
        self.checked = end;
    }

    fn rebuilt_tiles(&self, dom: &Dom) -> Vec<(IVec2, IVec2)> {
        let mut changed = FxHashSet::default();
        for change in dom.journal().since(self.checked) {
            match change {
                Change::Property { id, property } => {
                    match dom.database().property(*property).name {
                        "CFrame" | "Size" | "size" | "Shape" | "shape" | "CanCollide"
                        | "Material" | "CollisionGroup" => {
                            changed.insert(*id);
                        }
                        "PassThrough" => changed.extend(dom.parent(*id)),
                        _ => {}
                    }
                }
                Change::Reparented { subtree, .. } => changed.extend(subtree.iter().copied()),
                _ => {}
            }
        }
        let cached = self.world.cached.as_ref().map(|cached| &cached.snapshot);
        changed
            .into_iter()
            .filter(|&id| dom.is_destroyed(id) || dom.is_a(id, "BasePart"))
            .flat_map(|id| {
                let was = cached
                    .and_then(|snapshot| snapshot.bounds_of(id))
                    .map(|(lo, hi)| modifiers::tiles(lo, hi));
                [modifiers::columns(dom, id), was]
            })
            .flatten()
            .collect()
    }

    pub fn create(&mut self, dom: &mut Dom, agent: Agent) -> Result<InstanceId, DomError> {
        let id = dom.create_by_name("Path")?;
        dom.set_property(id, status_prop(), Value::Enum(NO_PATH))?;
        modifiers::track(dom);
        links::track(dom);
        self.insert(id, agent);
        Ok(id)
    }

    pub fn contacts_pending(&self) -> bool {
        self.contact_at.is_some()
    }

    pub fn is_current(&self, dom: &Dom, event: &Transition) -> bool {
        self.paths
            .get(&event.path)
            .is_some_and(|path| path.revision == event.revision)
            && !dom.is_destroyed(event.path)
    }

    pub fn step(
        &mut self,
        dom: &mut Dom,
        physics: &mut Physics,
        now: f64,
        observed: impl Fn(InstanceId) -> bool,
    ) -> Vec<Transition> {
        let mut events = Vec::new();
        self.now = now;
        self.note_changes(dom);
        self.admit_joined();
        let anchored = |id: InstanceId| {
            (dom.bool_property(id, "Anchored") == Some(true))
                .then(|| Bounds::of_part(dom, id))
                .flatten()
        };
        let mut arrivals: Vec<Bounds> = self.shifted.drain().filter_map(anchored).collect();
        let shifted = arrivals.len();
        arrivals.extend(self.inserted.drain().filter_map(anchored));
        let reshaped = std::mem::take(&mut self.reshaped);
        let dug = std::mem::take(&mut self.dug);
        if std::mem::take(&mut self.dirty) {
            let openings = modifiers::openings(dom, &self.remembered.kept(dom));
            let mut checks = Vec::new();
            for (&id, state) in &mut self.paths {
                if state.retained || dom.is_destroyed(id) || !observed(id) {
                    continue;
                }
                let settled = now - state.computed_at >= INSERTION_AGE;
                let arrivals = &arrivals[..if settled { arrivals.len() } else { shifted }];
                if state.grounded {
                    if state.tracked || dug || !state.segments_reached(arrivals).is_empty() {
                        checks.push(id);
                    }
                    continue;
                }
                if state.tracked {
                    state.refresh(id, dom, physics, &openings, reshaped, &mut events);
                    continue;
                }
                let reached = state.segments_reached(arrivals);
                if reached.is_empty() {
                    continue;
                }
                state.refresh_contact(dom, physics, &openings);
                let revision = state.revision;
                let blocked = reached
                    .into_iter()
                    .filter(|&i| state.blocked[i] && !state.buried[i]);
                events.extend(blocked.map(|i| Transition {
                    path: id,
                    revision,
                    name: "Blocked",
                    index: i + 1,
                }));
            }
            self.contact_at.get_or_insert(now + CONTACT_DELAY);
            for id in checks {
                self.check(id, dom, physics);
            }
        }
        if dug {
            let over_terrain: Vec<InstanceId> = (self.paths.iter())
                .filter(|&(&id, state)| {
                    !state.grounded && !state.retained && !dom.is_destroyed(id) && observed(id)
                })
                .map(|(&id, _)| id)
                .collect();
            for id in over_terrain {
                self.check(id, dom, physics);
            }
        }
        if self.contact_at.is_some_and(|at| now >= at) {
            self.settle_contacts(dom, physics, &observed);
        }
        events.sort_unstable_by_key(|event| (event.path, event.index));
        events
    }

    fn settle_contacts(
        &mut self,
        dom: &mut Dom,
        physics: &mut Physics,
        observed: &impl Fn(InstanceId) -> bool,
    ) {
        if self.contact_at.take().is_none() {
            return;
        }
        let openings = modifiers::openings(dom, &self.remembered.kept(dom));
        let mut checks = Vec::new();
        for (&id, state) in &mut self.paths {
            if !state.tracked && !dom.is_destroyed(id) && observed(id) {
                if state.grounded {
                    checks.push(id);
                    continue;
                }
                state.refresh_contact(dom, physics, &openings);
            }
        }
        for id in checks {
            self.check(id, dom, physics);
        }
    }

    pub fn compute(
        &mut self,
        id: InstanceId,
        start: Vec3,
        finish: Vec3,
        dom: &mut Dom,
        physics: &mut Physics,
        observed: impl Fn(InstanceId) -> bool,
    ) -> Result<(Vec<Transition>, Option<Ticket>), DomError> {
        let mut events = Vec::new();
        self.settle_contacts(dom, physics, &observed);
        self.note_changes(dom);
        self.admit_joined();
        let dropped = &mut self.finished;
        self.queue.retain(|job| {
            let replaced = job.path == id;
            dropped.extend(job.search.filter(|_| replaced).map(|(ticket, ..)| ticket));
            !replaced
        });
        let span = Vec3::new(REACH_AROUND, REACH_AROUND, REACH_AROUND);
        let terrain =
            physics.terrain_chunks(dom, start.min(finish) - span, start.max(finish) + span);
        self.tickets += 1;
        let ticket = Ticket(self.tickets);
        let mut job = Job {
            path: id,
            search: Some((ticket, start, finish)),
            terrain,
            seen: self.altered,
            pins: Pins::default(),
            work: None,
            again: false,
        };
        job.work = self.answer(&mut job, dom, physics, &observed, &mut events)?;
        let ticket = job.work.is_some().then(|| {
            let checks = self.queue.iter().position(|job| job.search.is_none());
            self.queue.insert(checks.unwrap_or(self.queue.len()), job);
            ticket
        });
        Ok((events, ticket))
    }

    fn answer(
        &mut self,
        job: &mut Job,
        dom: &mut Dom,
        physics: &mut Physics,
        observed: &impl Fn(InstanceId) -> bool,
        events: &mut Vec<Transition>,
    ) -> Result<Option<Work>, DomError> {
        let Job {
            path: id,
            search: Some((_, start, finish)),
            ..
        } = *job
        else {
            return Ok(None);
        };
        let Job {
            terrain,
            pins,
            seen,
            ..
        } = job;
        let terrain: &[TerrainChunk] = terrain;
        let region;
        let succeeded;
        self.remembered.note(dom);
        let kept = self.remembered.kept(dom);
        let Navigation {
            paths,
            world,
            mesh,
            moved,
            tallest,
            altered,
            now,
            ..
        } = self;
        let snapshot = {
            let Some(state) = paths.get(&id) else {
                return Ok(None);
            };
            world.snapshot(dom, moved, start, finish, &state.agent, &kept)
        };
        let Some(state) = paths.get_mut(&id) else {
            return Ok(None);
        };
        *tallest = tallest.max(state.agent.height);
        let found = mesh.attempt(pins, || {
            let route = search::find_path_snapshot(
                snapshot,
                start,
                finish,
                &state.agent,
                *tallest,
                mesh,
                terrain,
            );
            let ends = [start, finish];
            let points = route.as_ref().map_or(&ends[..], |route| &route.points);
            let ramped = route.is_some() && terrain.is_empty() && mesh::on_ramp(snapshot, points);
            let grounded = mesh::on_ground(mesh, snapshot, terrain, points, true)
                .map(|grounded| grounded || ramped);
            (route, grounded)
        });
        let (route, grounded) = match found {
            Ok(found) => found,
            Err(work) => return Ok(Some(work)),
        };
        {
            state.revision += 1;
            state.retained = false;
            match route {
                Some(route) => {
                    state.labels = route
                        .points
                        .iter()
                        .zip(&route.actions)
                        .map(|(&point, action)| match action {
                            Action::Custom(link) => Some(snapshot.links()[*link].label().clone()),
                            Action::Jump => Some(JUMP.into()),
                            Action::Walk => snapshot.label_at(point, &state.agent).cloned(),
                        })
                        .collect();
                    state.points = route.points;
                    state.supports = route.supports;
                    state.actions = route.actions;
                }
                None => {
                    state.points = Vec::new();
                    state.supports = Vec::new();
                    state.actions = Vec::new();
                    state.labels = Vec::new();
                }
            }
            state.grounded = grounded == Some(true);
            state.seen = *seen;
            state.computed_at = *now;
            state.blocked = vec![false; state.points.len()];
            state.buried = vec![false; state.points.len()];
            state.at_waypoint = vec![Standing::default(); state.points.len()];
            region = Bounds::around(&state.points, start, finish);
            succeeded = !state.points.is_empty();
            let status = if succeeded { SUCCESS } else { NO_PATH };
            dom.set_property(id, status_prop(), Value::Enum(status))?;
        }
        let mut checks = Vec::new();
        let openings = modifiers::openings(dom, &self.remembered.kept(dom));
        for (&other, state) in paths.iter_mut() {
            if other == id || dom.is_destroyed(other) || (state.retained && !succeeded) {
                continue;
            }
            if !state.bounds().is_some_and(|area| region.overlaps(area)) {
                continue;
            }
            if state.grounded {
                if std::mem::replace(&mut state.seen, *altered) != *altered {
                    checks.push(other);
                }
                continue;
            }
            {
                let was_blocked = state.blocked.contains(&true);
                if succeeded {
                    state.retained = false;
                    if observed(other) {
                        state.refresh(other, dom, physics, &openings, !self.opened, events);
                    } else {
                        let mut ignored = Vec::new();
                        state.refresh(other, dom, physics, &openings, !self.opened, &mut ignored);
                    }
                } else {
                    let mut ignored = Vec::new();
                    state.refresh(other, dom, physics, &openings, !self.opened, &mut ignored);
                    if !was_blocked && state.blocked.contains(&true) {
                        state.retained = true;
                    }
                }
                state.tracked |= state.blocked.contains(&true);
            }
        }
        if paths
            .get_mut(&id)
            .is_some_and(|state| !state.points.is_empty() && state.seen != *altered)
        {
            checks.push(id);
        }
        for other in checks {
            if let Some(state) = self.paths.get_mut(&other) {
                state.seen = self.altered;
            }
            self.check(other, dom, physics);
        }
        Ok(None)
    }

    fn check(&mut self, path: InstanceId, dom: &mut Dom, physics: &mut Physics) {
        let mut queued = self.queue.iter_mut();
        if let Some(job) = queued.find(|job| job.path == path && job.search.is_none()) {
            job.again = true;
            return;
        }
        let Some(state) = self.paths.get(&path) else {
            return;
        };
        let Some((low, high)) = state.ground_span() else {
            return;
        };
        let terrain = physics.terrain_chunks(dom, low, high);
        self.queue.push_back(Job {
            path,
            search: None,
            terrain,
            seen: self.altered,
            pins: Pins::default(),
            work: None,
            again: false,
        });
    }

    pub fn advance(
        &mut self,
        dom: &mut Dom,
        physics: &mut Physics,
        observed: impl Fn(InstanceId) -> bool,
    ) -> (Vec<Transition>, Vec<Ticket>) {
        let mut events = Vec::new();
        let started = Instant::now();
        let mut unit = Duration::ZERO;
        while let Some(mut job) = self.queue.pop_front() {
            let spent = !unit.is_zero() && started.elapsed() + unit > BUDGET;
            if spent {
                self.queue.push_front(job);
                break;
            }
            if let Some(work) = &mut job.work {
                let clock = Instant::now();
                let (done, worked) = self.mesh.advance(work, &mut job.pins);
                if worked {
                    unit = clock.elapsed().max(Duration::from_nanos(1));
                }
                if done {
                    job.work = None;
                }
                self.queue.push_front(job);
                if done && worked && started.elapsed() > BUDGET / 4 {
                    break;
                }
                continue;
            }
            job.work = match job.search {
                Some((ticket, ..)) if !dom.is_destroyed(job.path) => {
                    let answer = self.answer(&mut job, dom, physics, &observed, &mut events);
                    let work = answer.unwrap_or(None);
                    if work.is_none() {
                        self.finished.push(ticket);
                    }
                    work
                }
                Some((ticket, ..)) => {
                    self.finished.push(ticket);
                    None
                }
                None => self.checked_ground(&mut job, dom, &observed, &mut events),
            };
            if job.work.is_some() {
                self.queue.push_front(job);
                continue;
            }
            if job.again {
                self.check(job.path, dom, physics);
            }
            if started.elapsed() > BUDGET / 4 {
                break;
            }
        }
        events.sort_unstable_by_key(|event| (event.path, event.index));
        (events, std::mem::take(&mut self.finished))
    }

    fn checked_ground(
        &mut self,
        job: &mut Job,
        dom: &Dom,
        observed: &impl Fn(InstanceId) -> bool,
        events: &mut Vec<Transition>,
    ) -> Option<Work> {
        let Navigation { paths, mesh, .. } = self;
        let state = paths.get_mut(&job.path)?;
        if dom.is_destroyed(job.path) || state.points.is_empty() {
            return None;
        }
        let grounded = state.grounded;
        let found = mesh.attempt(&mut job.pins, || {
            if grounded {
                Some(state.ground_blocked(dom, &job.terrain, mesh))
            } else {
                mesh::cut_by_terrain(mesh, &job.terrain, &state.points, state.agent.height)
            }
        });
        let found = match found {
            Ok(found) => found?,
            Err(work) => return Some(work),
        };
        let was = state.occluded();
        if grounded {
            state.blocked = found;
            state.tracked = state.blocked.contains(&true);
        } else {
            state.buried = found;
        }
        if observed(job.path) {
            for (i, (&was, blocked)) in was.iter().zip(state.occluded()).enumerate() {
                if blocked != was {
                    events.push(Transition {
                        path: job.path,
                        revision: state.revision,
                        name: if blocked { "Blocked" } else { "Unblocked" },
                        index: i + 1,
                    });
                }
            }
        }
        None
    }

    pub fn waypoints(&self, id: InstanceId) -> Vec<Waypoint> {
        self.paths
            .get(&id)
            .map(|s| {
                s.points
                    .iter()
                    .enumerate()
                    .map(|(i, &point)| {
                        let (position, material) =
                            displayed(point, s.supports.get(i).copied().flatten());
                        Waypoint {
                            position,
                            action: s.actions.get(i).copied().unwrap_or(Action::Walk).value(),
                            label: (s.labels.get(i).cloned().flatten())
                                .map_or(material, |label| label.to_string()),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn first_blocked(&self, id: InstanceId, start: f64) -> Result<Option<usize>, InvalidStart> {
        let Some(state) = self.paths.get(&id) else {
            return Ok(None);
        };
        if state.points.is_empty() {
            return Ok(None);
        }
        if !start.is_finite() || start < 1.0 || start > state.points.len() as f64 {
            return Err(InvalidStart);
        }
        let from = (start as usize).saturating_sub(1);
        Ok(state
            .occluded()
            .iter()
            .zip(&state.at_waypoint)
            .zip(&state.actions)
            .enumerate()
            .skip(from)
            .find(|&(i, ((&blocked, at), action))| {
                let behind = i == from && i > 0;
                if behind {
                    return at.covered;
                }
                let left = i > from && state.at_waypoint[i - 1].ahead;
                blocked
                    || at.near
                    || left
                    || (matches!(action, Action::Custom(_)) && i >= start as usize)
            })
            .map(|(i, _)| i + 1))
    }
}

fn cframe_prop() -> PropertyId {
    static PROP: std::sync::LazyLock<PropertyId> = std::sync::LazyLock::new(|| {
        let part = database()
            .class_by_name("BasePart")
            .expect("BasePart class")
            .id;
        database()
            .find_canonical_property(part, "CFrame")
            .expect("BasePart.CFrame")
            .id
    });
    *PROP
}

fn status_prop() -> PropertyId {
    static PROP: std::sync::LazyLock<PropertyId> = std::sync::LazyLock::new(|| {
        let path = database().class_by_name("Path").expect("Path class").id;
        database()
            .find_canonical_property(path, "Status")
            .expect("Path.Status")
            .id
    });
    *PROP
}

fn displayed(point: Vec3, support: Option<Support>) -> (Vec3, String) {
    match support {
        Some(support) => (
            Vec3::new(
                point.x,
                support.shaped.unwrap_or(support.top.ceil()),
                point.z,
            ),
            support.material.to_owned(),
        ),
        None => (point, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Agent, Navigation};
    use glam::Vec3;
    use rook_dom::{Dom, InstanceId};
    use rook_physics::Physics;
    use rook_reflection::database;
    use rook_types::{CFrame, Value, Vector3};

    fn part(dom: &mut Dom, center: Vec3, size: Vec3) -> InstanceId {
        let id = dom.create_by_name("Part").unwrap();
        for (name, value) in [
            ("CFrame", Value::CFrame(CFrame::from_position(center))),
            ("Size", Value::Vector3(Vector3(size))),
            ("Anchored", Value::Bool(true)),
        ] {
            dom.set_property_by_name(id, name, value).unwrap();
        }
        let workspace = dom.get_service("Workspace").unwrap();
        dom.set_parent(id, Some(workspace)).unwrap();
        id
    }

    #[test]
    fn a_wall_moved_onto_a_path_blocks_it_at_the_next_step() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        let mut dom = Dom::new();
        part(
            &mut dom,
            base + Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(60.0, 1.0, 40.0),
        );
        let mut navigation = Navigation::default();
        let agent = Agent {
            waypoint_spacing: 4.0,
            ..Agent::default()
        };
        let path = navigation.create(&mut dom, agent).unwrap();
        let (start, finish) = (
            base + Vec3::new(-20.0, 0.0, 0.0),
            base + Vec3::new(20.0, 0.0, 0.0),
        );
        let mut physics = Physics::new();
        navigation
            .compute(path, start, finish, &mut dom, &mut physics, |_| true)
            .unwrap();
        let wall = part(
            &mut dom,
            base + Vec3::new(40.0, 3.0, 30.0),
            Vec3::new(2.0, 6.0, 10.0),
        );
        let mut blocked = |dom: &mut Dom, now| {
            (navigation.step(dom, &mut physics, now, |_| true).iter())
                .map(|event| (event.name, event.index))
                .collect::<Vec<_>>()
        };
        assert_eq!(blocked(&mut dom, 1.0), []);
        let moved = Value::CFrame(CFrame::from_position(base + Vec3::new(2.0, 3.0, 0.0)));
        dom.set_property_by_name(wall, "CFrame", moved).unwrap();
        assert_eq!(blocked(&mut dom, 2.0), [("Blocked", 7)]);
    }

    #[test]
    fn a_wall_inserted_on_a_path_blocks_it_only_after_the_path_settles() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        for (age, expected) in [(0.1, vec![]), (0.5, vec![("Blocked", 7)])] {
            let mut dom = Dom::new();
            part(
                &mut dom,
                base + Vec3::new(0.0, -0.5, 0.0),
                Vec3::new(60.0, 1.0, 40.0),
            );
            let mut navigation = Navigation::default();
            let agent = Agent {
                waypoint_spacing: 4.0,
                ..Agent::default()
            };
            let path = navigation.create(&mut dom, agent).unwrap();
            let mut physics = Physics::new();
            navigation.step(&mut dom, &mut physics, 5.0, |_| true);
            let ends = [-20.0, 20.0].map(|x| base + Vec3::X * x);
            navigation
                .compute(path, ends[0], ends[1], &mut dom, &mut physics, |_| true)
                .unwrap();
            part(
                &mut dom,
                base + Vec3::new(2.0, 3.0, 0.0),
                Vec3::new(2.0, 6.0, 10.0),
            );
            let events = navigation.step(&mut dom, &mut physics, 5.0 + age, |_| true);
            let events: Vec<_> = (events.iter())
                .map(|event| (event.name, event.index))
                .collect();
            assert_eq!(events, expected, "{age}");
        }
    }

    #[test]
    fn a_blocked_path_stays_blocked_when_the_wall_on_it_lets_paths_through() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        let mut dom = Dom::new();
        part(
            &mut dom,
            base + Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(60.0, 1.0, 40.0),
        );
        let mut navigation = Navigation::default();
        let path = navigation.create(&mut dom, Agent::default()).unwrap();
        let mut physics = Physics::new();
        let (start, finish) = (
            base + Vec3::new(-20.0, 0.0, 0.0),
            base + Vec3::new(20.0, 0.0, 0.0),
        );
        navigation
            .compute(path, start, finish, &mut dom, &mut physics, |_| true)
            .unwrap();
        let wall = part(
            &mut dom,
            base + Vec3::new(2.0, 3.0, 30.0),
            Vec3::new(2.0, 6.0, 10.0),
        );
        dom.set_property_by_name(wall, "Anchored", Value::Bool(true))
            .unwrap();
        navigation.step(&mut dom, &mut physics, 0.0, |_| true);
        navigation.step(&mut dom, &mut physics, 0.5, |_| true);
        let onto_the_path = CFrame::from_position(base + Vec3::new(1.0, 3.0, 0.0));
        dom.set_property_by_name(wall, "CFrame", Value::CFrame(onto_the_path))
            .unwrap();
        let mut step = |navigation: &mut Navigation, dom: &mut Dom, now| {
            (navigation.step(dom, &mut physics, now, |_| true).iter())
                .map(|event| event.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(step(&mut navigation, &mut dom, 1.0), ["Blocked"]);
        let occluded = navigation.first_blocked(path, 1.0).unwrap();
        let modifier = dom.create_by_name("PathfindingModifier").unwrap();
        dom.set_property_by_name(modifier, "PassThrough", Value::Bool(true))
            .unwrap();
        dom.set_parent(modifier, Some(wall)).unwrap();
        assert_eq!(step(&mut navigation, &mut dom, 2.0), [""; 0]);
        assert_eq!(navigation.first_blocked(path, 1.0).unwrap(), occluded);
        dom.destroy(wall).unwrap();
        assert_eq!(step(&mut navigation, &mut dom, 3.0), ["Unblocked"]);
    }

    #[test]
    fn an_end_on_a_refused_material_moves_to_the_nearest_allowed_surface() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        for (center, width, thickness, start, finish) in [
            (0.0, 8.0, 0.1, (-4.0, 0.0), (4.0, 0.0)),
            (0.0, 8.0, 1.0, (-4.0, 0.0), (4.0, 0.0)),
            (6.0, 8.0, 0.1, (2.0, 0.0), (10.0, 0.0)),
            (-10.0, 28.0, 0.1, (-20.0, 0.0), (4.0, 0.0)),
        ] {
            let mut dom = Dom::new();
            part(
                &mut dom,
                base + Vec3::new(0.0, -0.5, 0.0),
                Vec3::new(60.0, 1.0, 40.0),
            );
            let grass = part(
                &mut dom,
                base + Vec3::new(center, thickness / 2.0, 0.0),
                Vec3::new(width, thickness, 16.0),
            );
            let material = database().enum_by_name("Material").unwrap().id;
            let value = database().enum_info(material).item_value("Grass").unwrap();
            dom.set_property_by_name(grass, "Material", Value::Enum(value))
                .unwrap();
            let mut navigation = Navigation::default();
            let agent = Agent {
                waypoint_spacing: f32::INFINITY,
                costs: [("Plastic".to_owned(), f32::INFINITY)].into(),
                ..Agent::default()
            };
            let path = navigation.create(&mut dom, agent).unwrap();
            let mut physics = Physics::new();
            navigation
                .compute(
                    path,
                    base + Vec3::new(-20.0, 0.0, 0.0),
                    base + Vec3::new(20.0, 0.0, 0.0),
                    &mut dom,
                    &mut physics,
                    |_| true,
                )
                .unwrap();
            let ends: Vec<Vec3> = navigation
                .waypoints(path)
                .iter()
                .map(|waypoint| waypoint.position - base)
                .collect();
            assert_eq!(
                ends,
                [start, finish].map(|(x, z)| Vec3::new(x, 1.0, z)),
                "{center} {width} {thickness}"
            );
        }
    }

    #[test]
    fn an_end_inside_a_refused_patch_moves_to_the_nearest_point_of_its_edge() {
        let base = Vec3::new(-2400.0, 700.0, 4800.0);
        let mut dom = Dom::new();
        part(
            &mut dom,
            base + Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(90.0, 1.0, 60.0),
        );
        let material = database().enum_by_name("Material").unwrap().id;
        let grass = database().enum_info(material).item_value("Grass").unwrap();
        for (x, z, height) in [(-20.0, 0.0, 0.1), (20.0, 0.0, 0.1), (-20.0, 40.0, 1.5)] {
            if z != 0.0 {
                part(
                    &mut dom,
                    base + Vec3::new(0.0, -0.5, z),
                    Vec3::new(90.0, 1.0, 30.0),
                );
            }
            let patch = part(
                &mut dom,
                base + Vec3::new(x, height / 2.0, z),
                Vec3::new(16.0, height, 24.0),
            );
            dom.set_property_by_name(patch, "Material", Value::Enum(grass))
                .unwrap();
        }
        let mut navigation = Navigation::default();
        let mut physics = Physics::new();
        for (radius, start, finish, expected) in [
            (1.0, (-20.0, 0.0), (0.0, 0.0), [Some((-28.0, 0.0)), None]),
            (4.0, (-20.0, 0.0), (0.0, 0.0), [Some((-28.0, 0.0)), None]),
            (2.0, (-13.0, 0.0), (0.0, 0.0), [Some((-12.0, 0.0)), None]),
            (2.0, (-20.0, 8.0), (0.0, 0.0), [Some((-20.0, 12.0)), None]),
            (2.0, (-27.0, 11.0), (0.0, 0.0), [Some((-28.0, 11.0)), None]),
            (2.0, (0.0, 0.0), (20.0, 0.0), [None, Some((12.0, 0.0))]),
            (
                2.0,
                (-20.0, 10.0),
                (20.0, 10.0),
                [Some((-20.0, 12.0)), Some((20.0, 12.0))],
            ),
            (2.0, (-20.0, 40.0), (0.0, 40.0), [Some((-28.0, 40.0)), None]),
        ] {
            let agent = Agent {
                radius,
                waypoint_spacing: f32::INFINITY,
                costs: [("Grass".to_owned(), f32::INFINITY)].into(),
                ..Agent::default()
            };
            let path = navigation.create(&mut dom, agent).unwrap();
            let at = |(x, z): (f32, f32)| base + Vec3::new(x, 0.0, z);
            navigation
                .compute(path, at(start), at(finish), &mut dom, &mut physics, |_| {
                    true
                })
                .unwrap();
            let points = navigation.waypoints(path);
            let ends = [points.first(), points.last()];
            for (end, expected) in ends.into_iter().zip(expected) {
                let Some((x, z)) = expected else {
                    continue;
                };
                let point = end.map(|waypoint| waypoint.position - base);
                assert!(
                    point.is_some_and(|point| point.distance(Vec3::new(
                        x,
                        if z < 30.0 { 1.0 } else { 0.0 },
                        z
                    )) < 0.05),
                    "{radius} {start:?} {finish:?} {point:?}"
                );
            }
        }
    }

    #[test]
    fn a_pass_through_volume_is_cut_out_of_any_part_reaching_over_its_bottom() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        for (bottom, crosses) in [(-1.0, true), (-3.0, false)] {
            let mut dom = Dom::new();
            part(
                &mut dom,
                base + Vec3::new(0.0, -3.0, 0.0),
                Vec3::new(80.0, 6.0, 24.0),
            );
            let zone = part(
                &mut dom,
                base + Vec3::new(0.0, (20.0 + bottom) / 2.0, 0.0),
                Vec3::new(12.0, 20.0 - bottom, 26.0),
            );
            dom.set_property_by_name(zone, "CanCollide", Value::Bool(false))
                .unwrap();
            let modifier = dom.create_by_name("PathfindingModifier").unwrap();
            dom.set_property_by_name(modifier, "PassThrough", Value::Bool(true))
                .unwrap();
            dom.set_parent(modifier, Some(zone)).unwrap();
            let mut navigation = Navigation::default();
            let agent = Agent {
                can_jump: false,
                ..Agent::default()
            };
            let path = navigation.create(&mut dom, agent).unwrap();
            let mut physics = Physics::new();
            navigation
                .compute(
                    path,
                    base + Vec3::new(-25.0, 0.0, 0.5),
                    base + Vec3::new(25.0, 0.0, 0.5),
                    &mut dom,
                    &mut physics,
                    |_| true,
                )
                .unwrap();
            assert_eq!(!navigation.waypoints(path).is_empty(), crosses, "{bottom}");
        }
    }

    #[test]
    fn a_pass_through_volume_opens_a_wall_down_to_a_sill_of_under_two_studs() {
        let base = Vec3::new(-6000.0, 800.0, -2000.0);
        for (gap, width, crosses) in [
            (0.5, 20.0, true),
            (1.0, 20.0, true),
            (1.5, 20.0, true),
            (2.0, 20.0, false),
            (0.5, 26.0, true),
            (1.0, 26.0, true),
            (1.5, 26.0, true),
            (2.0, 26.0, false),
        ] {
            let mut dom = Dom::new();
            part(
                &mut dom,
                base + Vec3::new(0.0, -1.0, 0.0),
                Vec3::new(80.0, 2.0, 24.0),
            );
            part(
                &mut dom,
                base + Vec3::new(0.0, 9.0, 0.0),
                Vec3::new(2.0, 20.0, 24.0),
            );
            let zone = part(
                &mut dom,
                base + Vec3::new(0.0, (gap + 19.0) / 2.0, 0.0),
                Vec3::new(2.0, 19.0 - gap, width),
            );
            dom.set_property_by_name(zone, "CanCollide", Value::Bool(false))
                .unwrap();
            let modifier = dom.create_by_name("PathfindingModifier").unwrap();
            dom.set_property_by_name(modifier, "PassThrough", Value::Bool(true))
                .unwrap();
            dom.set_parent(modifier, Some(zone)).unwrap();
            let mut navigation = Navigation::default();
            let agent = Agent {
                can_jump: false,
                ..Agent::default()
            };
            let path = navigation.create(&mut dom, agent).unwrap();
            let mut physics = Physics::new();
            navigation
                .compute(
                    path,
                    base + Vec3::new(-25.0, 0.0, 0.5),
                    base + Vec3::new(25.0, 0.0, 0.5),
                    &mut dom,
                    &mut physics,
                    |_| true,
                )
                .unwrap();
            let over = (navigation.waypoints(path).iter())
                .filter(|waypoint| (waypoint.position.x - base.x).abs() < 2.0)
                .map(|waypoint| waypoint.position.y - base.y)
                .reduce(f32::max);
            assert_eq!(over, crosses.then_some(gap.floor()), "{gap} {width}");
        }
    }
}
