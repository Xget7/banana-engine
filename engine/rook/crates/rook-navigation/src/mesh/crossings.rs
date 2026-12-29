use std::sync::Arc;

use glam::{IVec2, Vec2, Vec3};

use super::corridor::{self, Portal, Step};
use super::polygons::{Hit, Link};
use super::raster::{Block, Grid, Window};
use super::storey::{Body, Storey, middle};
use super::{Agent, Level, MAX_CELLS, MeshCache, NavSnapshot, RINGS, STEP, Scene, around};
use crate::links::END_SLACK;

pub(crate) struct Crossing {
    pub(crate) ends: [Vec3; 2],
    pub(crate) rate: f32,
}

pub(super) struct Passage {
    ends: [Hit; 2],
    rate: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Polygon(usize, u8),
    Passage(usize),
}

#[derive(Clone, Copy)]
pub(super) enum Via {
    Portal(Link),
    Entry(usize),
    Exit,
}

pub(super) struct Steps<'a>(Vec<&'a Block>);

impl<'a> Steps<'a> {
    pub(super) fn new(blocks: &'a [Block], level: &Level) -> Self {
        let Window { lo, hi } = level.floor.window;
        let inside = |block: &Block| block.lo.cmple(hi).all() && block.hi.cmpge(lo).all();
        Self(
            (blocks.iter())
                .filter(|block| block.top - level.top == STEP && inside(block))
                .collect(),
        )
    }

    pub(super) fn rise(&self, corner: IVec2) -> i32 {
        let touches = |block: &&Block| corner.cmpge(block.lo).all() && corner.cmple(block.hi).all();
        if self.0.iter().any(touches) { STEP } else { 0 }
    }
}

pub(crate) fn choose(
    snapshot: &NavSnapshot,
    [start, finish]: [Vec3; 2],
    crossings: &[Crossing],
    agent: &Agent,
    tallest: f32,
    cache: &MeshCache,
) -> Option<Vec<usize>> {
    cache.begin();
    let scene = Scene::read(snapshot, agent, tallest)?;
    let mut chosen = None;
    for ring in RINGS {
        let window = around(start, finish, ring);
        if window.cells() > MAX_CELLS {
            break;
        }
        let inside = |end: Vec3| {
            let cell = Vec2::new(end.x, end.z).floor().as_ivec2();
            window.index(cell).is_some()
        };
        if !(crossings.iter().flat_map(|each| each.ends)).all(inside) {
            continue;
        }
        let (entered, clipped) = scene.choose(cache, window, [start, finish], crossings, agent)?;
        let settled = !clipped || entered.as_ref().is_some_and(Vec::is_empty);
        chosen = entered;
        if settled {
            break;
        }
    }
    chosen
}

impl Scene {
    fn choose(
        &self,
        cache: &MeshCache,
        window: Window,
        [start, finish]: [Vec3; 2],
        crossings: &[Crossing],
        agent: &Agent,
    ) -> Option<(Option<Vec<usize>>, bool)> {
        let top = self.level_of(cache, window, start)?.1;
        for point in (crossings.iter().flat_map(|each| each.ends)).chain([finish]) {
            if self.level_of(cache, window, point)?.1 != top {
                return None;
            }
        }
        let level = self.level(cache, window, top);
        let storey = cache.storey(&level, &self.others(cache, window, top))?;
        let end = |point: Vec3| {
            let away = |hit: &Hit| hit.point.distance(Vec2::new(point.x, point.z));
            (storey.nearest_in_tile(point, self.height))
                .filter(|hit| away(hit) <= agent.radius + END_SLACK)
        };
        let passages: Vec<Passage> = crossings
            .iter()
            .map(|each| {
                Some(Passage {
                    ends: [end(each.ends[0])?, end(each.ends[1])?],
                    rate: each.rate,
                })
            })
            .collect::<Option<_>>()?;
        let place = |point: Vec3| {
            (storey.nearest(point, self.height))
                .filter(|hit| !self.unknown_nearer(point, hit.distance))
        };
        let ends = [&place(start)?, &place(finish)?];
        let mut walked: Vec<Arc<Grid<bool>>> = Vec::new();
        for hit in passages.iter().flat_map(|each| &each.ends).chain(ends) {
            let reached = storey.component(hit);
            if walked.iter().any(|known| Arc::ptr_eq(known, &reached)) {
                continue;
            }
            if self.irregular(&reached, &level)
                || self.strides(&reached, &level)
                || agent.can_jump
                    && (self.raised(&reached, &storey.polygons, top)
                        || self.jumpable(&reached, &level))
            {
                return None;
            }
            walked.push(reached);
        }
        let clipped = window.border().any(|cell| {
            walked.iter().any(|reached| reached.get(cell)) && self.extends(cell, window, top)
        });
        let steps = Steps::new(&self.blocks, &level);
        let route = storey.search(self.body(agent), ends, &passages, |at| steps.rise(at));
        let entered = route.map(|route| {
            let entries = route.into_iter().filter_map(|via| match via {
                Via::Entry(index) => Some(index),
                Via::Portal(_) | Via::Exit => None,
            });
            entries.collect()
        });
        Some((entered, clipped))
    }
}

