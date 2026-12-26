use std::sync::{Arc, OnceLock};

use glam::{IVec2, Vec2, Vec3, Vec3Swizzles};
use rook_physics::{TerrainChunk, TerrainTriangle};

use super::cache::MeshCache;
use super::corridor::{self, Corner};
use super::outline::NEIGHBORS;
use super::polygons::Hit;
use super::raster::{self, Area, Block, Grid, Rates, Solid, Window};
use super::storey::{Body, Storey};
use super::{
    DEFAULT_RADIUS, Level, MAX_WAYPOINTS, OPEN, Outcome, Scene, around, cell_of, corner_cells, flat,
};
use crate::geometry::{NavSnapshot, Support};
use crate::search::{Route, path_length};
use crate::{Action, Agent, JUMP};

const WALKABLE: f32 = 0.64;
const RISE: f32 = 1.3;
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

#[derive(Clone, Copy)]
struct Face {
    height: f32,
    up: bool,
    steep: bool,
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
        };
        Some((self.key.clone(), ground))
    }
}

impl Ground {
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
    let Some(ground) = over(cache, &scene, terrain, window, first.y, agent) else {
        return open;
    };
    let lost = |point: Vec3| {
        ground
            .floor_at(point.xz())
            .filter(|&cell| ground.level.walkable(cell))
            .is_none_or(|cell| (ground.heights.get(cell) - point.y).abs() > DRIFT)
    };
    (0..points.len())
        .map(|i| {
            let (from, to) = (points[i.saturating_sub(1)], points[i]);
            let samples = (from.distance(to) / SAMPLE).ceil().max(1.0) as usize;
            (0..=samples).any(|n| lost(from.lerp(to, n as f32 / samples as f32)))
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
    let radius = if agent.radius_explicit {
        agent.radius
    } else {
        DEFAULT_RADIUS
    };
    let body = Body {
        height,
        radius,
        jumps: false,
        leap: agent.rate(JUMP),
        rates: &ground.rates,
    };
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
    let walked = corridor::subdivide(&corners, agent.waypoint_spacing, MAX_WAYPOINTS, |point| {
        storey.stands(flat(point))
    })?;
    let mut points = Vec::with_capacity(walked.len());
    let mut supports = Vec::with_capacity(walked.len());
    for at in walked {
        let support = ground.support(at)?;
        points.push(Vec3::new(at.x, support.top, at.y));
        supports.push(Some(support));
    }
    let cost = path_length(&points);
    let actions = vec![Action::Walk; points.len()];
    Some(Route {
        points,
        supports,
        actions,
        cost,
    })
}
