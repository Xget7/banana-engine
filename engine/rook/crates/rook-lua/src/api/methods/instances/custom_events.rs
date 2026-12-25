//! Legacy CustomEvent and CustomEventReceiver wiring
//! (docs/behavior/scripting/custom-events.md, creator-docs snapshot
//! 2026-12-18).
//!
//! Attached receivers are the live CustomEventReceivers whose `Source`
//! property names the event. The attachment state is updated from the DOM
//! journal in [`dispatch`], so script writes, engine writes, styling resets
//! and replicated property changes take the same path. Values live on the
//! DataModel's runtime state, so server and client DataModels are isolated.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::database;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::{Args, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;

/// A journal entry that changes legacy custom-event state.
#[derive(Clone, Copy)]
pub(crate) enum Pending {
    Source {
        receiver: InstanceId,
        old: Option<InstanceId>,
        new: Option<InstanceId>,
        value: Option<f32>,
    },
    Destroyed(InstanceId),
}

/// CustomEvent values, each receiver's last known Source and the value it
/// keeps once detached.
#[derive(Debug, Default)]
pub(crate) struct CustomEvents {
    values: FxHashMap<InstanceId, f32>,
    sources: FxHashMap<InstanceId, Option<InstanceId>>,
    held: FxHashMap<InstanceId, f32>,
    refused: FxHashSet<InstanceId>,
}

impl CustomEvents {
    pub(crate) fn attached(&self, dom: &Dom, event: InstanceId) -> Vec<InstanceId> {
        let Some(class) = database().class_by_name("CustomEventReceiver") else {
            return Vec::new();
        };
        let Some(ids) = dom.instances_of(class.id) else {
            return Vec::new();
        };
        ids.into_iter()
            .filter(|&id| {
                dom.get(id).is_some()
                    && !dom.is_destroyed(id)
                    && self.active_source(dom, id) == Some(event)
            })
            .collect()
    }

    pub(crate) fn writing_source(&mut self, receiver: InstanceId, refused: bool) {
        if refused {
            self.refused.insert(receiver);
        } else {
            self.refused.remove(&receiver);
        }
    }

    fn value_of(&self, dom: &Dom, source: Option<InstanceId>) -> Option<f32> {
        source
            .filter(|&event| live_event(dom, event))
            .map(|event| self.values.get(&event).copied().unwrap_or(0.0))
    }

    fn active_source(&self, dom: &Dom, receiver: InstanceId) -> Option<InstanceId> {
        match self.sources.get(&receiver) {
            Some(source) => *source,
            None => dom.ref_property(receiver, "Source"),
        }
    }

