//! Firing signals: each handler now or deferred, and the signals every
//! journal entry fires.

use std::ops::Range;

use super::*;
use crate::runtime::scheduler::{MAX_DEFER_DEPTH, Queue};
use crate::runtime::signal::{SignalKind, Step};
use rook_reflection::PropertyId;
use rook_types::Value;

/// Fire a signal with already-converted arguments.
pub fn fire(lua: &Lua, key: &SignalKey, args: &[LuaValue]) {
    if let SignalKind::Event(event) = &key.kind {
        crate::api::methods::instances::collections::note_event(lua, key.instance, event, args);
    }
    fire_with(lua, key, || args.to_vec());
}

/// Fire a signal, asking `args` for each handler's arguments.
pub fn fire_with(lua: &Lua, key: &SignalKey, args: impl Fn() -> Vec<LuaValue>) {
    let (handlers, behavior) =
        with_world(lua, |w| (w.signals.take_handlers(key), w.signal_behavior));
    for (connection, handler) in handlers {
        // A stopped script's connections are disconnected.
        if let Handler::Call(f) = &handler
            && stopped_function(lua, f)
        {
            with_world(lua, |w| w.signals.disconnect(connection));
            continue;
        }
        match behavior {
            SignalBehavior::Deferred => with_world(lua, |w| {
                w.signals.claim(connection);
                let job = Job::Fire {
                    connection,
                    handler,
                    args: args(),
                };
                if !w.scheduler.defer_nested(job) {
                    w.push_log(
                        MessageType::Error,
                        format!("Maximum event re-entrancy depth exceeded for {MAX_DEFER_DEPTH}"),
                    );
                }
            }),
            SignalBehavior::Immediate => {
                if watchdog::overran() {
                    break;
                }
                if !with_world(lua, |w| w.signals.claim(connection)) {
                    continue;
                }
                let entered = with_world(lua, |w| w.signals.enter(connection));
                if let Err(e) = entered {
                    with_world(lua, |w| w.push_log(MessageType::Error, e.to_string()));
                    continue;
                }
                run_handler(lua, handler, args());
                with_world(lua, |w| w.signals.leave(connection));
            }
        }
    }
}

/// Fire the signals for every journal entry from `start` to the journal's
/// end as of this call. Entries added by handlers are dispatched by the
/// mutation that added them, so Immediate handlers nest the way Roblox's do.
/// Scripts an entry disables or moves out of where they run stop first.
/// A focused TextBox that moves, or whose ancestor does, loses focus here:
/// before the move's signals when it leaves the DataModel, after them when
/// it stays (measured; docs/behavior/gui/input.md#textbox).
pub fn dispatch(lua: &Lua, start: u64) {
    let end = with_world(lua, |w| w.dom.journal().end());
    dispatch_range(lua, start..end);
}

pub fn dispatch_range(lua: &Lua, Range { start, end }: Range<u64>) {
    if with_world(lua, |w| w.suppress_signals) {
        with_world(lua, |w| {
            crate::runtime::area::passed_unheard(w, &(start..end));
        });
        return;
    }
    record_dispatched(lua, start..end);
    fire_entries(lua, std::slice::from_ref(&(start..end)));
}

fn record_dispatched(lua: &Lua, Range { start, end }: Range<u64>) {
    with_world(lua, |w| {
        if let Some(seen) = &mut w.dispatched {
            match seen.last_mut() {
                Some(last) if last.start <= start && start <= last.end => {
                    last.end = last.end.max(end);
                }
                _ => seen.push(start..end),
            }
        }
    });
}

pub fn dispatch_unrecorded(lua: &Lua, start: u64) {
    let (mut seen, end) = with_world(lua, |w| {
        (
            w.dispatched.take().unwrap_or_default(),
            w.dom.journal().end(),
        )
    });
    seen.sort_unstable_by_key(|range| range.start);
    let mut unseen = Vec::new();
    let mut next = start;
    for range in seen {
        if next < range.start.min(end) {
            unseen.push(next..range.start.min(end));
        }
        next = next.max(range.end);
    }
    if next < end {
        unseen.push(next..end);
    }
    if !unseen.is_empty() {
        fire_entries(lua, &unseen);
    }
}

