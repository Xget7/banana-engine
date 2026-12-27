use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use glam::{DVec2, IVec2, Vec2, Vec3, Vec3Swizzles};
use rook_physics::{TerrainChunk, TerrainTriangle};

use super::cache::MeshCache;
use super::corridor::{self, Corner};
use super::leaps::{HOP_GAP, HOP_HEADROOM, HOP_WALL, Links};
use super::outline::NEIGHBORS;
use super::polygons::Hit;
use super::raster::{self, Area, Block, Grid, Rates, Solid, Window};
use super::storey::{Body, Storey};
use super::{
    DEFAULT_RADIUS, JUMP_RISE, Level, MAX_WAYPOINTS, OPEN, Outcome, Scene, around, cell_of,
    corner_cells, flat,
};
use crate::geometry::{NavSnapshot, Support};
use crate::search::{Route, path_length};
use crate::{Action, Agent, JUMP};

const WALKABLE: f32 = 0.64;
const RISE: f32 = 1.3;
const FOOTHOLD: f32 = 0.42;
const STEP_UP: f32 = 1.0;
const ABOVE_END: f32 = 1.0;
const BELOW_END: f32 = 8.0;
const OFF_FLOOR: f32 = 3.0;
const LAYER: f32 = 4.0;
const SKIN: f32 = 0.05;
const RELOCATE: i32 = 32;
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
}

#[derive(Default)]
pub(crate) struct Reading {
    found: Vec<(IVec2, Face)>,
    low: Option<(Vec2, Vec2)>,
}

