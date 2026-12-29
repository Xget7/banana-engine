mod cache;
mod corridor;
mod crossings;
mod ground;
mod leaps;
mod outline;
mod polygons;
mod raster;
mod regions;
mod seams;
mod storey;
mod tree;

use std::sync::{Arc, OnceLock};

use glam::{DVec2, IVec2, Vec2, Vec3};
use rustc_hash::FxHashMap;

use super::geometry::{Geometry, NavSnapshot, Support};
use super::modifiers::Modifier;
use super::search::Route;
use super::{Action, Agent};
use cache::{Built, LevelKey};
pub(crate) use cache::{MeshCache, Pins, Work};
use corridor::Corner;
use crossings::Steps;
pub(crate) use crossings::{Crossing, choose as choose_crossings};
pub(crate) use ground::{
    blocked as ground_blocked, cut_by_terrain, find_ramp_route, find_route as find_ground_route,
    on_ground, on_ramp,
};
use outline::NEIGHBORS;
use polygons::{Hit, Polygon};
use raster::{Area, Block, Grid, Rates, Solid, Window};
use storey::{Body, Storey};

pub(super) const TILE: i32 = 64;
const TILE_BORDER: i32 = 3;
const REACH: f32 = 64.0;
pub(super) const DEFAULT_RADIUS: f32 = 1.0;
const CORNER_MARGIN: f64 = 0.5;
const STEP: i32 = 1;
const THIN: f32 = 0.5;
const OPEN: u8 = u8::MAX;
const LEAST_CLEARANCE: f32 = 1.0;
const LOW_PORTAL: f32 = 2.0;
const CLEARANCE_SLACK: f32 = 1e-3;
const SMALL_REGION: usize = 20;
const JUMP_RISE: i32 = 6;
const JUMP_GAP: i32 = 10;
const MAX_CELLS: usize = 1 << 20;
const MAX_WAYPOINTS: usize = 20_000;
const MAX_OUTLINE: usize = 512;
const MAX_LEVELS: usize = 32;
const WORLD_EXTENT: f32 = 1e6;
const RINGS: [i32; 3] = [1, 3, 8];

pub(super) enum Outcome {
    Found(Route),
    Blocked,
    Unsupported,
}

struct Zone {
    block: Block,
    solid: bool,
    opening: bool,
    zone: u8,
}

impl Zone {
    fn marks(&self, top: i32) -> bool {
        if self.opening {
            return (0..=STEP).contains(&(self.block.bottom - top));
        }
        lies_on(&self.block, top)
            || !self.solid && (self.block.bottom..self.block.top).contains(&top)
    }
}

struct Scene {
    blocks: Vec<Block>,
    unknown: Vec<Block>,
    zones: Vec<Zone>,
    materials: FxHashMap<&'static str, u8>,
    rates: Rates,
    height: f32,
    tallest: f32,
}

struct Level {
    top: i32,
    areas: Grid<Area>,
    floor: Grid<bool>,
    walls: Grid<bool>,
    mesh: OnceLock<Option<Built>>,
}

impl Level {
    fn walkable(&self, cell: IVec2) -> bool {
        self.floor.get(cell) && !self.areas.get(cell).is_barred()
    }

    fn walkable_at(&self, index: usize) -> bool {
        self.floor.at(index) && !self.areas.at(index).is_barred()
    }
}

pub(super) fn find_route(
    snapshot: &NavSnapshot,
    (start, facing): (Vec3, Option<Vec3>),
    finish: Vec3,
    agent: &Agent,
    tallest: f32,
    cache: &MeshCache,
) -> Outcome {
    cache.begin();
    let Some(scene) = Scene::read(snapshot, agent, tallest) else {
        return Outcome::Unsupported;
    };
    for ring in RINGS {
        let window = around(start, finish, ring);
        if window.cells() > MAX_CELLS {
            break;
        }
        match scene.search(cache, window, (start, facing), finish, agent) {
            Attempt::Found(legs, storeys) => {
                return scene
                    .route(snapshot, &legs, &storeys, agent)
                    .map_or(Outcome::Unsupported, Outcome::Found);
            }
            Attempt::Blocked => return Outcome::Blocked,
            Attempt::Unsupported => return Outcome::Unsupported,
            Attempt::Clipped => {}
        }
    }
    Outcome::Unsupported
}

struct Leg {
    corners: Vec<Vec2>,
    storeys: [usize; 2],
}

