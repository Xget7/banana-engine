mod material;
mod plateau;
mod relief;

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use glam::{DVec2, IVec2, Vec2, Vec3, Vec3Swizzles};
use rook_physics::{TerrainChunk, TerrainTriangle};
use rook_types::PartShape;
use rustc_hash::{FxHashMap, FxHashSet};

use super::cache::MeshCache;
use super::corridor::{self, Corner};
use super::leaps::{HOP_GAP, HOP_HEADROOM, HOP_WALL, Links};
use super::outline::NEIGHBORS;
use super::polygons::Hit;
use super::raster::{self, Area, Block, Grid, Rates, Solid, Window};
use super::storey::{Body, Storey};
use super::{
    DEFAULT_RADIUS, JUMP_RISE, LEAST_CLEARANCE, Level, MAX_WAYPOINTS, OPEN, Outcome, Scene, around,
    cell_of, corner_cells, flat,
};
use crate::geometry::{NavSnapshot, SnapshotPart, Support};
use crate::search::{Route, path_length};
use crate::{Action, Agent, JUMP};
use relief::Relief;

const WALKABLE: f32 = 0.64;
const RISE: f32 = 1.3;
const RAMP_WALKABLE: f32 = 0.69;
const FOOTHOLD: f32 = 0.2;
const RAMP_MARGIN: f32 = 16.0;
const RAMP_SIDE: f32 = 192.0;
const RAMP_PARTS: usize = 64;
const UPRIGHT: f32 = 1e-3;
const ALL: [IVec2; 2] = [IVec2::MIN, IVec2::MAX];
const STEP_UP: f32 = 1.0;
const ABOVE_END: f32 = 1.0;
const BELOW_END: f32 = 8.0;
const OFF_FLOOR: f32 = 3.0;
const LAYER: f32 = 4.0;
const SKIN: f32 = 0.05;
const RELOCATE: f32 = 32.0;
const SAMPLE: f32 = 1.0;
const DRIFT: f32 = 4.0;
const WATER: &str = "Water";
const ROWS: i32 = 16;
const LINK_SETS: usize = 4;

#[derive(Clone, Copy)]
struct Face {
    height: f32,
    up: bool,
    steep: bool,
    foothold: bool,
    material: &'static str,
}

#[derive(Default)]
pub(super) struct Sheet {
    origin: IVec2,
    size: IVec2,
    starts: Vec<u32>,
    faces: Vec<Face>,
    triangles: Vec<TerrainTriangle>,
}

#[derive(Default)]
pub(crate) struct Reading {
    found: Vec<(IVec2, Face)>,
    low: Option<(Vec2, Vec2)>,
    triangles: Vec<TerrainTriangle>,
}

impl Reading {
    pub(super) fn add(&mut self, triangles: &[TerrainTriangle]) {
        self.triangles.extend_from_slice(triangles);
        for triangle in triangles {
            for corner in triangle.corners.map(Vec3Swizzles::xz) {
                let (low, high) = self.low.unwrap_or((corner, corner));
                self.low = Some((low.min(corner), high.max(corner)));
            }
            add(triangle, [WALKABLE, FOOTHOLD], ALL, |cell, face| {
                self.found.push((cell, face))
            });
        }
    }

    pub(super) fn finish(self) -> Sheet {
        let (Some((low, high)), Some(&(_, any))) = (self.low, self.found.first()) else {
            return Sheet::default();
        };
        let origin = low.floor().as_ivec2();
        let size = high.floor().as_ivec2() - origin + 1;
        let index = |cell: IVec2| {
            let at = cell - origin;
            (at.y * size.x + at.x) as usize
        };
        let mut starts = vec![0_u32; (size.x * size.y) as usize + 1];
        for &(cell, _) in &self.found {
            starts[index(cell) + 1] += 1;
        }
        for at in 1..starts.len() {
            starts[at] += starts[at - 1];
        }
        let mut next = starts.clone();
        let mut faces = vec![any; self.found.len()];
        for (cell, face) in self.found {
            let at = index(cell);
            faces[next[at] as usize] = face;
            next[at] += 1;
        }
        Sheet {
            origin,
            size,
            starts,
            faces,
            triangles: self.triangles,
        }
    }
}

impl Sheet {
    fn faces(&self, cell: IVec2) -> &[Face] {
        let at = cell - self.origin;
        if at.cmplt(IVec2::ZERO).any() || at.cmpge(self.size).any() {
            return &[];
        }
        let at = (at.y * self.size.x + at.x) as usize;
        &self.faces[self.starts[at] as usize..self.starts[at + 1] as usize]
    }
}

