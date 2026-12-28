use super::*;
use rook_dom::ignore_stale;
use rustc_hash::FxHashSet;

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
            let hidden: FxHashSet<_> = (unknown.iter())
                .flat_map(|&root| std::iter::once(root).chain(dom.descendants(root)))
                .collect();
            let kept: FxHashSet<_> = (hidden.iter().copied())
                .filter(|&id| {
                    readable(dom, id)
                        && (dom.content_referrers(id).iter())
                            .any(|(holder, _)| !hidden.contains(holder))
                })
                .collect();
            for root in unknown {
                let mut left_out = vec![root];
                left_out.extend(dom.descendants(root));
                for id in left_out.into_iter().rev() {
                    for (holder, property) in dom.referrers(id).to_vec() {
                        if !(kept.contains(&id) && dom.is_a(holder, "ObjectValue")) {
                            ignore_stale(dom.set_property(holder, property, Value::Ref(None)));
                        }
                    }
                    if !readable(dom, id) {
                        for (holder, property) in dom.content_referrers(id).to_vec() {
                            let none = Value::Content(rook_types::Content::none());
                            ignore_stale(dom.set_property(holder, property, none));
                        }
                    }
                    let holders = (!kept.contains(&id)).then(|| dom.attribute_holders(id));
                    for holder in holders.into_iter().flatten().collect::<Vec<_>>() {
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
                    if kept.contains(&id) {
                        ignore_stale(dom.set_parent(id, None));
                    } else {
                        ignore_stale(dom.destroy(id));
                    }
                }
            }
            building::ensure_camera(dom, self.role);
            start
        };
        self.runtime.dispatch_since(start);
    }
}

fn readable(dom: &rook_dom::Dom, id: rook_dom::InstanceId) -> bool {
    !dom.is_unknown_class(id)
        && (matches!(dom.class_name(id), "Script" | "ModuleScript")
            || !dom.is_a(id, "LuaSourceContainer"))
}