    /// Update attachment state for a journal entry and return what has to
    /// fire in Lua once the world borrow is released.
    pub(crate) fn note_change(&mut self, dom: &Dom, change: &Change) -> Option<Pending> {
        match change {
            Change::Created(id) => {
                if dom.is_a(*id, "CustomEventReceiver") && !self.sources.contains_key(id) {
                    self.sources.insert(*id, dom.ref_property(*id, "Source"));
                }
                None
            }
            Change::Property { id, property } => {
                if !dom.is_a(*id, "CustomEventReceiver")
                    || dom.database().property(*property).name != "Source"
                {
                    return None;
                }
                let old = self.sources.get(id).copied().flatten();
                let new = dom.ref_property(*id, "Source");
                self.sources.insert(*id, new);
                let refused = self.refused.remove(id);
                if old == new {
                    return None;
                }
                let held = self.held.get(id).copied().unwrap_or(0.0);
                let previous = self.value_of(dom, old).unwrap_or(held);
                let next = match self.value_of(dom, new) {
                    Some(value) => value,
                    None if new.is_none() && !refused => 0.0,
                    None => previous,
                };
                self.held.insert(*id, next);
                Some(Pending::Source {
                    receiver: *id,
                    old,
                    new,
                    value: (next != previous).then_some(next),
                })
            }
            Change::Destroyed(id) => Some(Pending::Destroyed(*id)),
            Change::Collected(id) => {
                self.forget(*id);
                None
            }
            _ => None,
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.values.remove(&id);
        self.sources.remove(&id);
        self.held.remove(&id);
        self.refused.remove(&id);
    }

    fn destroy(&mut self, dom: &Dom, id: InstanceId) -> Destroyed {
        if dom.is_a(id, "CustomEventReceiver") {
            let source = match self.sources.get(&id) {
                Some(source) => *source,
                None => dom.ref_property(id, "Source"),
            };
            if let Some(value) = self.value_of(dom, source) {
                self.held.insert(id, value);
            }
            self.sources.remove(&id);
            Destroyed::Receiver { source }
        } else if dom.is_a(id, "CustomEvent") {
            let receivers = self.attached(dom, id);
            let value = self.values.remove(&id).unwrap_or(0.0);
            for &receiver in &receivers {
                self.sources.insert(receiver, None);
                self.held.insert(receiver, value);
            }
            Destroyed::Event { receivers }
        } else {
            Destroyed::Other
        }
    }
}

fn live_event(dom: &Dom, id: InstanceId) -> bool {
    dom.get(id).is_some() && !dom.is_destroyed(id) && dom.is_a(id, "CustomEvent")
}

enum Destroyed {
    Receiver { source: Option<InstanceId> },
    Event { receivers: Vec<InstanceId> },
    Other,
}

/// Track CustomEventReceivers when a DataModel starts, recording the
/// Source each already loaded instance has.
pub(crate) fn tracked(dom: &mut Dom) -> CustomEvents {
    let mut events = CustomEvents::default();
    let Some(class) = database().class_by_name("CustomEventReceiver") else {
        return events;
    };
    dom.track_class(class.id);
    if let Some(ids) = dom.instances_of(class.id) {
        for id in ids {
            if dom.get(id).is_some() && !dom.is_destroyed(id) {
                events.sources.insert(id, dom.ref_property(id, "Source"));
            }
        }
    }
    events
}

pub(crate) fn apply(lua: &Lua, pending: Pending) {
    match pending {
        Pending::Source {
            receiver,
            old,
            new,
            value,
        } => {
            let live = |id: Option<InstanceId>| {
                id.filter(|&event| with_world(lua, |w| live_event(&w.dom, event)))
            };
            let old_event = live(old);
            let new_event = live(new);
            if let Some(old_event) = old_event {
                fire_event(
                    lua,
                    old_event,
                    "ReceiverDisconnected",
                    &[instance_value(lua, receiver)],
                );
                fire_event(
                    lua,
                    receiver,
                    "EventDisconnected",
                    &[instance_value(lua, old_event)],
                );
            }
            if let Some(new_event) = new_event {
                fire_event(
                    lua,
                    new_event,
                    "ReceiverConnected",
                    &[instance_value(lua, receiver)],
                );
                fire_event(
                    lua,
                    receiver,
                    "EventConnected",
                    &[instance_value(lua, new_event)],
                );
            }
            if let Some(value) = value {
                fire_event(
                    lua,
                    receiver,
                    "SourceValueChanged",
                    &[LuaValue::Number(f64::from(value))],
                );
            }
        }
        Pending::Destroyed(id) => {
            let destroyed = with_world(lua, |w| w.custom_events.destroy(&w.dom, id));
            match destroyed {
                Destroyed::Receiver {
                    source: Some(event),
                } => {
                    fire_event(
                        lua,
                        event,
                        "ReceiverDisconnected",
                        &[instance_value(lua, id)],
                    );
                }
                Destroyed::Event { receivers } => {
                    for receiver in receivers {
                        fire_event(
                            lua,
                            receiver,
                            "EventDisconnected",
                            &[instance_value(lua, id)],
                        );
                    }
                }
                Destroyed::Receiver { source: None } | Destroyed::Other => {}
            }
        }
    }
}

fn instance_value(lua: &Lua, id: InstanceId) -> LuaValue {
    push_instance(lua, id)
        .map(LuaValue::UserData)
        .unwrap_or(LuaValue::Nil)
}

fn fire_event(lua: &Lua, id: InstanceId, event: &'static str, args: &[LuaValue]) {
    let alive = with_world(lua, |w| w.dom.get(id).is_some() && !w.dom.is_destroyed(id));
    if alive {
        fire(lua, &SignalKey::event(id, event), args);
    }
}

fn get_attached_receivers(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let receivers = with_world(lua, |w| w.custom_events.attached(&w.dom, this));
    crate::api::methods::ret_instances(lua, &receivers)
}

fn set_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let value = match a.get(0) {
        LuaValue::Nil => return Err(a.missing(0)),
        v => number_of(v)
            .ok_or_else(|| a.cast_error(0, "float"))?
            .clamp(0.0, 1.0) as f32,
    };
    let receivers = with_world(lua, |w| {
        let previous = w.custom_events.values.get(&this).copied().unwrap_or(0.0);
        if previous == value {
            return Vec::new();
        }
        w.custom_events.values.insert(this, value);
        w.custom_events.attached(&w.dom, this)
    });
    if !receivers.is_empty() {
        let arg = LuaValue::Number(f64::from(value));
        for receiver in receivers {
            fire_event(
                lua,
                receiver,
                "SourceValueChanged",
                std::slice::from_ref(&arg),
            );
        }
    }
    Outcome::ret(lua, ())
}

fn get_current_value(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let value = with_world(lua, |w| {
        let events = &w.custom_events;
        let source = events.active_source(&w.dom, this);
        events
            .value_of(&w.dom, source)
            .or_else(|| events.held.get(&this).copied())
            .unwrap_or(0.0)
    });
    Outcome::ret(lua, f64::from(value))
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("CustomEvent", "GetAttachedReceivers") => get_attached_receivers,
        ("CustomEvent", "SetValue") => set_value,
        ("CustomEventReceiver", "GetCurrentValue") => get_current_value,
        _ => return None,
    })
}