fn fire_entries(lua: &Lua, ranges: &[Range<u64>]) {
    let positions = || ranges.iter().cloned().flatten();
    rook_types::count!(
        JournalReadSignals,
        ranges
            .iter()
            .map(|r| r.end.saturating_sub(r.start))
            .sum::<u64>()
    );
    let mut destroyed: Vec<InstanceId> = Vec::new();
    let (has_collections, once_heard) = with_world(lua, |w| {
        let once_heard = crate::runtime::area::events_once_heard(w, ranges);
        (!w.collections.states.is_empty(), once_heard)
    });
    for pos in positions() {
        let quiet = with_world(lua, |w| crate::runtime::area::quiet(w, pos));
        let mut moved_focus = None;
        let mut moved = None;
        let mut stopped = Vec::new();
        let mut custom_action = None;
        let mut lost_input = None;
        let steps = with_world(lua, |w| {
            crate::runtime::area::note_change(w, pos);
            let change = w.dom.journal().get(pos)?;
            custom_action = w.custom_events.note_change(&w.dom, change);
            lost_input = crate::runtime::area::losing_input(w, pos);
            w.model_turns.note_change(change);
            stopped = crate::api::scripts::stopped_by(w, change);
            match change {
                Change::Destroyed(id) => destroyed.push(*id),
                Change::Reparented {
                    id,
                    subtree,
                    new_ancestors,
                    ..
                } => {
                    moved = Some(*id);
                    let left = new_ancestors.last() != Some(&w.dom.root());
                    moved_focus = (w.gui.focus())
                        .filter(|f| subtree.contains(f))
                        .map(|f| (f, left));
                }
                _ => {}
            }
            let starts = crate::api::scripts::started_by(w, change);
            w.starting.extend(&starts);
            if starts.is_empty() && (quiet || w.signals.is_empty() && !has_collections) {
                return None;
            }
            let edge = tag_edge(w, pos);
            let mut steps = crate::runtime::signal::expand(
                w.dom.journal().get(pos)?,
                &starts,
                &w.signals,
                &w.collections,
                &w.dom,
                &w.gripless_tools,
            );
            steps.extend(edge);
            Some(steps)
        });
        if let Some(id) = moved {
            with_world(lua, |w| crate::runtime::area::retire_mice(w, id));
        }
        for script in stopped {
            crate::api::scripts::stop_script(lua, script);
        }
        if let Some((id, true)) = moved_focus {
            crate::runtime::area::focus_moved(lua, id);
        }
        if let Some(action) = custom_action {
            crate::api::methods::instances::custom_events::apply(lua, action);
        }
        if let Some(lost) = lost_input {
            crate::runtime::area::lost_input(lua, lost);
        }
        for step in steps.into_iter().flatten() {
            match step {
                Step::Fire(firing) => fire_firing(lua, &firing),
                Step::Start(script) => start_script(lua, script),
            }
        }
        if has_collections && !quiet {
            let change = with_world(lua, |w| w.dom.journal().get(pos).cloned());
            if let Some(change) = change {
                crate::api::methods::instances::collections::on_change(lua, &change);
            }
        }
        if let Some((id, false)) = moved_focus {
            crate::runtime::area::focus_moved(lua, id);
        }
    }
    for (id, event) in once_heard {
        fire(lua, &SignalKey::event(id, event), &[]);
    }
    crate::runtime::area::heard(lua, ranges);
    if !destroyed.is_empty() {
        with_world(lua, |w| {
            for &id in &destroyed {
                w.custom_logs.forget(id);
            }
        });
        with_world(lua, |w| {
            for id in destroyed {
                w.signals.disconnect_instance(id);
                w.actors.forget(id);
                crate::runtime::area::destroyed(w, id);
                w.gripless_tools.remove(&id);
            }
        });
    }
    let has_collections = with_world(lua, |w| !w.collections.states.is_empty());
    if has_collections && let Err(e) = crate::api::methods::instances::collections::reconcile(lua) {
        with_world(lua, |w| w.push_log(MessageType::Error, e.0));
    }
}

pub fn fire_firing(lua: &Lua, firing: &Firing) {
    if let Some(args) = firing_args(lua, firing) {
        fire(lua, &firing.key, &args);
    }
}

pub fn fire_change(lua: &Lua, id: InstanceId, property: PropertyId) {
    let change = Change::Property { id, property };
    let steps = with_world(lua, |w| {
        crate::runtime::signal::expand(
            &change,
            &[],
            &w.signals,
            &w.collections,
            &w.dom,
            &w.gripless_tools,
        )
    });
    for step in steps {
        if let Step::Fire(firing) = step {
            fire_firing(lua, &firing);
        }
    }
    if with_world(lua, |w| !w.collections.states.is_empty()) {
        crate::api::methods::instances::collections::on_change(lua, &change);
    }
}

pub fn write_then_take_back(lua: &Lua, id: InstanceId, property: PropertyId, refused: Value) {
    let (held, start) = with_world(lua, |w| {
        (w.dom.property(id, property), w.dom.journal().end())
    });
    let Some(held) = held else {
        return;
    };
    let written = with_world(lua, |w| {
        let written = w.dom.set_property(id, property, refused.clone());
        written.map(|()| w.dom.journal().end())
    });
    let Ok(end) = written else {
        return;
    };
    record_dispatched(lua, start..end);
    fire_only(lua, id, property, &SignalKind::Event("Changed"));
    let start = with_world(lua, |w| w.dom.journal().end());
    let restored = with_world(lua, |w| {
        if w.dom.property(id, property) != Some(refused) {
            return Ok(());
        }
        w.dom.set_property(id, property, held)
    });
    if let Err(e) = restored {
        with_world(lua, |w| w.push_log(MessageType::Error, e.to_string()));
    }
    dispatch(lua, start);
    fire_only(lua, id, property, &SignalKind::Property(property));
}

