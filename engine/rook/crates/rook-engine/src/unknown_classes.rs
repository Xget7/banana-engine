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
                    ignore_stale(dom.destroy(id));
                }
            }
            building::ensure_camera(dom, self.role);
            start
        };
        self.runtime.dispatch_since(start);
    }
}