fn add(
    triangle: &TerrainTriangle,
    [walkable, foothold]: [f32; 2],
    [least, most]: [IVec2; 2],
    mut put: impl FnMut(IVec2, Face),
) {
    let [a, b, c] = triangle.corners;
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let (u, v) = (b.xz() - a.xz(), c.xz() - a.xz());
    let area = u.perp_dot(v);
    if area.abs() < 1e-4 {
        return;
    }
    let lo = a.xz().min(b.xz()).min(c.xz()).floor().as_ivec2().max(least);
    let hi = a.xz().max(b.xz()).max(c.xz()).floor().as_ivec2().min(most);
    for z in lo.y..=hi.y {
        for x in lo.x..=hi.x {
            let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) - a.xz();
            let (s, t) = (p.perp_dot(v) / area, u.perp_dot(p) / area);
            if s < -1e-4 || t < -1e-4 || s + t > 1.0 + 1e-4 {
                continue;
            }
            let face = Face {
                height: a.y + s * (b.y - a.y) + t * (c.y - a.y),
                up: normal.y > 0.0,
                steep: normal.y < walkable,
                foothold: normal.y >= foothold,
                material: triangle.material,
            };
            put(IVec2::new(x, z), face);
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct GroundKey {
    window: Window,
    height: u32,
    layer: i32,
    chunks: Vec<TerrainChunk>,
    terrain_min_z: Option<i32>,
    blocks: Vec<(Block, bool)>,
    costs: Vec<(String, u32)>,
}

impl GroundKey {
    #[cfg(test)]
    pub(super) fn of_parts(window: Window, parts: i32) -> Self {
        let part = Block::flat(window, parts);
        Self {
            window,
            height: 5.0_f32.to_bits(),
            layer: 0,
            chunks: Vec::new(),
            terrain_min_z: None,
            blocks: std::iter::repeat_n((part, true), parts.max(0) as usize).collect(),
            costs: Vec::new(),
        }
    }

    pub(super) fn covers(&self, other: &Self) -> bool {
        (self.window, self.height, self.layer) == (other.window, other.height, other.layer)
            && self.terrain_min_z == other.terrain_min_z
            && self.chunks == other.chunks
            && self.costs == other.costs
    }
}

pub(super) struct Ground {
    level: Arc<Level>,
    heights: Grid<f32>,
    materials: Grid<u8>,
    names: Vec<&'static str>,
    rates: Rates,
    painted: FxHashSet<IVec2>,
    zones: Vec<u8>,
    linked: Mutex<Vec<Linked>>,
    sheets: Vec<Arc<Sheet>>,
    plateaus: Vec<plateau::Plateau>,
    relief: Relief,
}

struct Linked {
    radius: u32,
    blocks: Vec<Block>,
    links: Arc<Links>,
}

struct Column {
    walk: Option<Face>,
    blocked: bool,
}

fn column(faces: &mut Vec<Face>, blocks: &[(Block, bool)], cell: IVec2, key: &GroundKey) -> Column {
    let height = f32::from_bits(key.height);
    let reference = key.layer as f32 * LAYER;
    let covering = || blocks.iter().filter(|(block, _)| block.covers(cell));
    for &(block, known) in covering() {
        faces.push(Face {
            height: block.surface,
            up: true,
            steep: !known,
            foothold: false,
            material: block.material,
        });
    }
    let wet = faces
        .iter()
        .filter(|face| face.up && face.material == WATER)
        .map(|face| face.height)
        .reduce(f32::max);
    let walk = faces
        .iter()
        .filter(|face| face.up && wet.is_none_or(|water| face.height >= water))
        .filter(|face| {
            let head = face.height + height;
            let ceiling = faces.iter().any(|other| {
                other.material != WATER && other.height > face.height + SKIN && other.height < head
            });
            let part = covering().any(|(block, _)| {
                block.surface > face.height + STEP_UP && (block.bottom as f32) < head
            });
            !ceiling && !part
        })
        .min_by(|a, b| {
            (a.height - reference)
                .abs()
                .total_cmp(&(b.height - reference).abs())
        })
        .copied();
    Column {
        walk,
        blocked: !faces.is_empty(),
    }
}

pub(crate) struct Rastering {
    pub(super) key: GroundKey,
    sheets: Vec<Arc<Sheet>>,
    agent: Agent,
    row: i32,
    areas: Grid<Area>,
    floor: Grid<bool>,
    walls: Grid<bool>,
    heights: Grid<f32>,
    materials: Grid<u8>,
    names: Vec<&'static str>,
    zones: Vec<u8>,
    rates: Rates,
    failed: bool,
}

impl Rastering {
    pub(super) fn new(key: GroundKey, sheets: Vec<Arc<Sheet>>, agent: &Agent) -> Self {
        let window = key.window;
        Self {
            row: window.lo.y,
            areas: Grid::new(window),
            floor: Grid::new(window),
            walls: Grid::new(window),
            heights: Grid::new(window),
            materials: Grid::new(window),
            names: Vec::new(),
            zones: Vec::new(),
            rates: Rates::default(),
            failed: false,
            agent: agent.clone(),
            sheets,
            key,
        }
    }

    pub(super) fn advance(&mut self) -> bool {
        let window = self.key.window;
        let end = (self.row + ROWS).min(window.hi.y);
        let mut faces = Vec::new();
        for cell in (Window {
            lo: IVec2::new(window.lo.x, self.row),
            hi: IVec2::new(window.hi.x, end),
        })
        .iter()
        {
            faces.clear();
            for sheet in &self.sheets {
                faces.extend_from_slice(sheet.faces(cell));
            }
            let column = column(&mut faces, &self.key.blocks, cell, &self.key);
            let Some(face) = column.walk.filter(|face| !face.steep) else {
                self.walls.set(cell, column.blocked);
                continue;
            };
            let name = match self.names.iter().position(|&name| name == face.material) {
                Some(at) => at,
                None => {
                    let rate = self.agent.rate(face.material);
                    if rate == 1.0 {
                        self.zones.push(0);
                    } else if let Some(zone) = self.rates.zone(rate) {
                        self.zones.push(zone);
                    } else {
                        self.failed = true;
                        self.zones.push(0);
                    }
                    self.names.push(face.material);
                    self.names.len() - 1
                }
            };
            self.floor.set(cell, true);
            self.areas.set(
                cell,
                Area {
                    clearance: OPEN,
                    zone: self.zones[name],
                },
            );
            self.heights.set(cell, face.height);
            self.materials
                .set(cell, u8::try_from(name).unwrap_or(u8::MAX));
        }
        self.row = end;
        end == window.hi.y
    }

    pub(super) fn finish(&mut self) -> Option<(GroundKey, Ground)> {
        if self.failed {
            return None;
        }
        let window = self.key.window;
        let mut zones = Vec::new();
        let painted = self.paint();
        let plateaus = self.plateaus();
        if !painted.is_empty() {
            for &name in &self.names {
                zones.push(self.rates.separate(self.agent.rate(name))?);
            }
        }
        let mut floor = std::mem::replace(&mut self.floor, Grid::new(window));
        let mut walls = std::mem::replace(&mut self.walls, Grid::new(window));
        let mut areas = std::mem::replace(&mut self.areas, Grid::new(window));
        let heights = std::mem::replace(&mut self.heights, Grid::new(window));
        let cliffs: Vec<IVec2> = window
            .iter()
            .filter(|&cell| {
                floor.get(cell)
                    && NEIGHBORS.into_iter().any(|step| {
                        floor.get(cell + step)
                            && heights.get(cell) - heights.get(cell + step) > RISE
                    })
            })
            .collect();
        for cell in cliffs {
            floor.set(cell, false);
            walls.set(cell, true);
            areas.set(cell, Area::default());
        }
        let ground = Ground {
            level: Arc::new(Level {
                top: 0,
                areas,
                floor,
                walls,
                mesh: OnceLock::new(),
            }),
            heights,
            materials: std::mem::replace(&mut self.materials, Grid::new(window)),
            names: std::mem::take(&mut self.names),
            rates: std::mem::take(&mut self.rates),
            linked: Mutex::default(),
            sheets: std::mem::take(&mut self.sheets),
            zones,
            painted,
            plateaus,
            relief: Relief::new(&self.key.blocks, self.key.terrain_min_z),
        };
        Some((self.key.clone(), ground))
    }
}

impl Ground {
    fn hops(&self, sheets: &[Arc<Sheet>]) -> Vec<(IVec2, IVec2, IVec2)> {
        let level = &self.level;
        let rise = JUMP_RISE as f32;
        let mut found = Vec::new();
        for cell in level.floor.window.iter() {
            if !level.walkable(cell) {
                continue;
            }
            let from = self.heights.get(cell);
            for step in NEIGHBORS {
                if level.floor.get(cell + step) {
                    continue;
                }
                let mut limit = HOP_GAP;
                for n in 1.. {
                    let next = cell + step * n;
                    if level.floor.get(next) && (self.heights.get(next) - from).abs() <= rise {
                        if n > 1 && level.walkable(next) {
                            found.push((cell, next, step));
                        }
                        break;
                    }
                    if faces(sheets, next).any(|face| face.up && face.height > from + STEP_UP) {
                        limit = HOP_WALL;
                    }
                    if n > limit {
                        break;
                    }
                }
            }
        }
        found
    }

    fn links(&self, storey: &Arc<Storey>, air: &Air, body: Body) -> Arc<Links> {
        let window = self.level.floor.window;
        let radius = body.radius.to_bits();
        let blocks: Vec<Block> = (air.blocks.iter())
            .filter(|block| block.lo.cmplt(window.hi).all() && block.hi.cmpgt(window.lo).all())
            .copied()
            .collect();
        let mut kept = self.linked.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept.iter().find(|known| {
            known.radius == radius && known.blocks == blocks && known.links.covers(storey)
        }) {
            return known.links.clone();
        }
        let fits = |from: IVec2, to: IVec2, spots: [DVec2; 2]| {
            let [takeoff, landing] = spots.map(|spot| self.support(spot.as_vec2()));
            takeoff.zip(landing).is_some_and(|(takeoff, landing)| {
                (landing.top - takeoff.top).abs() <= JUMP_RISE as f32
                    && air.clear(from, to, takeoff.top, landing.top)
            })
        };
        let links = Arc::new(Links::new(storey, &self.hops(air.sheets), body, fits));
        kept.retain(|known| known.links.covers(storey));
        if kept.len() >= LINK_SETS {
            kept.remove(0);
        }
        kept.push(Linked {
            radius,
            blocks,
            links: links.clone(),
        });
        links
    }

    fn body(&self, agent: &Agent, height: f32, jumps: bool) -> Body<'_> {
        let radius = if agent.radius_explicit {
            agent.radius
        } else {
            DEFAULT_RADIUS
        };
        Body {
            height,
            radius,
            jumps,
            leap: agent.jump_rate(),
            rates: &self.rates,
        }
    }

    fn floor_at(&self, point: Vec2) -> Option<IVec2> {
        let cell = cell_of(point.as_dvec2());
        std::iter::once(cell)
            .chain(corner_cells(cell))
            .chain(corner_cells(cell + IVec2::ONE))
            .find(|&cell| self.level.floor.get(cell))
    }

    fn support(&self, point: Vec2) -> Option<Support> {
        let cell = touching(point)
            .find(|&cell| self.level.walkable(cell))
            .or_else(|| self.floor_at(point))?;
        Some(Support {
            top: self.heights.get(cell),
            material: self.names.get(usize::from(self.materials.get(cell)))?,
            shaped: None,
        })
    }

    fn waypoint(&self, point: Vec2) -> Option<Support> {
        let support = self.support(point)?;
        let shaped = self
            .plateaus
            .iter()
            .find_map(|p| p.height(point))
            .or_else(|| self.relief.height(self, point, support.top));
        Some(Support { shaped, ..support })
    }

    fn end(&self, storey: &Storey, query: Vec3, height: f32) -> Option<Hit> {
        let cell = cell_of(query.xz().as_dvec2());
        let reach = if self.level.areas.get(cell).is_barred() {
            RELOCATE
        } else {
            OFF_FLOOR
        };
        let hit = storey.nearest(query.with_y(0.0), height)?;
        if hit.point.distance(query.xz()) > reach {
            return None;
        }
        let rise = query.y - self.support(hit.point)?.top;
        (-ABOVE_END - 2.0..=height + BELOW_END)
            .contains(&rise)
            .then_some(hit)
    }
}

fn terrain_under(sheets: &[Arc<Sheet>], cell: IVec2, point: Vec3, above: f32) -> Option<f32> {
    sheets
        .iter()
        .flat_map(|sheet| sheet.faces(cell))
        .filter(|face| {
            face.up && face.height >= point.y - BELOW_END && face.height <= point.y + above
        })
        .map(|face| face.height)
        .reduce(f32::max)
}

fn stands_on_part(snapshot: &NavSnapshot, cell: IVec2, point: Vec3, ground: f32) -> bool {
    let low = point - Vec3::new(1.0, BELOW_END, 1.0);
    let high = point + Vec3::new(1.0, ABOVE_END, 1.0);
    (snapshot.parts_in_bounds(low, high, 0).into_iter())
        .filter_map(raster::solid)
        .map(Solid::block)
        .any(|block| {
            block.covers(cell)
                && block.surface > ground + SKIN
                && block.surface <= point.y + ABOVE_END
        })
}

pub(crate) fn find_route(
    snapshot: &NavSnapshot,
    terrain: &[TerrainChunk],
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    cache: &MeshCache,
    supported: bool,
) -> Option<Outcome> {
    if terrain.is_empty() {
        return None;
    }
    match on_ground(cache, snapshot, terrain, &[start, finish], supported) {
        Some(true) => {}
        Some(false) => return None,
        None => return Some(Outcome::Unsupported),
    }
    let Some(scene) = Scene::read(snapshot, agent, agent.height) else {
        return Some(Outcome::Unsupported);
    };
    for ring in [1, 3] {
        let window = around(start, finish, ring);
        let ground = over(cache, &scene, terrain, window, start.y, agent);
        let Some(ground) = ground else {
            return Some(Outcome::Unsupported);
        };
        if let Some(route) = walk(cache, &ground, start, finish, agent, scene.height) {
            return Some(Outcome::Found(route));
        }
    }
    let rings: &[i32] = if agent.can_jump { &[1, 3] } else { &[] };
    for &ring in rings {
        let window = around(start, finish, ring);
        let chunks = reaching(terrain, window.lo.as_vec2(), window.hi.as_vec2());
        let (Some(ground), Some(sheets)) = (
            over(cache, &scene, terrain, window, start.y, agent),
            cache.sheets(&chunks),
        ) else {
            return Some(Outcome::Unsupported);
        };
        let solids = solids(&scene);
        let air = Air {
            sheets: &sheets,
            blocks: &solids,
            agent,
            height: scene.height,
        };
        if let Some(route) = jump(cache, &ground, &air, [start, finish]) {
            return Some(Outcome::Found(route));
        }
    }
    if agent.can_jump && agent.rate(JUMP).is_finite() {
        let window = around(start, finish, 3);
        let chunks = reaching(terrain, window.lo.as_vec2(), window.hi.as_vec2());
        let Some(sheets) = cache.sheets(&chunks) else {
            return Some(Outcome::Unsupported);
        };
        let solids = solids(&scene);
        let air = Air {
            sheets: &sheets,
            blocks: &solids,
            agent,
            height: scene.height,
        };
        if let Some(route) = climb(&air, window, [start, finish]) {
            return Some(Outcome::Found(route));
        }
    }
    Some(Outcome::Blocked)
}

fn over(
    cache: &MeshCache,
    scene: &Scene,
    terrain: &[TerrainChunk],
    window: Window,
    level: f32,
    agent: &Agent,
) -> Option<Arc<Ground>> {
    let inside = |block: &Block| block.lo.cmplt(window.hi).all() && block.hi.cmpgt(window.lo).all();
    let known = scene.blocks.iter().map(|&block| (block, true));
    let unknown = scene.unknown.iter().map(|&block| (block, false));
    let mut costs: Vec<(String, u32)> = agent
        .costs
        .iter()
        .map(|(name, cost)| (name.to_string(), cost.to_bits()))
        .collect();
    costs.sort_unstable();
    let chunks = reaching(terrain, window.lo.as_vec2(), window.hi.as_vec2());
    let sheets = cache.sheets(&chunks)?;
    let key = GroundKey {
        window,
        height: scene.height.to_bits(),
        layer: (level / LAYER).floor() as i32,
        terrain_min_z: chunks
            .first()
            .map(|chunk| chunk.terrain_min_z())
            .filter(|&z| (window.lo.y..window.hi.y).contains(&z)),
        chunks: chunks.into_iter().cloned().collect(),
        blocks: known
            .chain(unknown)
            .filter(|(block, _)| inside(block))
            .collect(),
        costs,
    };
    cache.ground(key, sheets, agent)
}

fn reaching(terrain: &[TerrainChunk], min: Vec2, max: Vec2) -> Vec<&TerrainChunk> {
    terrain
        .iter()
        .filter(|chunk| chunk.reaches(min, max))
        .collect()
}

struct Ramps {
    window: Window,
    sheets: Vec<Arc<Sheet>>,
    blocks: Vec<(Block, bool)>,
    wedges: Vec<Block>,
}

impl Ramps {
    fn near(snapshot: &NavSnapshot, low: Vec3, high: Vec3) -> Option<Self> {
        if !snapshot.modifiers().is_empty() {
            return None;
        }
        let reach = Vec3::splat(RAMP_MARGIN);
        let (low, high) = (low - reach, high + reach);
        if (high - low).xz().max_element() > RAMP_SIDE {
            return None;
        }
        let window = around(low, high, 0);
        let (lo, hi) = (window.lo.as_vec2(), window.hi.as_vec2());
        let (low, high) = (Vec3::new(lo.x, low.y, lo.y), Vec3::new(hi.x, high.y, hi.y));
        let parts = snapshot.parts_in_bounds(low, high, RAMP_PARTS + 1);
        if parts.len() > RAMP_PARTS || !parts.iter().any(|part| ramp(part)) {
            return None;
        }
        let mut blocks = Vec::new();
        let mut wedges = Vec::new();
        let mut triangles = Vec::new();
        for &part in &parts {
            let solid = raster::solid(part)?;
            if ramp(part) {
                wedges.push(solid.block());
            } else {
                blocks.push((solid.block(), matches!(solid, Solid::Block(_))));
                if !matches!(solid, Solid::Block(_)) {
                    continue;
                }
            }
            triangles.extend(surfaces(part)?);
        }
        let last = window.hi - 1;
        let mut reading = Reading {
            found: Vec::new(),
            low: Some((window.lo.as_vec2(), last.as_vec2())),
            triangles: Vec::new(),
        };
        for triangle in &triangles {
            let limits = [RAMP_WALKABLE, FOOTHOLD];
            add(triangle, limits, [window.lo, last], |cell, face| {
                reading.found.push((cell, face))
            });
        }
        Some(Self {
            window,
            sheets: vec![Arc::new(reading.finish())],
            blocks,
            wedges,
        })
    }

    fn crossed_by(&self, points: &[Vec3]) -> bool {
        points.windows(2).any(|pair| {
            let samples = (pair[0].distance(pair[1]) * 2.0).ceil().max(1.0) as usize;
            (0..=samples).any(|n| {
                let at = pair[0].lerp(pair[1], n as f32 / samples as f32);
                let cell = IVec2::new(at.x.floor() as i32, at.z.floor() as i32);
                self.wedges.iter().any(|wedge| {
                    wedge.covers(cell)
                        && at.y >= wedge.bottom as f32 - STEP_UP
                        && at.y < wedge.surface
                })
            })
        })
    }

    fn air<'b>(&'b self, solids: &'b [Block], agent: &'b Agent) -> Air<'b> {
        Air {
            sheets: &self.sheets,
            blocks: solids,
            agent,
            height: agent.height.floor().clamp(LEAST_CLEARANCE, OPEN.into()),
        }
    }
}

