use glam::Vec3;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{Value, Vector3};

use super::attachment::{project, unit};
use super::set_named;
use crate::runtime::world::World;

struct Pair {
    class: &'static str,
    primary: &'static str,
    secondary: &'static str,
    follows: bool,
}

const PAIRS: [Pair; 2] = [
    Pair {
        class: "AlignOrientation",
        primary: "PrimaryAxis",
        secondary: "SecondaryAxis",
        follows: false,
    },
    Pair {
        class: "LinearVelocity",
        primary: "PrimaryTangentAxis",
        secondary: "SecondaryTangentAxis",
        follows: true,
    },
];

fn pair(dom: &Dom, id: InstanceId, name: &str) -> Option<&'static Pair> {
    PAIRS
        .iter()
        .find(|pair| (pair.primary == name || pair.secondary == name) && dom.is_a(id, pair.class))
}

pub(super) fn pairs(dom: &Dom, id: InstanceId, name: &str) -> bool {
    pair(dom, id, name).is_some()
}

pub(super) fn seen_secondary(dom: &Dom, id: InstanceId) -> Option<Value> {
    if !dom.is_a(id, "AlignOrientation") {
        return None;
    }
    let primary = unit(dom.vector3_property(id, "PrimaryAxis")?)?;
    let stored = dom.vector3_property(id, "SecondaryAxis")?;
    let seen =
        unit(primary.cross(stored).cross(primary)).or_else(|| unit(Vec3::Z.cross(primary)))?;
    Some(Value::Vector3(Vector3(seen)))
}

pub(super) fn set(w: &mut World, id: InstanceId, name: &str, to: Vec3) -> Result<(), DomError> {
    let Some(pair) = pair(&w.dom, id, name) else {
        return Ok(());
    };
    let stored = |property| w.dom.vector3_property(id, property).and_then(unit);
    let (primary, secondary) = (stored(pair.primary), stored(pair.secondary));
    if name == pair.secondary {
        let kept = match primary {
            Some(primary) => project(to, primary),
            None => unit(to),
        };
        return match kept {
            Some(kept) => set_named(w, id, name, Value::Vector3(Vector3(kept + Vec3::ZERO))),
            None => Ok(()),
        };
    }
    let Some(to) = unit(to) else {
        return Ok(());
    };
    set_named(w, id, name, Value::Vector3(Vector3(to)))?;
    let turned = secondary.and_then(|secondary| {
        project(secondary, to)
            .or_else(|| unit(primary?.cross(secondary)).and_then(|across| unit(across.cross(to))))
    });
    match turned {
        Some(turned) if pair.follows => {
            set_named(w, id, pair.secondary, Value::Vector3(Vector3(turned)))
        }
        _ => Ok(()),
    }
}