enum Attempt {
    Found(Vec<Leg>, Vec<Arc<Storey>>),
    Blocked,
    Unsupported,
    Clipped,
}

fn around(start: Vec3, finish: Vec3, ring: i32) -> Window {
    let low = start.min(finish);
    let high = start.max(finish);
    let tile = |v: f32| (v / TILE as f32).floor() as i32;
    Window {
        lo: IVec2::new(tile(low.x) - ring, tile(low.z) - ring) * TILE,
        hi: IVec2::new(tile(high.x) + ring + 1, tile(high.z) + ring + 1) * TILE,
    }
}

fn lies_on(block: &Block, top: i32) -> bool {
    (0..=STEP).contains(&(block.top - top))
}

fn cell_of(point: DVec2) -> IVec2 {
    point.floor().as_ivec2()
}

fn corner_cells(corner: IVec2) -> impl Iterator<Item = IVec2> {
    [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
        .into_iter()
        .map(move |offset| corner - offset)
}

fn flat(point: Vec2) -> DVec2 {
    point.as_dvec2()
}

fn separation(block: &Block, query: Vec3, rise: f32) -> f32 {
    let p = Vec2::new(query.x, query.z);
    let near = p.clamp(block.lo.as_vec2(), block.hi.as_vec2());
    if near == p {
        return polygons::above(rise);
    }
    p.distance_squared(near) + rise * rise
}

impl Scene {
    fn read(snapshot: &NavSnapshot, agent: &Agent, tallest: f32) -> Option<Self> {
        let everywhere = Vec3::splat(WORLD_EXTENT);
        let mut scene = Self {
            blocks: Vec::new(),
            unknown: Vec::new(),
            zones: Vec::new(),
            materials: FxHashMap::default(),
            rates: Rates::default(),
            height: agent.height.floor().clamp(LEAST_CLEARANCE, OPEN.into()),
            tallest: agent.height.max(tallest),
        };
        for part in snapshot.parts_in_bounds(-everywhere, everywhere, 0) {
            match raster::solid(part)? {
                Solid::Block(block) => scene.blocks.push(block),
                Solid::Unknown(block) => scene.unknown.push(block),
            }
        }
        if !agent.costs.is_empty() {
            scene.zone(snapshot, agent)?;
        }
        scene.open(snapshot)?;
        Some(scene)
    }

    fn zone(&mut self, snapshot: &NavSnapshot, agent: &Agent) -> Option<()> {
        for block in &self.blocks {
            let rate = agent.rate(block.material);
            if !agent.costs.contains_key(block.material)
                || self.materials.contains_key(block.material)
            {
                continue;
            }
            let zone = if rate == 1.0 {
                self.rates.apart()?
            } else {
                self.rates.zone(rate)?
            };
            self.materials.insert(block.material, zone);
        }
        for modifier in snapshot.modifiers() {
            if let Some(label) = modifier.label() {
                self.zones.push(Zone {
                    block: raster::solid(modifier.part())?.block(),
                    solid: modifier.is_solid(),
                    opening: false,
                    zone: self.rates.zone(agent.rate(label))?,
                });
            }
        }
        Some(())
    }

    fn open(&mut self, snapshot: &NavSnapshot) -> Option<()> {
        for opening in snapshot.modifiers().iter().filter_map(Modifier::opening) {
            self.zones.push(Zone {
                block: raster::solid(opening)?.block(),
                solid: false,
                opening: true,
                zone: self.rates.apart()?,
            });
        }
        Some(())
    }

    fn paint(&self, areas: &mut Grid<Area>, top: i32) {
        let mut mark = |block: &Block, zone: u8| {
            for cell in block.cells(areas.window) {
                let area = areas.get(cell);
                if area.is_floor() {
                    areas.set(cell, Area { zone, ..area });
                }
            }
        };
        if !self.materials.is_empty() {
            for level in top..=top + STEP {
                for block in self.blocks.iter().rev().filter(|block| block.top == level) {
                    let zone = self.materials.get(block.material).copied();
                    mark(block, zone.unwrap_or_default());
                }
            }
        }
        for zone in self.zones.iter().rev().filter(|zone| zone.marks(top)) {
            mark(&zone.block, zone.zone);
        }
    }

    fn obstructs(&self, block: &Block, top: i32) -> bool {
        block.top - top > STEP && ((block.bottom - top) as f32) < self.height
    }

    fn key(&self, window: Window, top: i32) -> LevelKey {
        let inside =
            |block: &Block| block.lo.cmplt(window.hi).all() && block.hi.cmpgt(window.lo).all();
        LevelKey {
            window,
            top,
            height: self.height.to_bits(),
            tallest: self.tallest.to_bits(),
            painted: !self.materials.is_empty(),
            blocks: self
                .blocks
                .iter()
                .filter(|block| inside(block))
                .map(|&block| {
                    let zone = self.materials.get(block.material).copied();
                    (block, zone.unwrap_or_default())
                })
                .collect(),
            zones: self
                .zones
                .iter()
                .filter(|zone| inside(&zone.block))
                .map(|zone| (zone.block, zone.marks(top), zone.zone))
                .collect(),
        }
    }

    fn level(&self, cache: &MeshCache, window: Window, top: i32) -> Arc<Level> {
        cache.level(self.key(window, top), || self.raster(window, top))
    }

    fn raster(&self, window: Window, top: i32) -> Level {
        let mut areas = Grid::new(window);
        let mut floor = Grid::new(window);
        let mut walls = Grid::new(window);
        for block in self.blocks.iter().filter(|block| block.top == top) {
            for cell in block.cells(window) {
                areas.set(
                    cell,
                    Area {
                        clearance: OPEN,
                        zone: 0,
                    },
                );
                floor.set(cell, true);
            }
        }
        for block in self.blocks.iter().filter(|block| block.top - top > STEP) {
            let clearance = (block.bottom - top).max(0);
            if clearance as f32 >= self.tallest {
                continue;
            }
            let clearance = u8::try_from(clearance).unwrap_or(OPEN);
            for cell in block.cells(window) {
                let area = areas.get(cell);
                areas.set(
                    cell,
                    Area {
                        clearance: area.clearance.min(clearance),
                        ..area
                    },
                );
            }
        }
        for block in self
            .blocks
            .iter()
            .filter(|block| self.obstructs(block, top))
        {
            for cell in block.cells(window) {
                floor.set(cell, false);
                walls.set(cell, true);
            }
        }
        self.paint(&mut areas, top);
        Level {
            top,
            areas,
            floor,
            walls,
            mesh: OnceLock::new(),
        }
    }

    fn others(&self, cache: &MeshCache, window: Window, top: i32) -> Vec<(i32, Arc<Level>)> {
        let mut tops: Vec<i32> = self
            .blocks
            .iter()
            .filter(|block| block.top != top && block.cells(window).next().is_some())
            .map(|block| block.top)
            .collect();
        tops.sort_unstable();
        tops.dedup();
        tops.into_iter()
            .filter_map(|top| {
                let level = self.level(cache, window, top);
                cache.built(&level)?;
                Some((top, level))
            })
            .collect()
    }

    fn levels(&self, window: Window, query: Vec3) -> Option<Vec<(f32, i32)>> {
        let mut levels: Vec<(f32, i32)> = Vec::new();
        for block in &self.blocks {
            let rise = query.y - block.top as f32;
            if rise.abs() > REACH || block.cells(window).next().is_none() {
                continue;
            }
            let distance = separation(block, query, rise);
            match levels.iter_mut().find(|(_, top)| *top == block.top) {
                Some(known) => known.0 = known.0.min(distance),
                None => levels.push((distance, block.top)),
            }
        }
        levels.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        (levels.len() <= MAX_LEVELS).then_some(levels)
    }

    fn level_of(&self, cache: &MeshCache, window: Window, query: Vec3) -> Option<(f32, i32)> {
        let mut best: Option<(f32, i32)> = None;
        let p = Vec2::new(query.x, query.z);
        for (bound, top) in self.levels(window, query)? {
            if best.is_some_and(|(distance, _)| bound >= distance) {
                break;
            }
            let level = self.level(cache, window, top);
            let floor = &level.floor;
            let rise = query.y - top as f32;
            let distance = if floor.get(p.floor().as_ivec2()) {
                Some(polygons::above(rise))
            } else {
                window
                    .iter()
                    .filter(|&cell| floor.get(cell))
                    .map(|cell| {
                        let near = p.clamp(cell.as_vec2(), (cell + 1).as_vec2());
                        p.distance_squared(near) + rise * rise
                    })
                    .min_by(f32::total_cmp)
            };
            if let Some(distance) = distance
                && best.is_none_or(|(least, _)| distance < least)
            {
                best = Some((distance, top));
            }
        }
        best
    }

    fn search(
        &self,
        cache: &MeshCache,
        window: Window,
        (start, facing): (Vec3, Option<Vec3>),
        finish: Vec3,
        agent: &Agent,
    ) -> Attempt {
        let (Some(from), Some(to)) = (
            self.level_of(cache, window, start),
            self.level_of(cache, window, finish),
        ) else {
            return Attempt::Unsupported;
        };
        let top = from.1;
        let level = self.level(cache, window, top);
        let Some(storey) = cache.storey(&level, &self.others(cache, window, top)) else {
            return Attempt::Unsupported;
        };
        let Some(first) = storey.nearest(start, self.height) else {
            return Attempt::Unsupported;
        };
        if self.unknown_nearer(start, first.distance) || self.unknown_nearer(finish, to.0) {
            return Attempt::Unsupported;
        }
        let shared = storey.component(&first);
        let reached: &Grid<bool> = &shared;
        if self.irregular(reached, &storey.level)
            || agent.can_jump && self.raised(reached, &storey.polygons, top)
        {
            return Attempt::Unsupported;
        }
        let clipped = window
            .border()
            .any(|cell| reached.get(cell) && self.extends(cell, window, top));
        let jumps = agent.can_jump && self.jumpable(reached, &storey.level);
        let no_route = if clipped && !jumps {
            Attempt::Clipped
        } else if agent.can_jump {
            Attempt::Unsupported
        } else {
            Attempt::Blocked
        };
        let strides = self.strides(reached, &storey.level);
        let drops = jumps
            && agent.costs.is_empty()
            && (to.1 - top).abs() <= JUMP_RISE
            && self.stacked(
                if to.1 > top { finish } else { start },
                top.max(to.1),
                top.min(to.1),
            );
        if to.1 != top && !drops && !(strides && (to.1 - top).abs() == leaps::SEAM_STEP) {
            return no_route;
        }
        let body = self.body(agent);
        let toward = |hit: &Hit| flat(facing.map_or(hit.point, |from| Vec2::new(from.x, from.z)));
        if jumps || strides {
            let held = (storey, reached.clone());
            return match self.vault(cache, held, (first, toward(&first)), (finish, to.1), body) {
                Attempt::Blocked if clipped => Attempt::Clipped,
                attempt => attempt,
            };
        }
        let Some(last) = storey.nearest(finish, self.height) else {
            return no_route;
        };
        if first.point.distance_squared(last.point) < 1e-8 {
            return Attempt::Unsupported;
        }
        let steps = Steps::new(&self.blocks, &storey.level);
        let Some(crossed) = storey.walk(body, [&first, &last], |at| steps.rise(at)) else {
            return no_route;
        };
        let end = |hit: &Hit| Corner {
            at: flat(hit.point),
            polygon: hit.polygon,
        };
        let leg = Leg {
            corners: storey.trace(
                body,
                end(&first),
                end(&last),
                &crossed,
                [toward(&first), flat(last.point)],
                [flat(first.point), flat(last.point)],
            ),
            storeys: [0, 0],
        };
        Attempt::Found(vec![leg], vec![storey])
    }

    fn body(&self, agent: &Agent) -> Body<'_> {
        Body {
            height: self.height,
            radius: if agent.radius_explicit {
                agent.radius
            } else {
                DEFAULT_RADIUS
            },
            jumps: agent.can_jump,
            leap: agent.jump_rate(),
            rates: &self.rates,
        }
    }

    fn stacked(&self, query: Vec3, high: i32, low: i32) -> bool {
        let cell = IVec2::new(query.x.floor() as i32, query.z.floor() as i32);
        self.blocks
            .iter()
            .any(|block| block.top == high && block.bottom <= low && block.covers(cell))
    }

    fn uneven(&self, storey: &Storey, reached: &Grid<bool>) -> bool {
        self.irregular(reached, &storey.level)
            || self.raised(reached, &storey.polygons, storey.level.top)
    }

    fn walled(&self, cell: IVec2, top: i32) -> bool {
        self.blocks
            .iter()
            .any(|block| self.obstructs(block, top) && block.covers(cell))
    }

    fn unknown_nearer(&self, query: Vec3, distance: f32) -> bool {
        self.unknown.iter().any(|block| {
            let rise = query.y - query.y.clamp(block.bottom as f32, block.top as f32);
            separation(block, query, rise) <= distance
        })
    }

    fn extends(&self, cell: IVec2, window: Window, top: i32) -> bool {
        NEIGHBORS.into_iter().any(|step| {
            let next = cell + step;
            window.index(next).is_none()
                && !self.walled(next, top)
                && self
                    .blocks
                    .iter()
                    .any(|block| block.top == top && block.covers(next))
        })
    }

    fn touching(&self, reached: &Grid<bool>, block: &Block) -> bool {
        let around = Window {
            lo: (block.lo - 1).max(reached.window.lo),
            hi: (block.hi + 1).min(reached.window.hi),
        };
        around.iter().any(|cell| {
            reached.get(cell)
                && (block.covers(cell)
                    || NEIGHBORS.into_iter().any(|step| block.covers(cell + step)))
        })
    }

    fn irregular(&self, reached: &Grid<bool>, level: &Level) -> bool {
        let top = level.top;
        let beside =
            |block: &Block| block.top >= top - STEP && ((block.bottom - top) as f32) < self.height;
        self.unknown
            .iter()
            .any(|block| beside(block) && self.touching(reached, block))
            || self.blocks.iter().any(|block| match block.top - top {
                -1 => self.touching(reached, block),
                1 => {
                    !self.painted(block, top)
                        && self.touching(reached, block)
                        && self.climbs(reached, level, block)
                }
                _ => false,
            })
    }

    fn painted(&self, block: &Block, top: i32) -> bool {
        self.materials.contains_key(block.material) || block.surface - top as f32 <= THIN
    }

    fn climbs(&self, reached: &Grid<bool>, level: &Level, step: &Block) -> bool {
        step.cells(reached.window).any(|cell| {
            !reached.get(cell) && !level.walls.get(cell)
                || NEIGHBORS.into_iter().any(|side| {
                    self.blocks.iter().any(|block| {
                        (block.top - step.top).abs() == STEP
                            && block.top != level.top
                            && block.covers(cell + side)
                    })
                })
        })
    }

    fn raised(&self, reached: &Grid<bool>, polygons: &[Polygon], top: i32) -> bool {
        let steps: Vec<&Block> = self
            .blocks
            .iter()
            .filter(|block| block.top - top == STEP && !self.painted(block, top))
            .collect();
        !steps.is_empty()
            && polygons
                .iter()
                .flat_map(|polygon| &polygon.corners)
                .any(|&corner| {
                    corner_cells(corner).any(|cell| reached.get(cell))
                        && corner_cells(corner)
                            .any(|cell| steps.iter().any(|block| block.covers(cell)))
                })
    }

    fn jumpable(&self, reached: &Grid<bool>, level: &Level) -> bool {
        let top = level.top;
        self.blocks.iter().any(|block| {
            block.top != top
                && (block.top - top).abs() <= JUMP_RISE
                && ((block.bottom - top) as f32) < self.height
                && self.touching(reached, block)
        }) || gapped(reached, &level.floor, &level.walls)
    }

    fn strides(&self, reached: &Grid<bool>, level: &Level) -> bool {
        let tile = |cell: IVec2| cell.div_euclid(IVec2::splat(TILE));
        let steps: Vec<&Block> = self
            .blocks
            .iter()
            .filter(|block| (block.top - level.top).abs() == leaps::SEAM_STEP)
            .collect();
        !steps.is_empty()
            && reached.window.iter().any(|cell| {
                reached.get(cell)
                    && NEIGHBORS.into_iter().any(|step| {
                        let next = cell + step;
                        tile(next) != tile(cell)
                            && !level.floor.get(next)
                            && steps.iter().any(|block| block.covers(next))
                    })
            })
    }

    fn surface(&self, point: Vec3, top: i32) -> Option<Support> {
        let cell = cell_of(DVec2::new(point.x.into(), point.z.into()));
        corner_cells(cell)
            .find_map(|cell| {
                self.blocks
                    .iter()
                    .find(|block| block.top == top && block.covers(cell))
            })
            .or_else(|| {
                let spot = Vec2::new(point.x, point.z);
                self.blocks
                    .iter()
                    .filter(|block| block.top == top)
                    .min_by(|a, b| a.distance(spot).total_cmp(&b.distance(spot)))
            })
            .map(|block| Support {
                top: block.surface,
                material: block.material,
                shaped: None,
            })
    }

    fn raised_at(&self, corner: IVec2, top: i32) -> i32 {
        self.blocks
            .iter()
            .filter(|block| (0..=STEP).contains(&(block.top - top)))
            .filter(|block| corner.cmpge(block.lo).all() && corner.cmple(block.hi).all())
            .map(|block| block.top - top)
            .max()
            .unwrap_or(0)
    }

    fn route(
        &self,
        snapshot: &NavSnapshot,
        legs: &[Leg],
        storeys: &[Arc<Storey>],
        agent: &Agent,
    ) -> Option<Route> {
        let spacing = agent.waypoint_spacing;
        let mut points = Vec::new();
        let mut tops = Vec::new();
        let mut actions = Vec::new();
        for (index, leg) in legs.iter().enumerate() {
            let [from, to] = leg.storeys.map(|storey| &storeys[storey]);
            let limit = MAX_WAYPOINTS.checked_sub(points.len())?;
            let walked = corridor::subdivide(
                &leg.corners,
                spacing,
                limit,
                |point| from.stands(flat(point)),
                |_| 0.0,
            )?;
            if leg.storeys[0] != leg.storeys[1] && walked.len() != leg.corners.len() {
                return None;
            }
            let last = walked.len().checked_sub(1)?;
            for (step, at) in walked.into_iter().enumerate() {
                let top = if step == last { to } else { from }.level.top;
                let surface = self.surface(Vec3::new(at.x, top as f32, at.y), top)?;
                points.push(Vec3::new(at.x, surface.top, at.y));
                tops.push(top);
                actions.push(if index > 0 && step == 0 {
                    Action::Jump
                } else {
                    Action::Walk
                });
            }
        }
        let world = Geometry::read_snapshot(snapshot, &points, agent, REACH);
        let mut supports: Vec<Option<Support>> = points
            .iter()
            .zip(tops.iter().copied())
            .map(|(&point, top)| {
                world
                    .support(point)
                    .filter(|support| support.top.ceil() as i32 == top)
                    .or_else(|| self.surface(point, top))
            })
            .collect();
        let cost = super::search::path_length(&points);
        for (index, point) in points.iter_mut().enumerate() {
            let top = tops[index];
            let storey = storeys
                .iter()
                .find(|storey| storey.level.top == top)
                .unwrap_or(&storeys[legs[0].storeys[0]]);
            let spot = Vec2::new(point.x, point.z);
            if let Some(rise) =
                polygons::height(&storey.polygons, spot, |at| self.raised_at(at, top))
            {
                point.y = top as f32 + rise;
                if let Some(Some(support)) = supports.get_mut(index) {
                    support.shaped = Some(point.y);
                }
            }
        }
        Some(Route {
            points,
            supports,
            actions,
            cost,
        })
    }
}