fn ramp(part: &SnapshotPart) -> bool {
    part.shape() == PartShape::Wedge
        && (part.cframe().rotation.y_axis - Vec3::Y)
            .abs()
            .max_element()
            < UPRIGHT
}

fn surfaces(part: &SnapshotPart) -> Option<Vec<TerrainTriangle>> {
    let faces = part.shape().faces()?;
    let (pose, size) = (part.cframe(), part.raw_size()?);
    let world = |corner: &Vec3| pose.position + pose.rotation * (*corner * size);
    let triangles = faces.iter().flat_map(|face| {
        (2..face.len()).map(move |i| TerrainTriangle {
            material: part.material,
            corners: [world(&face[0]), world(&face[i - 1]), world(&face[i])],
        })
    });
    Some(triangles.collect())
}

pub(crate) fn find_ramp_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    cache: &MeshCache,
) -> Option<Route> {
    if !agent.costs.is_empty() {
        return None;
    }
    let ramps = Ramps::near(snapshot, start.min(finish), start.max(finish))?;
    let height = agent.height.floor().clamp(LEAST_CLEARANCE, OPEN.into());
    let window = ramps.window;
    let solids: Vec<Block> = ramps.blocks.iter().map(|&(block, _)| block).collect();
    let air = ramps.air(&solids, agent);
    if !may_meet(&air, window, [start, finish]) {
        return None;
    }
    let key = GroundKey {
        window,
        height: height.to_bits(),
        layer: (start.y / LAYER).floor() as i32,
        chunks: Vec::new(),
        terrain_min_z: None,
        blocks: ramps.blocks.clone(),
        costs: Vec::new(),
    };
    let mut rastering = Rastering::new(key, ramps.sheets.clone(), agent);
    while !rastering.advance() {}
    let (_, ground) = rastering.finish()?;
    walk(cache, &ground, start, finish, agent, height)
        .or_else(|| {
            (agent.can_jump && agent.rate(JUMP).is_finite())
                .then(|| climb(&air, window, [start, finish]))
                .flatten()
        })
        .filter(|route| ramps.crossed_by(&route.points))
}

