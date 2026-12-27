use std::sync::{Arc, Mutex, PoisonError};

use glam::{DVec2, IVec2, Vec2, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::cache::MeshCache;
use super::corridor::{self, Corner, Portal, Step};
use super::polygons::{self, Hit, Link, Polygon};
use super::raster::{Grid, Rates};
use super::{
    CLEARANCE_SLACK, CORNER_MARGIN, LOW_PORTAL, Level, OPEN, TILE, cell_of, component,
    corner_cells, flood, masses, tree,
};

const HALF_CELL: f64 = 0.5;
const MAX_REACHED: usize = 4;
const POLYGON_WEIGHT: usize = 16;

pub(super) struct Storey {
    pub(super) level: Arc<Level>,
    pub(super) regions: Grid<u32>,
    pub(super) polygons: Vec<Polygon>,
    pub(super) links: Vec<Vec<Link>>,
    order: Vec<usize>,
    masses: Grid<u32>,
    others: Vec<Arc<Level>>,
    reached: Mutex<Vec<Arc<Grid<bool>>>>,
}

#[derive(Clone, Copy)]
pub(super) struct Body<'a> {
    pub(super) height: f32,
    pub(super) radius: f32,
    pub(super) jumps: bool,
    pub(super) leap: f32,
    pub(super) rates: &'a Rates,
}

impl Body<'_> {
    pub(super) fn least(&self) -> f32 {
        if self.jumps {
            self.rates.least().min(self.leap)
        } else {
            self.rates.least()
        }
    }
}

fn seam(corner: IVec2) -> bool {
    corner.x.rem_euclid(TILE) == 0 || corner.y.rem_euclid(TILE) == 0
}

pub(super) fn middle(link: &Link) -> Vec2 {
    (link.left.as_vec2() + link.right.as_vec2()) * 0.5
}

impl Storey {
    pub(super) fn new(
        cache: &MeshCache,
        level: Arc<Level>,
        others: &[(i32, Arc<Level>)],
    ) -> Option<Self> {
        let (regions, polygons) = cache.built(&level)?.clone();
        let beside: Vec<(i32, &[Polygon])> = others
            .iter()
            .filter_map(|(top, other)| Some((*top, cache.built(other)?.1.as_slice())))
            .collect();
        Some(Self {
            links: polygons::links(&polygons),
            order: tree::scan_order(&polygons, level.top, &beside),
            masses: masses(&level.walls),
            others: others.iter().map(|(_, other)| other.clone()).collect(),
            reached: Mutex::default(),
            level,
            regions,
            polygons,
        })
    }

    pub(super) fn of(&self, level: &Arc<Level>, others: &[(i32, Arc<Level>)]) -> bool {
        Arc::ptr_eq(&self.level, level)
            && self.others.len() == others.len()
            && self
                .others
                .iter()
                .zip(others)
                .all(|(known, (_, other))| Arc::ptr_eq(known, other))
    }

    pub(super) fn weight(&self) -> usize {
        self.level.floor.window.cells() * (1 + self.others.len())
            + self.polygons.len() * POLYGON_WEIGHT
    }

    pub(super) fn component(&self, hit: &Hit) -> Arc<Grid<bool>> {
        let start = component(&self.polygons, &self.regions, hit);
        let mut known = self.reached.lock().unwrap_or_else(PoisonError::into_inner);
        let shared = start.filter(|&cell| self.level.walkable(cell));
        if let Some(found) = shared.and_then(|cell| known.iter().find(|reached| reached.get(cell)))
        {
            return found.clone();
        }
        let mut reached = Grid::new(self.level.floor.window);
        if let Some(cell) = start {
            flood(&self.level, &mut reached, cell);
        }
        let reached = Arc::new(reached);
        if shared.is_some() {
            if known.len() >= MAX_REACHED {
                known.remove(0);
            }
            known.push(reached.clone());
        }
        reached
    }

    pub(super) fn nearest(&self, query: Vec3, height: f32) -> Option<Hit> {
        polygons::nearest(
            &self.polygons,
            &self.order,
            self.level.top as f32,
            query,
            height,
        )
    }

    pub(super) fn holding(
        &self,
        cells: &FxHashSet<IVec2>,
        height: f32,
        reach: f32,
    ) -> FxHashMap<IVec2, usize> {
        polygons::holding(&self.polygons, &self.order, cells, height, reach)
    }

    pub(super) fn rate(&self, body: Body, polygon: usize) -> f32 {
        body.rates.of(self.polygons[polygon].area)
    }