fn masses(walls: &Grid<bool>) -> Grid<u32> {
    let mut masses = Grid::new(walls.window);
    let mut count = 0;
    for start in walls.window.iter() {
        if !walls.get(start) || masses.get(start) != 0 {
            continue;
        }
        count += 1;
        masses.set(start, count);
        let mut pending = vec![start];
        while let Some(cell) = pending.pop() {
            for next in corner_cells(cell + 1)
                .chain(corner_cells(cell))
                .chain([cell + IVec2::new(1, -1), cell + IVec2::new(-1, 1)])
            {
                if walls.get(next) && masses.get(next) == 0 {
                    masses.set(next, count);
                    pending.push(next);
                }
            }
        }
    }
    masses
}

fn gapped(reached: &Grid<bool>, floor: &Grid<bool>, walls: &Grid<bool>) -> bool {
    reached.window.iter().any(|cell| {
        reached.get(cell)
            && NEIGHBORS.into_iter().any(|step| {
                let next = cell + step;
                !floor.get(next)
                    && !walls.get(next)
                    && (2..=JUMP_GAP).any(|n| floor.get(cell + step * n))
            })
    })
}

fn component(polygons: &[Polygon], regions: &Grid<u32>, hit: &Hit) -> Option<IVec2> {
    let polygon = polygons.get(hit.polygon)?;
    let count = polygon.corners.len() as f64;
    let middle = polygon
        .corners
        .iter()
        .map(|corner| corner.as_dvec2())
        .sum::<DVec2>()
        / count;
    let cell = cell_of(middle);
    corner_cells(cell).find(|&cell| regions.get(cell) != 0)
}