pub(crate) fn on_ramp(snapshot: &NavSnapshot, points: &[Vec3]) -> bool {
    let Some(&first) = points.first() else {
        return false;
    };
    let (low, high) = points.iter().fold((first, first), |(low, high), &point| {
        (low.min(point), high.max(point))
    });
    Ramps::near(snapshot, low, high).is_some_and(|ramps| ramps.crossed_by(points))
}

fn ramp_blocked(
    snapshot: &NavSnapshot,
    points: &[Vec3],
    actions: &[Action],
    agent: &Agent,
) -> Option<Vec<bool>> {
    let &first = points.first()?;
    let (low, high) = points.iter().fold((first, first), |(low, high), &point| {
        (low.min(point), high.max(point))
    });
    let ramps = Ramps::near(snapshot, low, high).filter(|ramps| ramps.crossed_by(points))?;
    let solids: Vec<Block> = ramps.blocks.iter().map(|&(block, _)| block).collect();
    let walls: Vec<Block> = (ramps.blocks.iter())
        .filter(|&&(block, known)| !known || block.surface > high.y + STEP_UP)
        .map(|&(block, _)| block)
        .collect();
    let air = ramps.air(&solids, agent);
    let lost = |i: usize| {
        let (from, to) = (points[i.saturating_sub(1)], points[i]);
        let rise = if actions.get(i) == Some(&Action::Jump) {
            JUMP_RISE as f32
        } else {
            RISE
        };
        let samples = (from.xz().distance(to.xz()) * 2.0).ceil().max(1.0) as usize;
        let reached = (0..=samples).try_fold(from.y, |last, n| {
            let at = from.lerp(to, n as f32 / samples as f32);
            let cell = IVec2::new(at.x.floor() as i32, at.z.floor() as i32);
            footholds(&air, cell)
                .map(|face| face.height)
                .filter(|&height| {
                    faces(&ramps.sheets, cell)
                        .filter(|face| face.height > height + SKIN)
                        .min_by(|a, b| a.height.total_cmp(&b.height))
                        .is_none_or(|face| !face.up)
                })
                .min_by(|a, b| (a - last).abs().total_cmp(&(b - last).abs()))
                .filter(|&next| next - last <= rise && last - next <= JUMP_RISE as f32)
                .filter(|&next| {
                    !walls.iter().any(|wall| {
                        wall.covers(cell)
                            && wall.surface > next + STEP_UP
                            && (wall.bottom as f32) < next + air.height
                    })
                })
        });
        reached.is_none_or(|height| (height - to.y).abs() > RISE)
    };
    Some((0..points.len()).map(lost).collect())
}

