use rook_dom::InstanceId;
use rook_reflection::PropertyId;
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::runtime::world::World;

#[derive(Debug, Default)]
pub struct Styled(pub FxHashMap<InstanceId, FxHashSet<PropertyId>>);

impl Styled {
    pub fn unstyled(&self, w: &World, id: InstanceId, property: PropertyId) -> Option<Value> {
        let fields = self.0.get(&id)?;
        let dom = &w.dom;
        if !fields.contains(&property) {
            let key = dom.database().property(property).name;
            let stored = crate::api::properties::stored_property(w, id, key)?;
            if !fields.contains(&stored) {
                return None;
            }
        }
        dom.default_value(dom.get(id)?.class, property)
    }

    pub fn is_styled(&self, id: InstanceId, property: PropertyId) -> bool {
        (self.0.get(&id)).is_some_and(|names| names.contains(&property))
    }

    pub fn remove(&mut self, id: InstanceId, property: PropertyId) -> bool {
        (self.0.get_mut(&id)).is_some_and(|names| names.remove(&property))
    }
}