fn flood(level: &Level, reached: &mut Grid<bool>, start: IVec2) -> Vec<IVec2> {
    let window = reached.window;
    let width = (window.hi.x - window.lo.x).max(0) as usize;
    let mut cells = vec![start];
    reached.set(start, true);
    let mut next = 0;
    while let Some(&cell) = cells.get(next) {
        next += 1;
        let Some(at) = window.index(cell) else {
            continue;
        };
        let around = [
            (cell.x > window.lo.x, at.wrapping_sub(1)),
            (cell.y + 1 < window.hi.y, at + width),
            (cell.x + 1 < window.hi.x, at + 1),
            (cell.y > window.lo.y, at.wrapping_sub(width)),
        ];
        for (step, (inside, beside)) in NEIGHBORS.into_iter().zip(around) {
            if inside && !reached.at(beside) && level.walkable_at(beside) {
                reached.set_at(beside, true);
                cells.push(cell + step);
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rook_dom::Dom;
    use rook_physics::Physics;
    use rook_types::{CFrame, Value, Vector3};

    use super::MeshCache;
    use crate::geometry::NavSnapshot;
    use crate::{Action, Agent, search};

    fn block(dom: &mut Dom, center: Vec3, size: Vec3) {
        let workspace = dom.get_service("Workspace").unwrap();
        let id = dom.create_by_name("Part").unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(CFrame::from_position(center)))
            .unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "Anchored", Value::Bool(true))
            .unwrap();
        dom.set_parent(id, Some(workspace)).unwrap();
    }

    #[test]
    fn a_kept_mesh_builds_only_the_tiles_a_moved_wall_changed() {
        let mut dom = Dom::new();
        block(
            &mut dom,
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(300.0, 1.0, 300.0),
        );
        block(
            &mut dom,
            Vec3::new(0.0, 4.0, 10.0),
            Vec3::new(2.0, 8.0, 40.0),
        );
        let workspace = dom.get_service("Workspace").unwrap();
        let wall = *dom.children(workspace).last().unwrap();
        let cache = MeshCache::default();
        let agent = Agent {
            can_jump: false,
            waypoint_spacing: f32::INFINITY,
            ..Agent::default()
        };
        let route = |dom: &Dom| {
            search::find_path_snapshot(
                &NavSnapshot::capture(dom),
                Vec3::new(-24.0, 3.0, 0.0),
                Vec3::new(24.0, 3.0, 0.0),
                &agent,
                agent.height,
                &cache,
                &[],
            )
            .expect("a route")
            .points
        };

        let first = route(&dom);
        let built = cache.built_tiles();
        assert_eq!(route(&dom), first);
        assert_eq!(cache.built_tiles(), built);

        let moved = CFrame::from_position(Vec3::new(0.0, 4.0, -10.0));
        dom.set_property_by_name(wall, "CFrame", Value::CFrame(moved))
            .unwrap();
        let after = route(&dom);
        assert!(first.iter().any(|point| point.z < -10.0));
        assert!(after.iter().any(|point| point.z > 10.0));
        assert!(cache.built_tiles() > built && cache.built_tiles() < 2 * built);
    }

    #[test]
    fn waypoints_beside_a_refused_patch_take_their_height_from_the_polygon_corners() {
        let base = Vec3::new(-2400.0, 700.0, 4880.0);
        let at = |x, y, z| base + Vec3::new(x, y, z);
        let mut dom = Dom::new();
        block(&mut dom, at(0.0, -0.5, 0.0), Vec3::new(90.0, 1.0, 60.0));
        block(&mut dom, at(-20.0, 0.05, 0.0), Vec3::new(16.0, 0.1, 24.0));
        let workspace = dom.get_service("Workspace").unwrap();
        let patch = *dom.children(workspace).last().unwrap();
        let material = rook_reflection::database()
            .enum_by_name("Material")
            .unwrap();
        let grass = Value::Enum(material.item_value("Grass").unwrap());
        dom.set_property_by_name(patch, "Material", grass).unwrap();
        let agent = Agent {
            radius: 1.0,
            radius_explicit: true,
            waypoint_spacing: f32::INFINITY,
            costs: [("Grass".to_string(), f32::INFINITY)].into(),
            ..Agent::default()
        };

        let route = search::find_path(
            &dom,
            &mut Physics::new(),
            at(-20.0, 0.0, 0.0),
            at(20.0, 0.0, 0.0),
            &agent,
        )
        .expect("a route");

        let studio = [
            (-28.0, 1.0, 0.0),
            (-29.06, 0.73, -13.06),
            (-11.73, 0.63, -13.48),
            (20.0, 0.27, 0.0),
        ];
        assert_eq!(route.points.len(), studio.len());
        for (point, (x, y, z)) in route.points.iter().zip(studio) {
            assert!(point.distance(at(x, y, z)) < 0.01, "{}", *point - base);
        }
    }

    #[test]
    fn a_patch_and_a_jump_are_left_at_the_costs_studio_leaves_them() {
        let grass = Vec3::new(3600.0, 300.0, -3420.0);
        let gap = Vec3::new(3600.0, 300.0, -2340.0);
        let blocks = |dom: &mut Dom, base: Vec3, parts: &[([f32; 3], [f32; 3])]| {
            for &(center, size) in parts {
                block(dom, base + Vec3::from(center), Vec3::from(size));
            }
        };
        let mut dom = Dom::new();
        let parts = [
            ([-20.0, -1.0, 0.0], [36.0, 2.0, 60.0]),
            ([20.0, -1.0, 0.0], [36.0, 2.0, 60.0]),
            ([0.0, -1.0, 20.0], [4.0, 2.0, 8.0]),
        ];
        blocks(&mut dom, gap, &parts);
        let parts = [
            ([0.0, -0.5, 0.0], [80.0, 1.0, 80.0]),
            ([0.0, 0.05, 0.0], [4.0, 0.1, 16.0]),
        ];
        blocks(&mut dom, grass, &parts);
        let workspace = dom.get_service("Workspace").unwrap();
        let patch = *dom.children(workspace).last().unwrap();
        let material = rook_reflection::database()
            .enum_by_name("Material")
            .unwrap();
        let green = Value::Enum(material.item_value("Grass").unwrap());
        dom.set_property_by_name(patch, "Material", green).unwrap();
        for (base, area, reach, cost, over) in [
            (grass, "Grass", 20.0, 15.888, true),
            (grass, "Grass", 20.0, 15.95, false),
            (gap, "Jump", 30.0, 7.0, true),
            (gap, "Jump", 30.0, 9.0, false),
        ] {
            let agent = Agent {
                can_jump: area == "Jump",
                waypoint_spacing: f32::INFINITY,
                costs: [(area.to_string(), cost)].into(),
                ..Agent::default()
            };
            let [start, finish] = [-reach, reach].map(|x| base + Vec3::new(x, 0.0, 0.5));
            let route =
                search::find_path(&dom, &mut Physics::new(), start, finish, &agent).unwrap();
            let straight = (route.points.iter()).all(|point| (point.z - base.z).abs() < 7.0);
            assert_eq!(straight, over, "{area} {cost}");
        }
    }

    #[test]
    fn a_start_or_finish_inside_a_box_is_on_its_top_and_jumps_down() {
        let base = Vec3::new(-4400.0, 900.0, -4000.0);
        let at = |x, y, z| base + Vec3::new(x, y, z);
        let mut dom = Dom::new();
        block(&mut dom, at(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 40.0));
        block(&mut dom, at(-20.0, 3.0, 0.0), Vec3::new(4.0, 6.0, 4.0));
        let (inside, open) = (at(-20.0, 0.0, 0.0), at(20.0, 0.0, 0.0));
        let down = [
            (at(-20.0, 6.0, 0.0), Action::Walk),
            (at(-19.0, 6.0, 0.5), Action::Walk),
            (at(-16.0, 0.0, 0.5), Action::Jump),
            (open, Action::Walk),
        ];
        let up = [
            (open, Action::Walk),
            (at(-16.0, 0.0, 0.5), Action::Walk),
            (at(-19.0, 6.0, 0.5), Action::Jump),
            (at(-20.0, 6.0, 0.0), Action::Walk),
        ];
        let agent = Agent {
            waypoint_spacing: f32::INFINITY,
            ..Agent::default()
        };
        for (from, to, expected) in [(inside, open, down), (open, inside, up)] {
            let route =
                search::find_path(&dom, &mut Physics::new(), from, to, &agent).expect("a route");
            let found: Vec<_> = route.points.into_iter().zip(route.actions).collect();
            assert_eq!(found, expected);
        }
    }
}