pub(crate) fn on_ground(
    cache: &MeshCache,
    snapshot: &NavSnapshot,
    terrain: &[TerrainChunk],
    points: &[Vec3],
    supported: bool,
) -> Option<bool> {
    let above = if supported { DRIFT } else { ABOVE_END };
    let mut found = false;
    for &point in points {
        let sheets = cache.sheets(&reaching(terrain, point.xz(), point.xz()))?;
        let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
        found |= terrain_under(&sheets, cell, point, above)
            .is_some_and(|ground| !supported || !stands_on_part(snapshot, cell, point, ground));
    }
    Some(found)
}

pub(crate) fn cut_by_terrain(
    cache: &MeshCache,
    terrain: &[TerrainChunk],
    points: &[Vec3],
    height: f32,
) -> Option<Vec<bool>> {
    let Some(&first) = points.first() else {
        return Some(Vec::new());
    };
    let (low, high) = points.iter().fold((first, first), |(low, high), &point| {
        (low.min(point), high.max(point))
    });
    let sheets = cache.sheets(&reaching(terrain, low.xz(), high.xz()))?;
    let inside = |point: Vec3| {
        let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
        sheets
            .iter()
            .flat_map(|sheet| sheet.faces(cell))
            .filter(|face| face.height > point.y + STEP_UP)
            .min_by(|a, b| a.height.total_cmp(&b.height))
            .is_some_and(|face| face.up || face.height < point.y + height)
    };
    Some(
        (0..points.len())
            .map(|i| {
                let (from, to) = (points[i.saturating_sub(1)], points[i]);
                let samples = (from.distance(to) / SAMPLE).ceil().max(1.0) as usize;
                (0..=samples).any(|n| inside(from.lerp(to, n as f32 / samples as f32)))
            })
            .collect(),
    )
}

