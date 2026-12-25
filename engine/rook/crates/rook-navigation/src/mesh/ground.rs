use std::sync::{Arc, OnceLock};

use glam::{IVec2, Vec2, Vec3, Vec3Swizzles};
use rook_physics::{TerrainChunk, TerrainTriangle};

use super::cache::MeshCache;
use super::corridor::{self, Corner};
use super::outline::NEIGHBORS;
use super::polygons::Hit;
use super::raster::{Area, Block, Grid, Rates, Window};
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

impl Sheet {
    pub(super) fn read(chunk: &TerrainChunk) -> Self {
        let triangles = chunk.triangles();
        let mut corners = triangles
            .iter()
            .flat_map(|triangle| triangle.corners)
            .map(Vec3Swizzles::xz);
        let Some(first) = corners.next() else {
            return Self::default();
        };
        let (low, high) = corners.fold((first, first), |(low, high), corner| {
            (low.min(corner), high.max(corner))
        });
        let origin = low.floor().as_ivec2();
        let size = high.floor().as_ivec2() - origin + 1;
        let mut found = Vec::new();
        for triangle in &triangles {
            add(triangle, |cell, face| {
                let at = cell - origin;
                found.push(((at.y * size.x + at.x) as usize, face));
            });
        }
        let mut starts = vec![0_u32; (size.x * size.y) as usize + 1];
        for &(at, _) in &found {
            starts[at + 1] += 1;
        }
        for at in 1..starts.len() {
            starts[at] += starts[at - 1];
        }
        let mut next = starts.clone();
        let mut faces = found
            .first()
            .map_or_else(Vec::new, |&(_, face)| vec![face; found.len()]);
        for (at, face) in found {
            faces[next[at] as usize] = face;
            next[at] += 1;
        }
        Self {
            origin,
            size,
            starts,
            faces,
        }
    }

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

#[derive(PartialEq)]
pub(super) struct GroundKey {
    window: Window,
    height: u32,
    layer: i32,
    chunks: Vec<TerrainChunk>,
    blocks: Vec<(Block, bool)>,
    costs: Vec<(String, u32)>,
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

impl Ground {
    fn raster(key: &GroundKey, sheets: &[Arc<Sheet>], agent: &Agent) -> Option<Self> {
        let window = key.window;
        let mut areas = Grid::<Area>::new(window);
        let mut floor = Grid::<bool>::new(window);
        let mut walls = Grid::<bool>::new(window);
        let mut heights = Grid::<f32>::new(window);
        let mut materials = Grid::<u8>::new(window);
        let mut names: Vec<&'static str> = Vec::new();
        let mut zones: Vec<u8> = Vec::new();
        let mut rates = Rates::default();
        let mut faces = Vec::new();
        for cell in window.iter() {
            faces.clear();
            for sheet in sheets {
                faces.extend_from_slice(sheet.faces(cell));
            }
            let column = column(&mut faces, &key.blocks, cell, key);
            let Some(face) = column.walk.filter(|face| !face.steep) else {
                walls.set(cell, column.blocked);
                continue;
            };
            let name = match names.iter().position(|&name| name == face.material) {
                Some(at) => at,
                None => {
                    let rate = agent.rate(face.material);
                    zones.push(if rate == 1.0 { 0 } else { rates.zone(rate)? });
                    names.push(face.material);
                    names.len() - 1
                }
            };
            floor.set(cell, true);
            areas.set(
                cell,
                Area {
                    clearance: OPEN,
                    zone: zones[name],
                },
            );
            heights.set(cell, face.height);
            materials.set(cell, u8::try_from(name).ok()?);
        }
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
        Some(Self {
            level: Arc::new(Level {
                top: 0,
                areas,
                floor,
                walls,
                mesh: OnceLock::new(),
            }),
            heights,
            materials,
            names,
            rates,
        })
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

fn stands_on_terrain(sheets: &[Arc<Sheet>], end: Vec3) -> bool {
    let cell = IVec2::new(end.x.floor() as i32, end.z.floor() as i32);
    sheets.iter().any(|sheet| {
        sheet.faces(cell).iter().any(|face| {
            face.up && face.height >= end.y - BELOW_END && face.height <= end.y + ABOVE_END
        })
    })
}

pub(crate) fn find_route(
    snapshot: &NavSnapshot,
    terrain: &[TerrainChunk],
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    cache: &MeshCache,
) -> Option<Outcome> {
    if terrain.is_empty() {
        return None;
    }
    if !on_ground(cache, terrain, start, finish) {
        return None;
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
    let sheets = cache.sheets(&chunks);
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
    cache.ground(key, |key| Ground::raster(key, &sheets, agent))
}

fn reaching(terrain: &[TerrainChunk], min: Vec2, max: Vec2) -> Vec<&TerrainChunk> {
    terrain
        .iter()
        .filter(|chunk| chunk.reaches(min, max))
        .collect()
}

pub(crate) fn on_ground(
    cache: &MeshCache,
    terrain: &[TerrainChunk],
    start: Vec3,
    finish: Vec3,
) -> bool {
    [start, finish].into_iter().any(|end| {
        let sheets = cache.sheets(&reaching(terrain, end.xz(), end.xz()));
        stands_on_terrain(&sheets, end)
    })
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
