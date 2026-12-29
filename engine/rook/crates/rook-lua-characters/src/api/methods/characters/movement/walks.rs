use glam::Vec3;
use mlua::{Lua, Value as LuaValue};
use rook_dom::{Change, Dom, DomError, InstanceId};
use rook_types::{Value, Vector3};
use rustc_hash::FxHashMap;

use super::{
    Movement, SPEED_CHANGE, WALK_TIMEOUT, arrived, fire_speed, in_workspace, own_character,
    root_part, set, speed_event, walk_target,
};
use crate::api::methods::mutate;
use crate::characters_area::AT;
use crate::runtime::ctx::{ApiResult, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::World;
use rook_physics::humanoid::State;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Walk {
    pub(super) point: Vec3,
    pub(super) part: Option<InstanceId>,
    pub(super) started: f64,
    pub(super) active: bool,
    pub(super) reached: bool,
    told: Told,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Told {
    order: u64,
    cuts: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    To {
        point: Vec3,
        part: Option<InstanceId>,
    },
    Toward(Vec3),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkOrder {
    pub humanoid: InstanceId,
    pub cut: bool,
    pub goal: Goal,
}

impl Walk {
    fn still(point: Vec3, part: Option<InstanceId>, now: f64) -> Self {
        Self {
            point,
            part,
            started: now,
            active: false,
            reached: false,
            told: Told::default(),
        }
    }

    fn set_off(&mut self, point: Vec3, part: Option<InstanceId>, now: f64, reached: bool) {
        *self = Self {
            point,
            part,
            started: now,
            active: true,
            reached,
            told: self.told,
        };
        self.told.order += 1;
    }
}

impl Movement {
    pub(crate) fn note_writes(&mut self, dom: &Dom) {
        let journal = dom.journal();
        let read = std::mem::replace(&mut self.walks_read, journal.end());
        if !self.walks.values().any(|walk| walk.active) {
            return;
        }
        let mut walkers: Option<FxHashMap<InstanceId, InstanceId>> = None;
        for (position, change) in (read..).zip(journal.since(read)) {
            if let Change::Property { id, property } = change
                && dom.database().property(*property).name == "CFrame"
                && !journal.is_motion(position)
                && let Some(&h) = walkers.get_or_insert_with(|| self.walkers(dom)).get(id)
                && !self.cut.contains(&h)
            {
                self.cut.push(h);
            }
        }
    }

    fn walkers(&self, dom: &Dom) -> FxHashMap<InstanceId, InstanceId> {
        (self.walks.iter())
            .filter(|(_, walk)| walk.active)
            .filter_map(|(&h, _)| Some((root_part(dom, dom.parent(h)?)?, h)))
            .collect()
    }

    fn cut(&mut self, h: InstanceId) -> bool {
        self.walks.get_mut(&h).is_some_and(|walk| {
            let walking = std::mem::take(&mut walk.active);
            if walking {
                walk.told.order += 1;
                walk.told.cuts += 1;
            }
            walking
        })
    }
}

fn stored_goal(dom: &Dom, h: InstanceId) -> (Vec3, Option<InstanceId>) {
    (
        dom.vector3_property(h, "WalkToPoint").unwrap_or_default(),
        dom.ref_property(h, "WalkToPart"),
    )
}

fn walk_of(w: &mut World, h: InstanceId) -> &mut Walk {
    let now = w.scheduler.now();
    let (point, part) = stored_goal(&w.dom, h);
    (w.area[AT].movement.walks.entry(h)).or_insert_with(|| Walk::still(point, part, now))
}

pub(super) fn follow_goal(w: &mut World, h: InstanceId) -> Walk {
    let now = w.scheduler.now();
    let (point, part) = stored_goal(&w.dom, h);
    let walk = walk_of(w, h);
    if walk.point != point || walk.part != part {
        walk.set_off(point, part, now, false);
    }
    *walk
}

pub(super) fn set_off(w: &mut World, h: InstanceId, point: Vec3, part: Option<InstanceId>) {
    let now = w.scheduler.now();
    let walk = Walk::still(point, part, now);
    let reached = (w.dom.parent(h))
        .and_then(|model| root_part(&w.dom, model))
        .and_then(|root| w.dom.cframe_property(root, "CFrame"))
        .is_some_and(|root| arrived(walk_target(&w.dom, &walk) - root.position));
    walk_of(w, h).set_off(point, part, now, reached);
}

pub(super) fn head(w: &mut World, h: InstanceId, direction: Vec3) -> Result<(), DomError> {
    let turned = w.dom.vector3_property(h, "MoveDirection") != Some(direction);
    let walk = walk_of(w, h);
    let stops = direction != Vec3::ZERO && std::mem::take(&mut walk.active);
    if stops || turned {
        walk.told.order += 1;
    }
    let direction = Value::Vector3(Vector3(direction));
    set(&mut w.dom, h, "MoveDirection", direction)
}

pub(super) fn end_cut(lua: &Lua, only: Option<InstanceId>) {
    let ended: Vec<InstanceId> = with_world(lua, |w| {
        if w.is_client {
            return Vec::new();
        }
        let w = &mut *w;
        let movement = &mut w.area[AT].movement;
        movement.note_writes(&w.dom);
        let due: Vec<InstanceId> = (movement.cut)
            .extract_if(.., |h| only.is_none_or(|only| only == *h))
            .collect();
        due.into_iter().filter(|&h| movement.cut(h)).collect()
    });
    for h in ended {
        fire_finished(lua, h, false);
    }
}

pub(super) fn finished(w: &mut World, h: InstanceId) -> Option<bool> {
    let now = w.scheduler.now();
    let dom = &w.dom;
    let walk = w.area[AT].movement.walks.get_mut(&h).filter(|w| w.active)?;
    let model = dom.parent(h)?;
    let root = dom
        .cframe_property(root_part(dom, model)?, "CFrame")?
        .position;
    let reached = walk.reached || arrived(walk_target(dom, walk) - root);
    if reached || now - walk.started >= WALK_TIMEOUT {
        walk.active = false;
        return Some(reached);
    }
    None
}

pub(super) fn fire_finished(lua: &Lua, h: InstanceId, reached: bool) {
    fire(
        lua,
        &SignalKey::event(h, "MoveToFinished"),
        &[LuaValue::Boolean(reached)],
    );
}

pub(super) fn finish_elsewhere(lua: &Lua) {
    let done: Vec<(InstanceId, bool)> = with_world(lua, |w| {
        let mut walking: Vec<InstanceId> = (w.area[AT].movement.walks.iter())
            .filter(|&(&h, walk)| {
                walk.active && w.physics.humanoid_state(h).is_none() && in_workspace(&w.dom, h)
            })
            .map(|(&h, _)| h)
            .collect();
        walking.sort_unstable();
        (walking.into_iter())
            .filter_map(|h| Some((h, finished(w, h)?)))
            .collect()
    });
    for (h, reached) in done {
        fire_finished(lua, h, reached);
    }
}

pub(super) fn tell_speed(lua: &Lua, h: InstanceId, state: State, speed: f32) {
    let Some(event) = speed_event(state) else {
        return;
    };
    let changed = with_world(lua, |w| {
        let last = w.area[AT].movement.speeds.get(&h).copied();
        last.is_none_or(|s| (s - speed).abs() > SPEED_CHANGE * s.abs())
    });
    if changed {
        fire_speed(lua, h, event, speed);
    }
}

pub(crate) fn orders(w: &World) -> Vec<(Told, WalkOrder)> {
    let mut orders: Vec<_> = (w.area[AT].movement.walks.iter())
        .filter(|&(&h, walk)| walk.told.order > 0 && w.dom.contains(h))
        .map(|(&humanoid, walk)| {
            let goal = if walk.active {
                Goal::To {
                    point: walk.point,
                    part: walk.part,
                }
            } else {
                Goal::Toward(
                    (w.dom.vector3_property(humanoid, "MoveDirection")).unwrap_or_default(),
                )
            };
            let cut = false;
            (
                walk.told,
                WalkOrder {
                    humanoid,
                    cut,
                    goal,
                },
            )
        })
        .collect();
    orders.sort_unstable_by_key(|(_, order)| order.humanoid);
    orders
}

impl Told {
    pub fn news(self, before: Option<Self>, order: WalkOrder) -> Option<WalkOrder> {
        let still = order.goal == Goal::Toward(Vec3::ZERO);
        let news = before.map_or(!still, |before| before != self);
        news.then_some(WalkOrder {
            cut: before.is_some_and(|before| before.cuts != self.cuts),
            ..order
        })
    }
}

pub(crate) fn follow_order(lua: &Lua, order: WalkOrder) -> ApiResult<()> {
    let h = order.humanoid;
    if order.cut && with_world(lua, |w| w.area[AT].movement.cut(h)) {
        fire_finished(lua, h, false);
    }
    mutate(lua, |w| match order.goal {
        Goal::To { point, part } => {
            set_off(w, h, point, part);
            Ok(())
        }
        Goal::Toward(direction) => {
            if w.dom.parent(h) == own_character(&w.dom) {
                return Ok(());
            }
            walk_of(w, h).active = false;
            set(
                &mut w.dom,
                h,
                "MoveDirection",
                Value::Vector3(Vector3(direction)),
            )
        }
    })
}