pub(crate) fn blocked(
    cache: &MeshCache,
    snapshot: &NavSnapshot,
    terrain: &[TerrainChunk],
    points: &[Vec3],
    actions: &[Action],
    agent: &Agent,
) -> Vec<bool> {
    if terrain.is_empty()
        && let Some(found) = ramp_blocked(snapshot, points, actions, agent)
    {
        return found;
    }
    let open = vec![false; points.len()];
    let (Some(&first), Some(scene)) = (points.first(), Scene::read(snapshot, agent, agent.height))
    else {
        return open;
    };
    let (low, high) = points.iter().fold((first, first), |(low, high), &point| {
        (low.min(point), high.max(point))
    });
    let window = around(low, high, 1);
    let chunks = reaching(terrain, window.lo.as_vec2(), window.hi.as_vec2());
    let (Some(ground), Some(sheets)) = (
        over(cache, &scene, terrain, window, first.y, agent),
        cache.sheets(&chunks),
    ) else {
        return open;
    };
    let solids = solids(&scene);
    let air = Air {
        sheets: &sheets,
        blocks: &solids,
        agent,
        height: scene.height,
    };
    let cell = |point: Vec3| IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
    let lost = |point: Vec3| {
        ground
            .floor_at(point.xz())
            .filter(|&cell| ground.level.walkable(cell))
            .is_none_or(|cell| {
                (ground.heights.get(cell) - point.y).abs() > DRIFT
                    && (ground.waypoint(point.xz()))
                        .is_none_or(|support| (support.height() - point.y).abs() > DRIFT)
            })
            && !(agent.can_jump
                && footholds(&air, cell(point)).any(|face| (face.height - point.y).abs() <= DRIFT))
    };
    (0..points.len())
        .map(|i| {
            let (from, to) = (points[i.saturating_sub(1)], points[i]);
            let lost_along = |samples: usize| {
                (0..=samples).any(|n| lost(from.lerp(to, n as f32 / samples as f32)))
            };
            let length = from.distance(to);
            if actions.get(i) != Some(&Action::Jump) {
                return lost_along((length / SAMPLE).ceil().max(1.0) as usize);
            }
            let fine = (length * 4.0 / SAMPLE).ceil().max(1.0) as usize;
            lost_along(1)
                || (0..=fine).any(|n| {
                    let at = cell(from.lerp(to, n as f32 / fine as f32));
                    !air.clear(at, at, from.y, to.y)
                })
        })
        .collect()
}

fn touching(point: Vec2) -> impl Iterator<Item = IVec2> {
    let low = point.ceil().as_ivec2() - 1;
    corner_cells(point.floor().as_ivec2()).filter(move |cell| cell.cmpge(low).all())
}