fn fire_only(lua: &Lua, id: InstanceId, property: PropertyId, kind: &SignalKind) {
    let change = Change::Property { id, property };
    let steps = with_world(lua, |w| {
        crate::runtime::signal::expand(
            &change,
            &[],
            &w.signals,
            &w.collections,
            &w.dom,
            &w.gripless_tools,
        )
    });
    for step in steps {
        if let Step::Fire(firing) = step
            && firing.key.kind == *kind
        {
            fire_firing(lua, &firing);
        }
    }
}

/// How deep scripts may start inside one another. One started deeper waits
/// for the frame's `task` threads, so a script that clones itself without
/// end takes frames, not the stack.
const MAX_NESTED_STARTS: u32 = 10;

/// Run a script a change made runnable: inside the assignment that did it
/// with Immediate signals (measured), and on the deferred queue, behind the
/// handlers already there, with Deferred ones.
fn start_script(lua: &Lua, script: InstanceId) {
    let now = with_world(lua, |w| {
        if w.signal_behavior == SignalBehavior::Deferred {
            w.scheduler.defer(Job::Start(script));
            false
        } else if w.nested_starts == MAX_NESTED_STARTS {
            w.scheduler.schedule(Queue::Task, 0.0, Job::Start(script));
            false
        } else {
            w.nested_starts += 1;
            true
        }
    });
    if now {
        crate::api::scripts::start_chosen(lua, script);
        with_world(lua, |w| w.nested_starts -= 1);
    }
}

/// Convert a firing's arguments. `None` means the firing doesn't apply
/// (ValueBase `Changed` only fires for `Value`).
fn firing_args(lua: &Lua, firing: &Firing) -> Option<Vec<LuaValue>> {
    let inst = |id| push_instance(lua, id).ok().map(LuaValue::UserData);
    Some(match &firing.args {
        FireArgs::None => Vec::new(),
        FireArgs::Instance(id) => vec![inst(*id)?],
        FireArgs::Ancestry { child, parent } => vec![
            inst(*child)?,
            parent.and_then(inst).unwrap_or(LuaValue::Nil),
        ],
        FireArgs::Attribute(name) | FireArgs::Tag(name) => {
            vec![LuaValue::String(lua.create_string(name).ok()?)]
        }
        FireArgs::Item(item, name) => vec![
            inst(*item)?,
            LuaValue::String(lua.create_string(name).ok()?),
        ],
        FireArgs::Health(pid) => {
            // `Health` reads the stored `Health_XML`.
            let changed = with_world(lua, |w| w.dom.database().property(*pid).name);
            if !matches!(changed, "Health_XML" | "MaxHealth") {
                return None;
            }
            vec![crate::api::instance::read_property(lua, firing.key.instance, "Health").ok()?]
        }
        FireArgs::Mouse => vec![
            crate::runtime::area::equipped_mouse(lua, firing.key.instance)
                .and_then(inst)
                .unwrap_or(LuaValue::Nil),
        ],
        FireArgs::SkyChanged(sky_changed) => vec![LuaValue::Boolean(*sky_changed)],
        FireArgs::Property(pid) => {
            let id = firing.key.instance;
            let (is_value_base, name) = with_world(lua, |w| {
                let db = w.dom.database();
                let name = crate::api::properties::changed_name(w, id, db.property(*pid).name);
                (w.dom.is_a(id, "ValueBase"), name)
            });
            if is_value_base {
                // Confirmed: creator-docs ValueBase classes: Changed fires
                // with the new value, and only for Value.
                if name != "Value" {
                    return None;
                }
                vec![crate::api::instance::read_property(lua, id, name).ok()?]
            } else {
                vec![LuaValue::String(lua.create_string(name).ok()?)]
            }
        }
    })
}

fn tag_edge(w: &mut crate::runtime::world::World, pos: u64) -> Option<Step> {
    let Change::TagPresence { tag, .. } = w.dom.journal().get(pos)? else {
        return None;
    };
    let service = w.dom.find_service("CollectionService")?;
    let key = |event| crate::runtime::signal::SignalKey::event(service, event);
    let (added, removed) = (key("TagAdded"), key("TagRemoved"));
    if !w.signals.has_connections(&added) && !w.signals.has_connections(&removed) {
        return None;
    }
    let tag = tag.clone();
    let present = w.dom.tag_in_use(&tag);
    let changed = if present {
        w.present_tags.insert(tag.clone())
    } else {
        w.present_tags.remove(&tag)
    };
    let key = if present { added } else { removed };
    if !changed || !w.signals.has_connections(&key) {
        return None;
    }
    Some(Step::Fire(Firing {
        key,
        args: FireArgs::Tag(tag),
    }))
}
