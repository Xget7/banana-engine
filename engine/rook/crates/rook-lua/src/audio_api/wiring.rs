//! Audio Wires' connectivity as of the last dispatched journal change, so
//! every wirable instance's `WiringChanged` fires once per connection or
//! disconnection. The rules for which Wires connect are
//! [`super::connections`]'s.

use std::sync::LazyLock;

use rook_dom::{Change, Dom, InstanceId};
use rook_reflection::ClassId;

use super::{connections, pins};
use crate::runtime::world::World;
use crate::space_area::SPACE;

/// One connected Wire as scripts see it: which pin on each end carries the
/// stream. Equality includes the pins, so changing a pin from one valid
/// name to another disconnects the old and connects the new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wiring {
    pub wire: InstanceId,
    pub from: InstanceId,
    pub to: InstanceId,
    pub from_pin: String,
    pub to_pin: String,
}

/// One end's `WiringChanged` firing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiringEvent {
    pub instance: InstanceId,
    pub connected: bool,
    pub pin: String,
    pub wire: InstanceId,
    pub other: InstanceId,
}

/// The connected Wires among `wires`, with their pin names.
pub fn wiring_from(dom: &Dom, wires: &[InstanceId]) -> Vec<Wiring> {
    connections(dom, wires)
        .into_iter()
        .map(|c| Wiring {
            wire: c.wire,
            from: c.from,
            to: c.to,
            from_pin: dom
                .string_property(c.wire, "SourceName")
                .unwrap_or_default(),
            to_pin: dom
                .string_property(c.wire, "TargetName")
                .unwrap_or_default(),
        })
        .collect()
}

pub(crate) fn wire_class() -> ClassId {
    static CLASS: LazyLock<ClassId> = LazyLock::new(|| {
        (rook_reflection::database().class_by_name("Wire"))
            .expect("Wire")
            .id
    });
    *CLASS
}

pub fn wiring_now(dom: &Dom) -> Vec<Wiring> {
    rook_types::count!(AudioWiringScans, 1);
    let root = dom.root();
    let wires: Vec<InstanceId> = (dom.each_of(wire_class()))
        .filter(|&id| dom.is_ancestor_of(root, id))
        .collect();
    wiring_from(dom, &wires)
}

/// The firings taking the connected set from `previous` to `current`:
/// disconnects first, then connects, each wire's source end before its
/// target. Inference: Studio's order between wires and ends isn't
/// documented.
pub fn wiring_changes(previous: &[Wiring], current: &[Wiring]) -> Vec<WiringEvent> {
    let mut out = Vec::new();
    let mut disconnect = |w: &Wiring| {
        out.push(WiringEvent {
            instance: w.from,
            connected: false,
            pin: w.from_pin.clone(),
            wire: w.wire,
            other: w.to,
        });
        out.push(WiringEvent {
            instance: w.to,
            connected: false,
            pin: w.to_pin.clone(),
            wire: w.wire,
            other: w.from,
        });
    };
    for old in previous.iter().filter(|w| !current.contains(w)) {
        disconnect(old);
    }
    let mut connect = |w: &Wiring| {
        out.push(WiringEvent {
            instance: w.from,
            connected: true,
            pin: w.from_pin.clone(),
            wire: w.wire,
            other: w.to,
        });
        out.push(WiringEvent {
            instance: w.to,
            connected: true,
            pin: w.to_pin.clone(),
            wire: w.wire,
            other: w.from,
        });
    };
    for new in current.iter().filter(|w| !previous.contains(w)) {
        connect(new);
    }
    out
}

/// Refresh the baseline to the Wires in the DataModel now, without firing.
/// Called before scripts start, so Wires loaded with the place or built by
/// the engine aren't reported when a script first connects to
/// `WiringChanged`.
pub fn reset_wiring(w: &World) {
    *w.area[SPACE].audio.wiring.borrow_mut() = Some(wiring_now(&w.dom));
}

/// Whether a journal entry can change which Wires connect: a Wire's
/// property, or a move or destruction that touches a Wire or a wirable
/// class. Property changes on other instances and moves that don't touch
/// the graph leave the connected set as it was.
pub fn touches_wiring(dom: &Dom, change: &Change) -> bool {
    let wirable = |id: InstanceId| {
        let class = dom.class_name(id);
        class == "Wire" || pins(class).is_some()
    };
    match change {
        Change::Property { id, .. } => dom.class_name(*id) == "Wire",
        Change::Reparented { subtree, .. } => subtree.iter().any(|&id| wirable(id)),
        Change::Destroying(id) | Change::Destroyed(id) | Change::Collected(id) => {
            dom.get(*id).is_some_and(|_| wirable(*id))
        }
        _ => false,
    }
}

/// Advance the stored connected set to the DataModel's Wires now and
/// return the firings that changed it. Only called when a journal entry
/// touched a Wire or a wirable instance (`touches_wiring`).
pub fn take_wiring_changes(w: &World) -> Vec<WiringEvent> {
    let current = wiring_now(&w.dom);
    let previous = w.area[crate::space_area::SPACE]
        .audio
        .wiring
        .borrow_mut()
        .replace(current.clone())
        .unwrap_or_else(|| current.clone());
    wiring_changes(&previous, &current)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::Runtime;
    use crate::runtime::scheduler::Clock;

    #[test]
    fn many_scripts_start_in_time_in_a_large_place() {
        let mut dom = Dom::new();
        let root = dom.root();
        for _ in 0..50_000 {
            let folder = dom.create_by_name("Folder").unwrap();
            dom.set_parent(folder, Some(root)).unwrap();
        }
        let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let started = Instant::now();
        for _ in 0..1_000 {
            rt.run_source("start", "local _ = 1", None).unwrap();
        }
        let took = started.elapsed();
        println!("1,000 scripts started in {took:?}");
        assert!(took < Duration::from_secs(1), "{took:?}");
    }

    #[test]
    fn diffs_report_disconnects_then_connects_on_both_ends() {
        let mut dom = Dom::new();
        let a = dom.create_by_name("AudioPlayer").unwrap();
        let b = dom.create_by_name("AudioEmitter").unwrap();
        let w = dom.create_by_name("Wire").unwrap();
        let old = Wiring {
            wire: w,
            from: a,
            to: b,
            from_pin: "Output".into(),
            to_pin: "Input".into(),
        };
        assert!(wiring_changes(std::slice::from_ref(&old), std::slice::from_ref(&old)).is_empty());
        // A change of valid pin name is a disconnect then a connect.
        let new = Wiring {
            from_pin: "Left".into(),
            ..old.clone()
        };
        assert_eq!(
            wiring_changes(std::slice::from_ref(&old), std::slice::from_ref(&new)),
            [
                WiringEvent {
                    instance: a,
                    connected: false,
                    pin: "Output".into(),
                    wire: w,
                    other: b,
                },
                WiringEvent {
                    instance: b,
                    connected: false,
                    pin: "Input".into(),
                    wire: w,
                    other: a,
                },
                WiringEvent {
                    instance: a,
                    connected: true,
                    pin: "Left".into(),
                    wire: w,
                    other: b,
                },
                WiringEvent {
                    instance: b,
                    connected: true,
                    pin: "Input".into(),
                    wire: w,
                    other: a,
                },
            ]
        );
    }
}