fn walk(
    cache: &MeshCache,
    ground: &Ground,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    height: f32,
) -> Option<Route> {
    Relief::prepare(ground, cache);
    let storey = cache.storey(&ground.level, &[])?;
    let first = ground.end(&storey, start, height)?;
    let last = ground.end(&storey, finish, height)?;
    let body = ground.body(agent, height, false);
    let crossed = storey.walk(body, [&first, &last], |_| 0)?;
    let end = |hit: &Hit| Corner {
        at: flat(hit.point),
        polygon: hit.polygon,
    };
    let corners = storey.turns(
        body,
        end(&first),
        end(&last),
        &crossed,
        [flat(first.point), flat(last.point)],
        [flat(first.point), flat(last.point)],
    );
    if corners.len() > 2
        && ground
            .plateaus
            .iter()
            .any(|patch| patch.contains(first.point) && patch.contains(last.point))
        && corners.windows(3).all(|c| {
            let a = c[1].at - c[0].at;
            let b = c[2].at - c[1].at;
            a.perp_dot(b) == 0.0 && a.dot(b) > 0.0
        })
    {
        return follow(ground, &[vec![first.point, last.point]], agent);
    }
    let painted = |index: usize| ground.painted.contains(&storey.polygons[index].tile);
    let mixed = !ground.painted.is_empty()
        && (painted(first.polygon) || crossed.iter().any(|portal| painted(portal.to)));
    if mixed
        && corners.windows(2).any(|leg| {
            let (from, to) = (leg[0].at, leg[1].at);
            let samples = (from.distance(to) * 2.0).ceil().max(1.0) as usize;
            (1..samples).any(|n| {
                let point = from.lerp(to, n as f64 / samples as f64).as_vec2();
                !touching(point).any(|cell| ground.level.floor.get(cell))
            })
        })
    {
        return None;
    }
    let points = corners.iter().map(|corner| corner.at.as_vec2()).collect();
    let mut route = follow(ground, &[points], agent)?;
    if mixed {
        let mut turns = corners.iter().peekable();
        for (point, support) in route.points.iter().zip(&mut route.supports) {
            if let Some(corner) = turns.next_if(|corner| corner.at.as_vec2() == point.xz())
                && painted(corner.polygon)
            {
                let zone = storey.polygons[corner.polygon].area.zone;
                let index = ground.zones.iter().position(|&known| known == zone)?;
                support.as_mut()?.material = ground.names[index];
            }
        }
    }
    Some(route)
}

struct Air<'a> {
    sheets: &'a [Arc<Sheet>],
    blocks: &'a [Block],
    agent: &'a Agent,
    height: f32,
}

impl Air<'_> {
    fn clear(&self, from: IVec2, to: IVec2, takeoff: f32, landing: f32) -> bool {
        let across = to - from;
        let cells = across.abs().max_element();
        let step = across.signum();
        let reach = takeoff + JUMP_RISE as f32;
        let low = takeoff.min(landing) + SKIN;
        let high = takeoff.max(landing) + self.height + HOP_HEADROOM;
        (0..=cells).all(|n| {
            let at = from + step * n;
            let terrain = faces(self.sheets, at)
                .filter(|face| face.height > low && face.height < high)
                .all(|face| {
                    face.up && face.height <= reach && self.agent.rate(face.material).is_finite()
                });
            terrain
                && self
                    .blocks
                    .iter()
                    .filter(|block| block.covers(at))
                    .filter(|block| block.surface > low && (block.bottom as f32) < high)
                    .all(|block| block.surface <= reach && (block.bottom as f32) <= low)
        })
    }
}

fn solids(scene: &Scene) -> Vec<Block> {
    (scene.blocks.iter())
        .chain(&scene.unknown)
        .copied()
        .collect()
}

fn faces(sheets: &[Arc<Sheet>], cell: IVec2) -> impl Iterator<Item = &Face> {
    sheets.iter().flat_map(move |sheet| sheet.faces(cell))
}

fn jump(
    cache: &MeshCache,
    ground: &Ground,
    air: &Air,
    [start, finish]: [Vec3; 2],
) -> Option<Route> {
    let (agent, height) = (air.agent, air.height);
    let storey = cache.storey(&ground.level, &[])?;
    let ends = [
        ground.end(&storey, start, height)?,
        ground.end(&storey, finish, height)?,
    ];
    let body = ground.body(agent, height, true);
    let legs = ground.links(&storey, air, body).legs(&storey, ends, body)?;
    let legs: Vec<Vec<Vec2>> = legs.into_iter().map(|leg| leg.corners).collect();
    follow(ground, &legs, agent)
}

type Stance = (i32, i32, u32);

fn footholds<'a>(air: &Air<'a>, cell: IVec2) -> impl Iterator<Item = &'a Face> {
    let (sheets, agent, height) = (air.sheets, air.agent, air.height);
    faces(sheets, cell).filter(move |face| {
        face.up
            && face.foothold
            && face.material != WATER
            && agent.rate(face.material).is_finite()
            && !faces(sheets, cell).any(|other| {
                other.height > face.height + SKIN && other.height < face.height + height
            })
    })
}

fn roomy(air: &Air, cell: IVec2, stance: f32) -> bool {
    let radius = if air.agent.radius_explicit {
        air.agent.radius
    } else {
        DEFAULT_RADIUS
    };
    let reach = radius.floor() as i32;
    let ledge = stance + JUMP_RISE as f32;
    let around = Window {
        lo: cell - reach,
        hi: cell + reach + 1,
    };
    around
        .iter()
        .filter(|&near| (near - cell).as_vec2().length_squared() <= radius * radius)
        .all(|near| {
            let terrain = faces(air.sheets, near).all(|face| {
                !face.up || (face.height <= ledge && air.agent.rate(face.material).is_finite())
            });
            let parts = (air.blocks.iter())
                .filter(|block| block.covers(near))
                .all(|block| block.surface <= ledge || block.bottom as f32 >= stance + air.height);
            terrain && parts
        })
}

fn stance(air: &Air, point: Vec3) -> Option<Stance> {
    let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
    footholds(air, cell)
        .filter(|face| face.height >= point.y - BELOW_END && face.height <= point.y + ABOVE_END)
        .map(|face| face.height)
        .reduce(f32::max)
        .map(|height| (cell.x, cell.y, height.to_bits()))
}

