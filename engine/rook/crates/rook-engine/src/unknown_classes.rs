use super::*;
use rook_dom::ignore_stale;

impl DataModel {
    pub(crate) fn leave_out_unknown_classes(&self) {
        let start = {
            let mut world = self.runtime.world_mut();
            let dom = &mut world.dom;
            let unknown: Vec<_> = dom.ids().filter(|&id| dom.is_unknown_class(id)).collect();
            if unknown.is_empty() {
                return;
            }
            let start = dom.journal().end();
            for root in unknown {
                let mut left_out = vec![root];
                left_out.extend(dom.descendants(root));
                for id in left_out.into_iter().rev() {
                    for (holder, property) in dom.referrers(id).to_vec() {
                        ignore_stale(dom.set_property(holder, property, Value::Ref(None)));
                    }
                    for holder in dom.attribute_holders(id).collect::<Vec<_>>() {
                        let names: Vec<String> = (dom.get(holder).into_iter())
                            .flat_map(|instance| instance.attributes.iter())
                            .filter(|(_, value)| dom.attribute_target(value) == Some(id))
                            .map(|(name, _)| name.to_string())
                            .collect();
                        for name in names {
                            let nil = Some(Value::Ref(None));
                            ignore_stale(dom.set_attribute(holder, &name, nil));
                        }
                    }
                    ignore_stale(dom.destroy(id));
                }
            }
            building::ensure_camera(dom, self.role);
            start
        };
        self.runtime.dispatch_since(start);
    }
}
