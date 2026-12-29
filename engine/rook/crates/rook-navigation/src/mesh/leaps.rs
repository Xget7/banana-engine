use std::sync::{Arc, Weak};

use glam::{DVec2, IVec2, Vec2, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::cache::MeshCache;
use super::corridor::{self, Corner, Portal, Step};
use super::outline::NEIGHBORS;
use super::polygons::{Hit, Link};
use super::raster::{Area, Block, Grid, Window};
use super::storey::{Body, Storey, middle};
use super::{Attempt, JUMP_RISE, Leg, MAX_LEVELS, Scene, TILE, flat, flood};
use crate::JUMP_COST;

pub(super) const HOP_WALL: i32 = 4;
pub(super) const HOP_GAP: i32 = 6;
pub(super) const HOP_HEADROOM: f32 = 7.0;
const HOP_WEIGHT: f32 = 1.0;
const CLIMB_WEIGHT: f32 = 2.75 / JUMP_COST;
const DROP_WEIGHT: f32 = 5.0 / JUMP_COST;
const LEAST_MOUNT: i32 = 2;
pub(super) const SEAM_STEP: i32 = 2;
const EDGE_INSET: f32 = 0.5;
const ON_MESH: f32 = 1e-3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Place {
    storey: usize,
    polygon: usize,
}

#[derive(Clone, Copy, Debug)]
struct End {
    place: Place,
    at: Vec3,
}

#[derive(Clone, Copy)]
struct Stop {
    place: Place,
    at: DVec2,
    shown: DVec2,
    facing: DVec2,
}

#[derive(Clone, Copy, Debug)]
struct Leap {
    ends: [End; 2],
    toward: Vec2,
    mount: bool,
    shut: [bool; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    Polygon(Place, u8),
    Leap(usize, bool),
}

#[derive(Clone, Copy, Debug)]
enum Via {
    Portal(Link),
    Stride(Link),
    TakeOff,
    Land,
}

#[derive(Clone, Copy)]
struct Edge {
    storey: usize,
    cell: IVec2,
    step: IVec2,
}

struct Network {
    storeys: Vec<Arc<Storey>>,
    jumps: Arc<Jumps>,
}

struct Jumps {
    leaps: Vec<Leap>,
    exits: FxHashMap<Place, Vec<(usize, bool)>>,
    strides: FxHashMap<Place, Vec<(Place, Link)>>,
}

impl From<&(usize, Hit)> for Place {
    fn from(&(storey, ref hit): &(usize, Hit)) -> Self {
        Self {
            storey,
            polygon: hit.polygon,
        }
    }
}

impl End {
    fn flat(&self) -> DVec2 {
        flat(Vec2::new(self.at.x, self.at.z))
    }
}

impl Leap {
    fn end(&self, back: bool) -> End {
        self.ends[usize::from(back)]
    }

    fn takeoff(&self, back: bool, radius: f32) -> DVec2 {
        let away = if back { self.toward } else { -self.toward };
        let reach = if self.mount && back {
            EDGE_INSET
        } else {
            radius + EDGE_INSET
        };
        flat(away * reach)
    }

    fn landing(&self, back: bool, radius: f32) -> DVec2 {
        let onward = if back { -self.toward } else { self.toward };
        let reach = if self.mount && back {
            radius + EDGE_INSET
        } else {
            EDGE_INSET
        };
        flat(onward * reach)
    }

    fn weight(&self, back: bool) -> f32 {
        match (self.mount, back) {
            (true, false) => CLIMB_WEIGHT,
            (true, true) => DROP_WEIGHT,
            (false, _) => HOP_WEIGHT,
        }
    }
}

fn outlines(areas: &Grid<Area>, reached: &Grid<bool>) -> Vec<(IVec2, Vec<(IVec2, IVec2)>)> {
    let joined = |a: IVec2, b: IVec2| {
        areas.get(b).is_floor()
            && a.div_euclid(IVec2::splat(TILE)) == b.div_euclid(IVec2::splat(TILE))
    };
    let mut starts = Grid::<u32>::new(areas.window);
    let mut found: Vec<(IVec2, Vec<(IVec2, IVec2)>)> = Vec::new();
    let mut firsts = Vec::new();
    for first in areas.window.iter() {
        if !reached.get(first) || starts.get(first) != 0 {
            continue;
        }
        firsts.push(first);
        let id = firsts.len() as u32;
        starts.set(first, id);
        let mut pending = vec![first];
        while let Some(cell) = pending.pop() {
            for step in NEIGHBORS {
                let next = cell + step;
                if joined(cell, next) && starts.get(next) == 0 {
                    starts.set(next, id);
                    pending.push(next);
                }
            }
        }
    }
    let mut origins = vec![None; firsts.len()];
    let mut visited = Grid::<u8>::new(areas.window);
    for start in areas.window.iter() {
        let Some(id) = (starts.get(start) as usize).checked_sub(1) else {
            continue;
        };
        let origin = *origins[id].get_or_insert(start);
        for (side, &out) in NEIGHBORS.iter().enumerate() {
            if joined(start, start + out) || visited.get(start) & (1 << side) != 0 {
                continue;
            }
            let (mut cell, mut dir) = (start, side);
            let mut rim = Vec::new();
            loop {
                let step = NEIGHBORS[dir];
                if joined(cell, cell + step) {
                    cell += step;
                    dir = (dir + 3) % 4;
                } else {
                    visited.set(cell, visited.get(cell) | (1 << dir));
                    rim.push((cell, step));
                    dir = (dir + 1) % 4;
                }
                if (cell, dir) == (start, side) {
                    break;
                }
            }
            found.push((origin, rim));
        }
    }
    found
}

impl Scene {
    fn nearby(&self, window: Window) -> Vec<Block> {
        self.blocks
            .iter()
            .filter(|block| block.lo.cmplt(window.hi).all() && block.hi.cmpgt(window.lo).all())
            .copied()
            .collect()
    }

    fn overhead(&self, block: &Block, top: i32) -> bool {
        (block.bottom - top) as f32 >= self.height + HOP_HEADROOM
    }

    fn hop(&self, blocks: &[Block], storey: &Storey, cell: IVec2, step: IVec2) -> Option<IVec2> {
        let level = &storey.level;
        let limit = if level.walls.get(cell + step) {
            HOP_WALL
        } else {
            HOP_GAP
        };
        let crossed = (1..=limit + 1).find(|&n| level.areas.get(cell + step * n).is_floor())? - 1;
        let landing = cell + step * (crossed + 1);
        let clear = (1..=crossed).all(|n| {
            blocks
                .iter()
                .filter(|block| block.covers(cell + step * n) && block.top > level.top)
                .all(|block| block.top - level.top <= JUMP_RISE || self.overhead(block, level.top))
        });
        (crossed > 0 && level.walkable(landing) && clear).then_some(landing)
    }

    fn climb(&self, blocks: &[Block], low: i32, cell: IVec2, high: &Storey, over: IVec2) -> bool {
        let along = (over - cell).perp();
        [over, over + along, over - along].into_iter().all(|cell| {
            high.level.walkable(cell)
                && blocks
                    .iter()
                    .filter(|block| block.covers(cell) && block.top > high.level.top)
                    .all(|block| self.overhead(block, low))
        }) && blocks
            .iter()
            .filter(|block| block.covers(cell) && block.top > low)
            .all(|block| (block.bottom - high.level.top) as f32 >= self.height)
    }

    fn storeys(
        &self,
        blocks: &[Block],
        cache: &MeshCache,
        first: Arc<Storey>,
        reached: Grid<bool>,
    ) -> Option<Vec<(Arc<Storey>, Grid<bool>)>> {
        let window = first.level.floor.window;
        let mut pending: Vec<(usize, IVec2)> = window
            .iter()
            .filter(|&cell| reached.get(cell))
            .map(|cell| (0, cell))
            .collect();
        let mut found = vec![(first, reached)];
        while let Some((index, cell)) = pending.pop() {
            for step in NEIGHBORS {
                let beside = cell + step;
                let (storey, _) = &found[index];
                if storey.level.floor.get(beside) || window.index(beside).is_none() {
                    continue;
                }
                let top = storey.level.top;
                let mut landings = Vec::new();
                if let Some(landing) = self.hop(blocks, storey, cell, step) {
                    landings.push((top, landing));
                }
                for block in blocks {
                    let rise = (block.top - top).abs();
                    if (LEAST_MOUNT..=JUMP_RISE).contains(&rise) && block.covers(beside) {
                        landings.push((block.top, beside));
                    }
                }
                for (top, landing) in landings {
                    let known = found.iter().position(|(known, _)| known.level.top == top);
                    let to = if let Some(known) = known {
                        known
                    } else {
                        if found.len() >= MAX_LEVELS {
                            return None;
                        }
                        found.push((
                            cache.storey(&self.level(cache, window, top), &[])?,
                            Grid::new(window),
                        ));
                        found.len() - 1
                    };
                    let (storey, reached) = &mut found[to];
                    if storey.level.walkable(landing) && !reached.get(landing) {
                        let cells = flood(&storey.level, reached, landing);
                        pending.extend(cells.into_iter().map(|cell| (to, cell)));
                    }
                }
            }
        }
        Some(found)
    }

    fn leaps(&self, blocks: &[Block], found: &[(Arc<Storey>, Grid<bool>)]) -> Vec<Leap> {
        let mut rims = Vec::new();
        for (index, (storey, reached)) in found.iter().enumerate() {
            for (origin, rim) in outlines(&storey.level.areas, reached) {
                let tile = origin.div_euclid(IVec2::splat(TILE));
                let order = (tile.y, tile.x, origin.y, origin.x, storey.level.top);
                rims.push((order, index, rim));
            }
        }
        rims.sort_by_key(|&(order, ..)| order);
        let edges = rims.into_iter().flat_map(|(_, storey, rim)| {
            rim.into_iter()
                .map(move |(cell, step)| Edge { storey, cell, step })
        });
        let mut leaps = Vec::new();
        let mut seen = FxHashSet::default();
        let mut add = |from: (usize, IVec2), to: (usize, IVec2), step: IVec2, mount: bool| {
            if seen.contains(&(to, from)) || !seen.insert((from, to)) {
                return;
            }
            let end = |(index, cell): (usize, IVec2)| {
                let (storey, reached) = &found[index];
                let at = cell.as_vec2() + 0.5;
                let at = Vec3::new(at.x, storey.level.top as f32, at.y);
                let hit = storey
                    .nearest(at, self.height)
                    .filter(|hit| reached.get(cell) && hit.distance < ON_MESH)?;
                let place = Place {
                    storey: index,
                    polygon: hit.polygon,
                };
                Some(End { place, at })
            };
            let sheltered = |(index, cell): (usize, IVec2), ahead: IVec2| {
                let level = &found[index].0.level;
                !level.walls.get(cell + ahead)
                    && blocks
                        .iter()
                        .any(|block| block.covers(cell + ahead) && self.overhead(block, level.top))
            };
            let shut = [
                !mount && step.min_element() < 0 && sheltered(from, step),
                !mount && step.max_element() > 0 && sheltered(to, -step),
            ];
            if let (Some(from), Some(to)) = (end(from), end(to)) {
                leaps.push(Leap {
                    ends: [from, to],
                    toward: step.as_vec2(),
                    mount,
                    shut,
                });
            }
        };
        for Edge { storey, cell, step } in edges {
            let (here, reached) = &found[storey];
            if !reached.get(cell) {
                continue;
            }
            if let Some(landing) = self.hop(blocks, here, cell, step) {
                add((storey, cell), (storey, landing), step, false);
            }
            for (other, (there, _)) in found.iter().enumerate() {
                let rise = there.level.top - here.level.top;
                let beside = cell + step;
                if !(LEAST_MOUNT..=JUMP_RISE).contains(&rise.abs()) {
                    continue;
                }
                if rise > 0 && self.climb(blocks, here.level.top, cell, there, beside) {
                    add((storey, cell), (other, beside), step, true);
                }
                if rise < 0 && self.climb(blocks, there.level.top, beside, here, cell) {
                    add((other, beside), (storey, cell), -step, true);
                }
            }
        }
        leaps
    }

    pub(super) fn vault(
        &self,
        cache: &MeshCache,
        (first, reached): (Arc<Storey>, Grid<bool>),
        (start, facing): (Hit, DVec2),
        finish: (Vec3, i32),
        body: Body,
    ) -> Attempt {
        let blocks = self.nearby(first.level.floor.window);
        let Some(found) = self.storeys(&blocks, cache, first, reached) else {
            return Attempt::Unsupported;
        };
        if found
            .iter()
            .any(|(storey, reached)| self.uneven(storey, reached))
        {
            return Attempt::Unsupported;
        }
        let Some(goal) = found
            .iter()
            .position(|(storey, _)| storey.level.top == finish.1)
        else {
            return Attempt::Blocked;
        };
        let Some(last) = found[goal].0.nearest(finish.0, self.height) else {
            return Attempt::Unsupported;
        };
        if goal == 0 && start.point.distance_squared(last.point) < 1e-8 {
            return Attempt::Unsupported;
        }
        let leaps = if body.jumps {
            self.leaps(&blocks, &found)
        } else {
            Vec::new()
        };
        let ends = [(0, start), (goal, last)];
        let storeys: Vec<Arc<Storey>> = found.into_iter().map(|(storey, _)| storey).collect();
        let network = Network::new(storeys, leaps);
        let Some(route) = network.route(&ends, body) else {
            return Attempt::Blocked;
        };
        match network.legs(route, &ends, facing, body) {
            Some(legs) => Attempt::Found(legs, network.storeys),
            None => Attempt::Unsupported,
        }
    }
}

pub(super) struct Links {
    storey: Weak<Storey>,
    jumps: Arc<Jumps>,
}

impl Links {
    pub(super) fn new(
        storey: &Arc<Storey>,
        pairs: &[(IVec2, IVec2, IVec2)],
        body: Body,
        fits: impl Fn(IVec2, IVec2, [DVec2; 2]) -> bool,
    ) -> Self {
        let cells: FxHashSet<IVec2> = pairs.iter().flat_map(|&(from, to, _)| [from, to]).collect();
        let holding = storey.holding(&cells, body.height, ON_MESH);
        let end = |cell: IVec2| {
            let at = cell.as_vec2() + 0.5;
            let at = Vec3::new(at.x, storey.level.top as f32, at.y);
            let place = Place {
                storey: 0,
                polygon: *holding.get(&cell)?,
            };
            Some(End { place, at })
        };
        let mut seen = FxHashSet::default();
        let leaps = pairs
            .iter()
            .filter_map(|&(from, to, step)| {
                if seen.contains(&(to, from)) || !seen.insert((from, to)) {
                    return None;
                }
                let mut leap = Leap {
                    ends: [end(from)?, end(to)?],
                    toward: step.as_vec2(),
                    mount: false,
                    shut: [false; 2],
                };
                for (back, cells) in [(false, (from, to)), (true, (to, from))] {
                    let spots = [
                        storey.settle(leap.end(back).flat(), leap.takeoff(back, body.radius)),
                        storey.settle(leap.end(!back).flat(), leap.landing(back, body.radius)),
                    ];
                    leap.shut[usize::from(back)] = !fits(cells.0, cells.1, spots);
                }
                Some(leap)
            })
            .collect();
        Self {
            storey: Arc::downgrade(storey),
            jumps: Network::new(vec![storey.clone()], leaps).jumps,
        }
    }

    pub(super) fn covers(&self, storey: &Arc<Storey>) -> bool {
        self.storey.as_ptr() == Arc::as_ptr(storey)
    }

    pub(super) fn legs(
        &self,
        storey: &Arc<Storey>,
        ends: [Hit; 2],
        body: Body,
    ) -> Option<Vec<Leg>> {
        let network = Network {
            storeys: vec![storey.clone()],
            jumps: self.jumps.clone(),
        };
        let facing = flat(ends[0].point);
        let ends = ends.map(|hit| (0, hit));
        let route = network.route(&ends, body)?;
        network
            .legs(route, &ends, facing, body)
            .filter(|legs| legs.len() > 1)
    }
}

fn overlap(upper: (&Storey, usize), lower: (&Storey, usize)) -> Option<Link> {
    let (from, to) = (&upper.0.polygons[upper.1], &lower.0.polygons[lower.1]);
    if from.tile == to.tile {
        return None;
    }
    from.edges()
        .flat_map(|edge| to.edges().map(move |other| (edge, other)))
        .find_map(|((left, right), (a, b))| {
            (0..2).find_map(|axis| {
                let line = left[axis];
                let across = 1 - axis;
                let facing = (left[across] < right[across]) != (a[across] < b[across]);
                if [right[axis], a[axis], b[axis]] != [line; 3]
                    || line.rem_euclid(TILE) != 0
                    || !facing
                {
                    return None;
                }
                let lo = left.min(right).max(a.min(b));
                let hi = left.max(right).min(a.max(b));
                let (left, right) = if left[across] < right[across] {
                    (lo, hi)
                } else {
                    (hi, lo)
                };
                let backward = to.tile[axis] < from.tile[axis];
                (lo[across] < hi[across]).then_some(Link {
                    to: lower.1,
                    side: 1 + axis as u8 + 2 * u8::from(backward),
                    left,
                    right,
                })
            })
        })
}

impl Network {
    fn new(storeys: Vec<Arc<Storey>>, leaps: Vec<Leap>) -> Self {
        let mut exits = FxHashMap::<Place, Vec<(usize, bool)>>::default();
        let mut order: Vec<usize> = (0..leaps.len()).rev().collect();
        order.sort_by_key(|&index| leaps[index].mount);
        for index in order {
            let leap = &leaps[index];
            for back in [false, true] {
                if leap.shut[usize::from(back)] {
                    continue;
                }
                let place = leap.end(back).place;
                exits.entry(place).or_default().push((index, back));
            }
        }
        let mut strides = FxHashMap::<Place, Vec<(Place, Link)>>::default();
        for (high, upper) in storeys.iter().enumerate() {
            for (low, lower) in storeys.iter().enumerate() {
                if (upper.level.top - lower.level.top).abs() != SEAM_STEP {
                    continue;
                }
                for from in 0..upper.polygons.len() {
                    for to in 0..lower.polygons.len() {
                        let Some(link) = overlap((upper, from), (lower, to)) else {
                            continue;
                        };
                        let place = |storey, polygon| Place { storey, polygon };
                        strides
                            .entry(place(high, from))
                            .or_default()
                            .push((place(low, to), link));
                    }
                }
            }
        }
        Self {
            storeys,
            jumps: Arc::new(Jumps {
                leaps,
                exits,
                strides,
            }),
        }
    }

    fn steps(
        &self,
        key: Key,
        parent: Option<(Key, Via)>,
        first: Place,
        body: Body,
    ) -> Vec<Step<Key, Via>> {
        let (place, height) = match key {
            Key::Leap(index, back) => {
                let leap = &self.jumps.leaps[index];
                let end = leap.end(!back);
                return vec![Step {
                    key: Key::Polygon(end.place, 0),
                    via: Via::Land,
                    at: end.at,
                    weight: leap.weight(back) * body.leap,
                }];
            }
            Key::Polygon(place, _) => (place, self.storeys[place.storey].level.top as f32),
        };
        let storey = &self.storeys[place.storey];
        let weight = storey.rate(body, place.polygon);
        let came = parent.map(|(key, _)| key);
        let entry = parent.and_then(|(_, via)| match via {
            Via::Portal(link) => Some(link),
            _ => None,
        });
        let exits = self.jumps.exits.get(&place).into_iter().flatten();
        let mut steps: Vec<_> = exits
            .filter(|&&(index, back)| came != Some(Key::Leap(index, !back)))
            .map(|&(index, back)| Step {
                key: Key::Leap(index, back),
                via: Via::TakeOff,
                at: self.jumps.leaps[index].end(back).at,
                weight,
            })
            .collect();
        let mut walk = |to: Place, link: Link, via: Via| {
            if matches!(came, Some(Key::Polygon(from, _)) if from == to) {
                return;
            }
            let at = middle(&link);
            steps.push(Step {
                key: Key::Polygon(to, link.side),
                via,
                at: Vec3::new(at.x, height, at.y),
                weight,
            });
        };
        for link in &storey.links[place.polygon] {
            if storey.opens(body, place == first, place.polygon, entry.as_ref(), link) {
                let to = Place {
                    polygon: link.to,
                    ..place
                };
                walk(to, *link, Via::Portal(*link));
            }
        }
        for &(to, link) in self.jumps.strides.get(&place).into_iter().flatten() {
            if self.storeys[to.storey].polygons[to.polygon].admits(body.height) {
                walk(to, link, Via::Stride(link));
            }
        }
        steps
    }

    fn route(&self, ends: &[(usize, Hit); 2], body: Body) -> Option<Vec<(Via, Key)>> {
        let [first, last] = ends.each_ref().map(Place::from);
        let raised = |(storey, hit): &(usize, Hit)| {
            let top = self.storeys[*storey].level.top as f32;
            Vec3::new(hit.point.x, top, hit.point.y)
        };
        corridor::cheapest(
            (Key::Polygon(first, 0), raised(&ends[0])),
            raised(&ends[1]),
            body.least(),
            |key| match key {
                Key::Polygon(place, _) if place == last => {
                    Some(self.storeys[place.storey].rate(body, place.polygon))
                }
                _ => None,
            },
            |key, parent| self.steps(key, parent, first, body),
        )
    }

    fn legs(
        &self,
        route: Vec<(Via, Key)>,
        ends: &[(usize, Hit); 2],
        facing: DVec2,
        body: Body,
    ) -> Option<Vec<Leg>> {
        let ends = ends.each_ref().map(|end| {
            let at = flat(end.1.point);
            Stop {
                place: Place::from(end),
                at,
                shown: at,
                facing: at,
            }
        });
        let mut legs = Vec::new();
        let mut from = Stop { facing, ..ends[0] };
        let mut portals = Vec::new();
        let mut strode = false;
        for (via, key) in route {
            match (via, key) {
                (Via::Portal(link), _) => portals.push(Portal::from(&link)),
                (Via::Stride(link), _) => {
                    strode = true;
                    portals.push(Portal::from(&link));
                }
                (Via::TakeOff, Key::Leap(index, back)) => {
                    let leap = &self.jumps.leaps[index];
                    let facing = leap.end(back).flat();
                    let stop = |end: End, offset: DVec2| Stop {
                        place: end.place,
                        at: end.flat(),
                        shown: self.storeys[end.place.storey].settle(end.flat(), offset),
                        facing,
                    };
                    let to = stop(leap.end(back), leap.takeoff(back, body.radius));
                    legs.push(self.leg(from, to, &portals, strode, body)?);
                    portals.clear();
                    strode = false;
                    from = stop(leap.end(!back), leap.landing(back, body.radius));
                }
                _ => {}
            }
        }
        legs.push(self.leg(from, ends[1], &portals, strode, body)?);
        Some(legs)
    }

    fn leg(
        &self,
        from: Stop,
        to: Stop,
        portals: &[Portal],
        strode: bool,
        body: Body,
    ) -> Option<Leg> {
        let storey = &self.storeys[from.place.storey];
        let [start, finish] = [from, to].map(|stop| Corner {
            at: stop.at,
            polygon: stop.place.polygon,
        });
        let shown = [from.shown, to.shown];
        let corners = if strode {
            let straight = corridor::corners(start, finish, portals);
            (straight.len() == 2).then(|| shown.map(DVec2::as_vec2).to_vec())?
        } else {
            storey.trace(
                body,
                start,
                finish,
                portals,
                [from.facing, to.facing],
                shown,
            )
        };
        Some(Leg {
            corners,
            storeys: [from.place.storey, to.place.storey],
        })
    }
}