impl Reading {
    pub(super) fn add(&mut self, triangles: &[TerrainTriangle]) {
        for triangle in triangles {
            for corner in triangle.corners.map(Vec3Swizzles::xz) {
                let (low, high) = self.low.unwrap_or((corner, corner));
                self.low = Some((low.min(corner), high.max(corner)));
            }
            add(triangle, |cell, face| self.found.push((cell, face)));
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

fn add(triangle: &TerrainTriangle, mut put: impl FnMut(IVec2, Face)) {
    let [a, b, c] = triangle.corners;
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let (u, v) = (b.xz() - a.xz(), c.xz() - a.xz());
    let area = u.perp_dot(v);
    if area.abs() < 1e-4 {
        return;
    }
    let lo = a.xz().min(b.xz()).min(c.xz()).floor().as_ivec2();
    let hi = a.xz().max(b.xz()).max(c.xz()).floor().as_ivec2();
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
                steep: normal.y < WALKABLE,
                foothold: normal.y >= FOOTHOLD,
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
            blocks: std::iter::repeat_n((part, true), parts.max(0) as usize).collect(),
            costs: Vec::new(),
        }
    }

    pub(super) fn covers(&self, other: &Self) -> bool {
        (self.window, self.height, self.layer) == (other.window, other.height, other.layer)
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
    linked: Mutex<Vec<Linked>>,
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
            leap: agent.rate(JUMP),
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
        let cell = self.floor_at(point)?;
        Some(Support {
            top: self.heights.get(cell),
            material: self.names.get(usize::from(self.materials.get(cell)))?,
        })
    }

    fn allowed_near(&self, point: Vec2) -> Option<Vec2> {
        let here = cell_of(point.as_dvec2());
        if !self.level.areas.get(here).is_barred() {
            return Some(point);
        }
        let reach = Window {
            lo: here - RELOCATE,
            hi: here + RELOCATE,
        };
        reach
            .iter()
            .filter(|&cell| self.level.walkable(cell))
            .map(|cell| cell.as_vec2() + 0.5)
            .min_by(|a, b| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
    }

    fn end(&self, storey: &Storey, query: Vec3, height: f32) -> Option<Hit> {
        let allowed = self.allowed_near(query.xz())?;
        let level = Vec3::new(allowed.x, 0.0, allowed.y);
        let hit = storey.nearest(level, height)?;
        if hit.point.distance(allowed) > OFF_FLOOR {
            return None;
        }
        let rise = query.y - self.support(hit.point)?.top;
        (-ABOVE_END - 2.0..=height + BELOW_END)
            .contains(&rise)
            .then_some(hit)
    }
}

fn terrain_under(sheets: &[Arc<Sheet>], cell: IVec2, point: Vec3) -> Option<f32> {
    sheets
        .iter()
        .flat_map(|sheet| sheet.faces(cell))
        .filter(|face| {
            face.up && face.height >= point.y - BELOW_END && face.height <= point.y + ABOVE_END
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

pub(crate) fn on_ground(
    cache: &MeshCache,
    snapshot: &NavSnapshot,
    terrain: &[TerrainChunk],
    points: &[Vec3],
    supported: bool,
) -> Option<bool> {
    let mut found = false;
    for &point in points {
        let sheets = cache.sheets(&reaching(terrain, point.xz(), point.xz()))?;
        let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
        found |= terrain_under(&sheets, cell, point)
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
            .is_none_or(|cell| (ground.heights.get(cell) - point.y).abs() > DRIFT)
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

fn walk(
    cache: &MeshCache,
    ground: &Ground,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    height: f32,
) -> Option<Route> {
    let storey = cache.storey(&ground.level, &[])?;
    let first = ground.end(&storey, start, height)?;
    let last = ground.end(&storey, finish, height)?;
    let body = ground.body(agent, height, false);
    let crossed = storey.walk(body, &first, &last)?;
    let end = |hit: &Hit| Corner {
        at: flat(hit.point),
        polygon: hit.polygon,
    };
    let corners = storey.trace(
        body,
        end(&first),
        end(&last),
        &crossed,
        [flat(first.point), flat(last.point)],
        [flat(first.point), flat(last.point)],
    );
    follow(ground, &storey, &[corners], agent)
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
    follow(ground, &storey, &legs, agent)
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

fn climb(air: &Air, window: Window, [start, finish]: [Vec3; 2]) -> Option<Route> {
    let stance = |point: Vec3| {
        let cell = IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
        footholds(air, cell)
            .filter(|face| face.height >= point.y - BELOW_END && face.height <= point.y + ABOVE_END)
            .map(|face| face.height)
            .reduce(f32::max)
            .map(|height| (cell.x, cell.y, height.to_bits()))
    };
    let (first, last) = (stance(start)?, stance(finish)?);
    let leap = air.agent.rate(JUMP);
    let mut best: BTreeMap<Stance, (u64, Stance)> = BTreeMap::from([(first, (0, first))]);
    let mut open = BinaryHeap::from([Reverse((0_u64, first))]);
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
            for face in footholds(air, to) {
                let rise = face.height - takeoff;
                if rise.abs() > JUMP_RISE as f32
                    || !air.clear(from, to, takeoff, face.height)
                    || !roomy(air, to, face.height)
                {
                    continue;
                }
                let next = (to.x, to.y, face.height.to_bits());
                let rate = air.agent.rate(face.material);
                let jumped = if rise > RISE { 4.0 * leap } else { 0.0 };
                let cost = spent + ((rate + jumped) * 100.0) as u64;
                if best.get(&next).is_none_or(|&(known, _)| cost < known) {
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

fn follow(ground: &Ground, storey: &Storey, legs: &[Vec<Vec2>], agent: &Agent) -> Option<Route> {
    let mut points = Vec::new();
    let mut supports = Vec::new();
    let mut actions = Vec::new();
    for (index, corners) in legs.iter().enumerate() {
        let limit = MAX_WAYPOINTS.checked_sub(points.len())?;
        let walked = corridor::subdivide(corners, agent.waypoint_spacing, limit, |point| {
            storey.stands(flat(point))
        })?;
        for (step, at) in walked.into_iter().enumerate() {
            let support = ground.support(at)?;
            points.push(Vec3::new(at.x, support.top, at.y));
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