fn may_meet(air: &Air, window: Window, [start, finish]: [Vec3; 2]) -> bool {
    let (Some(first), Some(last)) = (stance(air, start), stance(air, finish)) else {
        return true;
    };
    if first == last {
        return true;
    }
    let mut sides: FxHashMap<Stance, usize> = [(first, 0), (last, 1)].into_iter().collect();
    let mut fronts = [vec![first], vec![last]];
    while !fronts.iter().any(Vec::is_empty) {
        let side = usize::from(fronts[1].len() < fronts[0].len());
        for at in std::mem::take(&mut fronts[side]) {
            for step in NEIGHBORS {
                let to = IVec2::new(at.0, at.1) + step;
                if to.cmplt(window.lo).any() || to.cmpge(window.hi).any() {
                    continue;
                }
                for face in footholds(air, to) {
                    if (face.height - f32::from_bits(at.2)).abs() > JUMP_RISE as f32 {
                        continue;
                    }
                    let next = (to.x, to.y, face.height.to_bits());
                    match sides.insert(next, side) {
                        None => fronts[side].push(next),
                        Some(known) if known != side => return true,
                        Some(_) => {}
                    }
                }
            }
        }
    }
    false
}

fn climb(air: &Air, window: Window, [start, finish]: [Vec3; 2]) -> Option<Route> {
    let (first, last) = (stance(air, start)?, stance(air, finish)?);
    let leap = air.agent.rate(JUMP);
    let mut best: FxHashMap<Stance, (u64, Stance)> = FxHashMap::default();
    best.insert(first, (0, first));
    let mut open = BinaryHeap::from([Reverse((0_u64, first))]);
    let mut standing: FxHashMap<IVec2, Vec<(f32, f32)>> = FxHashMap::default();
    while let Some(Reverse((spent, at))) = open.pop() {
        if at == last {
            break;
        }
        if best.get(&at).is_some_and(|&(known, _)| known < spent) {
            continue;
        }
        let from = IVec2::new(at.0, at.1);
        let takeoff = f32::from_bits(at.2);
        for step in NEIGHBORS {
            let to = from + step;
            if to.cmplt(window.lo).any() || to.cmpge(window.hi).any() {
                continue;
            }
            let stances = standing.entry(to).or_insert_with(|| {
                footholds(air, to)
                    .filter(|face| roomy(air, to, face.height))
                    .map(|face| (face.height, air.agent.rate(face.material)))
                    .collect()
            });
            for &(height, rate) in stances.iter() {
                let rise = height - takeoff;
                if rise.abs() > JUMP_RISE as f32 {
                    continue;
                }
                let next = (to.x, to.y, height.to_bits());
                let jumped = if rise > RISE { 4.0 * leap } else { 0.0 };
                let cost = spent + ((rate + jumped) * 100.0) as u64;
                let better = best.get(&next).is_none_or(|&(known, _)| cost < known);
                if better && air.clear(from, to, takeoff, height) {
                    best.insert(next, (cost, at));
                    open.push(Reverse((cost, next)));
                }
            }
        }
    }
    best.get(&last)?;
    let mut chain = vec![last];
    let mut at = last;
    while at != first {
        at = best.get(&at)?.1;
        chain.push(at);
    }
    chain.reverse();
    footing(air, &chain)
}

fn footing(air: &Air, chain: &[Stance]) -> Option<Route> {
    let place =
        |(x, z, height): Stance| Vec3::new(x as f32 + 0.5, f32::from_bits(height), z as f32 + 0.5);
    let rise = |i: usize| place(chain[i]).y - place(chain[i - 1]).y;
    let turns = |i: usize| {
        i + 1 == chain.len()
            || rise(i).abs() > RISE
            || rise(i + 1).abs() > RISE
            || place(chain[i]).xz() * 2.0 != place(chain[i - 1]).xz() + place(chain[i + 1]).xz()
    };
    let mut kept = vec![0];
    kept.extend((1..chain.len()).filter(|&i| turns(i)));
    let mut points = vec![place(*chain.first()?)];
    let mut actions = vec![Action::Walk];
    for pair in kept.windows(2) {
        let (from, to) = (place(chain[pair[0]]), place(chain[pair[1]]));
        if rise(pair[1]) > RISE {
            points.push(to);
            actions.push(Action::Jump);
            continue;
        }
        let limit = MAX_WAYPOINTS.checked_sub(points.len())?;
        let walked = corridor::subdivide(
            &[from.xz(), to.xz()],
            air.agent.waypoint_spacing,
            limit,
            |_| true,
            |_| 0.0,
        )?;
        for at in walked {
            if at.distance(from.xz()) < 1e-3 {
                continue;
            }
            let height = (chain[pair[0]..=pair[1]].iter())
                .map(|&stance| place(stance))
                .min_by(|a, b| a.xz().distance(at).total_cmp(&b.xz().distance(at)))?
                .y;
            points.push(Vec3::new(at.x, height, at.y));
            actions.push(Action::Walk);
        }
    }
    let supports = (points.iter())
        .map(|point| {
            let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
            footholds(air, cell)
                .find(|face| (face.height - point.y).abs() <= RISE)
                .map(|face| Support {
                    top: point.y,
                    material: face.material,
                    shaped: None,
                })
        })
        .collect();
    let cost = path_length(&points);
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}

fn follow(ground: &Ground, legs: &[Vec<Vec2>], agent: &Agent) -> Option<Route> {
    let mut points = Vec::new();
    let mut supports = Vec::new();
    let mut actions = Vec::new();
    for (index, corners) in legs.iter().enumerate() {
        let limit = MAX_WAYPOINTS.checked_sub(points.len())?;
        let walked = corridor::subdivide(
            corners,
            agent.waypoint_spacing,
            limit,
            |point| {
                if corners.last() == Some(&point) {
                    ground.level.walkable(point.floor().as_ivec2())
                } else {
                    touching(point).any(|cell| ground.level.walkable(cell))
                }
            },
            |point| ground.waypoint(point).as_ref().map_or(0.0, Support::height),
        )?;
        for (step, at) in walked.into_iter().enumerate() {
            let support = ground.waypoint(at)?;
            points.push(Vec3::new(at.x, support.height(), at.y));
            supports.push(Some(support));
            actions.push(if index > 0 && step == 0 {
                Action::Jump
            } else {
                Action::Walk
            });
        }
    }
    let cost = path_length(&points);
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}

#[cfg(test)]
mod tests;