    fn walled(&self, corner: IVec2) -> bool {
        corner_cells(corner).any(|cell| self.level.walls.get(cell))
    }

    fn pocket(&self, link: &Link) -> bool {
        corner_cells(link.left).any(|cell| {
            let mass = self.masses.get(cell);
            mass != 0 && corner_cells(link.right).any(|other| self.masses.get(other) == mass)
        })
    }

    pub(super) fn opens(
        &self,
        body: Body,
        first: bool,
        from: usize,
        entry: Option<&Link>,
        link: &Link,
    ) -> bool {
        if !self.polygons[link.to].admits(body.height) {
            return false;
        }
        let broad = 2.0 * body.radius;
        if entry.is_some_and(|entry| {
            polygons::clearance(
                &self.polygons[from],
                &self.links[from],
                entry,
                link,
                |corner| self.walled(corner),
            ) < broad - CLEARANCE_SLACK
        }) {
            return false;
        }
        let width = (link.right - link.left).as_vec2().length();
        let areas = (
            self.polygons[from].area.clearance,
            self.polygons[link.to].area.clearance,
        );
        if link.side != 0 {
            let low = areas.0 != OPEN && areas.1 != OPEN;
            return !low || width >= broad || self.walled(link.left) || self.walled(link.right);
        }
        let split = areas.0 != areas.1 && (seam(link.left) || seam(link.right));
        let needed = if split { broad.min(LOW_PORTAL) } else { broad };
        let seams = !body.jumps || areas != (OPEN, OPEN);
        let pinned = |corner: IVec2| (seams && seam(corner)) || self.walled(corner);
        width >= needed || !pinned(link.left) || !pinned(link.right) || (first && self.pocket(link))
    }

    pub(super) fn walk(&self, body: Body, first: &Hit, last: &Hit) -> Option<Vec<Portal>> {
        let flat = |point: Vec2| Vec3::new(point.x, 0.0, point.y);
        let route = corridor::cheapest(
            ((first.polygon, 0), flat(first.point)),
            flat(last.point),
            body.least(),
            |(polygon, _)| (polygon == last.polygon).then(|| self.rate(body, polygon)),
            |(from, _), parent: Option<((usize, u8), Link)>| {
                self.links[from]
                    .iter()
                    .filter(|link| {
                        parent.is_none_or(|((polygon, _), _)| polygon != link.to)
                            && self.opens(
                                body,
                                from == first.polygon,
                                from,
                                parent.as_ref().map(|(_, entry)| entry),
                                link,
                            )
                    })
                    .map(|&link| Step {
                        key: (link.to, link.side),
                        via: link,
                        at: flat(middle(&link)),
                        weight: self.rate(body, from),
                    })
                    .collect()
            },
        )?;
        Some(route.iter().map(|(link, _)| Portal::from(link)).collect())
    }

    pub(super) fn trace(
        &self,
        body: Body,
        start: Corner,
        finish: Corner,
        portals: &[Portal],
        facing: [DVec2; 2],
        shown: [DVec2; 2],
    ) -> Vec<Vec2> {
        let clearance = f64::from(body.radius) + CORNER_MARGIN;
        let slide = |corner: Corner, to: DVec2| {
            polygons::slide(
                &self.polygons,
                &self.links,
                corner.polygon,
                corner.at,
                to,
                body.height,
            )
        };
        let mut corners = corridor::corners(start, finish, portals);
        let last = corners.len() - 1;
        (corners[0].at, corners[last].at) = facing.into();
        let mut route = corridor::displace(&corners, clearance, |point| self.stands(point), slide);
        let last = route.len() - 1;
        (route[0], route[last]) = shown.into();
        route.into_iter().map(DVec2::as_vec2).collect()
    }

    pub(super) fn settle(&self, from: DVec2, offset: DVec2) -> DVec2 {
        let ahead = offset.normalize_or_zero();
        let reach = offset.length();
        let blocked = (1..)
            .map(|cells| f64::from(cells) - HALF_CELL)
            .take_while(|&edge| edge <= reach)
            .find(|&edge| !self.stands(from + ahead * (edge + HALF_CELL)))
            .filter(|&edge| edge < reach || !self.stands(from + offset));
        from + ahead * blocked.map_or(reach, |edge| edge * 0.5)
    }

    pub(super) fn stands(&self, point: DVec2) -> bool {
        self.level.walkable(cell_of(point))
    }
}

impl From<&Link> for Portal {
    fn from(link: &Link) -> Self {
        Self {
            left: link.left,
            right: link.right,
            to: link.to,
        }
    }
}
