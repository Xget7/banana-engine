use crate::interface_area::INTERFACE;
use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_reflection::PropertyId;
use rook_types::Value;

use super::Styles;
use crate::runtime::ctx::with_world;
use crate::runtime::signal::{FireArgs, Firing, SignalKey, SignalKind};
use crate::runtime::threads::{fire, fire_firing};

impl Styles {
    pub(crate) fn watch(&mut self, dom: &Dom, id: InstanceId, property: PropertyId) {
        if self.watched.contains_key(&(id, property)) {
            return;
        }
        let styled = self.styled_value(dom, id, property);
        self.watched.insert((id, property), styled);
    }

    fn styled_value(&self, dom: &Dom, id: InstanceId, property: PropertyId) -> Option<Value> {
        if !self.reached.contains(&id) {
            return None;
        }
        (self.given_value(id, property).cloned())
            .or_else(|| dom.default_value(dom.get(id)?.class, property))
    }

    pub(super) fn has_moved(&self, dom: &Dom, id: InstanceId) -> bool {
        !self.moved.is_empty()
            && std::iter::successors(Some(id), |&at| dom.parent(at))
                .any(|at| self.moved.contains(&at))
    }

    fn take_news(&mut self, dom: &Dom) -> (Vec<Firing>, Vec<InstanceId>) {
        let mut firings = Vec::new();
        let watched: Vec<(InstanceId, PropertyId)> = self.watched.keys().copied().collect();
        for (id, property) in watched {
            if dom.is_destroyed(id) {
                continue;
            }
            let now = self.styled_value(dom, id, property);
            let last = self.watched.insert((id, property), now.clone());
            if last.is_some_and(|last| last != now) {
                firings.push(Firing {
                    key: SignalKey {
                        instance: id,
                        kind: SignalKind::StyledProperty(property),
                    },
                    args: FireArgs::None,
                });
            }
        }
        self.moved.clear();
        (firings, self.restyled.drain().collect())
    }
}

pub(crate) fn tell_observers(lua: &Lua) {
    let (firings, restyled) = with_world(lua, |w| w.area[INTERFACE].styles.take_news(&w.dom));
    for id in restyled {
        fire(lua, &SignalKey::event(id, "StyledPropertiesChanged"), &[]);
    }
    for firing in &firings {
        fire_firing(lua, firing);
    }
}