impl Storey {
    pub(super) fn walk(
        &self,
        body: Body,
        ends: [&Hit; 2],
        rise: impl Fn(IVec2) -> i32,
    ) -> Option<Vec<Portal>> {
        let route = self.search(body, ends, &[], rise)?;
        let portals = route.iter().filter_map(|via| match via {
            Via::Portal(link) => Some(Portal::from(link)),
            Via::Entry(_) | Via::Exit => None,
        });
        Some(portals.collect())
    }

    fn search(
        &self,
        body: Body,
        [first, last]: [&Hit; 2],
        passages: &[Passage],
        rise: impl Fn(IVec2) -> i32,
    ) -> Option<Vec<Via>> {
        let raised = |polygon: usize, point: Vec2| {
            let height = self.polygons[polygon].raised(point, &rise);
            Vec3::new(point.x, height, point.y)
        };
        let route = corridor::cheapest(
            (
                Key::Polygon(first.polygon, 0),
                raised(first.polygon, first.point),
            ),
            raised(last.polygon, last.point),
            body.least(),
            |key| {
                matches!(key, Key::Polygon(polygon, _) if polygon == last.polygon)
                    .then(|| self.rate(body, last.polygon))
            },
            |key, parent: Option<(Key, Via)>| {
                let from = match key {
                    Key::Passage(index) => {
                        let Passage { ends, rate } = &passages[index];
                        return vec![Step {
                            key: Key::Polygon(ends[1].polygon, 0),
                            via: Via::Exit,
                            at: raised(ends[1].polygon, ends[1].point),
                            weight: *rate,
                        }];
                    }
                    Key::Polygon(from, _) => from,
                };
                let weight = self.rate(body, from);
                let entry = parent.as_ref().and_then(|(_, via)| match via {
                    Via::Portal(link) => Some(link),
                    Via::Entry(_) | Via::Exit => None,
                });
                let came = parent.as_ref().map(|&(key, _)| key);
                let entries = (passages.iter().enumerate())
                    .filter(|(_, passage)| passage.ends[0].polygon == from)
                    .map(|(index, passage)| Step {
                        key: Key::Passage(index),
                        via: Via::Entry(index),
                        at: raised(from, passage.ends[0].point),
                        weight,
                    });
                let onward = self.links[from]
                    .iter()
                    .filter(|link| {
                        !matches!(came, Some(Key::Polygon(polygon, _)) if polygon == link.to)
                            && self.opens(body, from == first.polygon, from, entry, link)
                    })
                    .map(|&link| Step {
                        key: Key::Polygon(link.to, link.side),
                        via: Via::Portal(link),
                        at: raised(from, middle(&link)),
                        weight,
                    });
                entries.chain(onward).collect()
            },
        )?;
        Some(route.into_iter().map(|(via, _)| via).collect())
    }
}
