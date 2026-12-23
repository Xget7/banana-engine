use rbx_types::SecurityCapabilities;
use rook_types::Value;

use crate::{Dom, InstanceId};

impl Dom {
    pub fn sandbox_grant(&self, id: InstanceId) -> Option<u64> {
        if !self.any_sandboxed {
            return None;
        }
        let above = self.sandbox_within(self.parent(id));
        let own = self.capability_bits(id);
        if self.is_sandboxed(id) {
            Some(above.unwrap_or(u64::MAX) & own)
        } else {
            above.map(|bits| bits & own)
        }
    }

    pub(crate) fn sandbox_within(&self, parent: Option<InstanceId>) -> Option<u64> {
        if !self.any_sandboxed {
            return None;
        }
        let parent = parent?;
        std::iter::once(parent)
            .chain(self.ancestors(parent))
            .filter(|&a| self.is_sandboxed(a))
            .fold(None, |held, a| {
                Some(held.unwrap_or(u64::MAX) & self.capability_bits(a))
            })
    }

    pub(crate) fn keep_sandboxed(&mut self, id: InstanceId, bits: u64) {
        let mut subtree = vec![id];
        self.collect_descendants(id, &mut subtree);
        if !subtree.iter().any(|&d| self.is_a(d, "LuaSourceContainer")) {
            return;
        }
        let kept = if self.is_sandboxed(id) || self.is_a(id, "LuaSourceContainer") {
            bits & self.capability_bits(id)
        } else {
            bits
        };
        let capabilities = Value::SecurityCapabilities(SecurityCapabilities::from_bits(kept));
        let (sandboxed_prop, capabilities_prop) = (self.sandboxed_prop, self.capabilities_prop);
        let _ = self.set_property(id, capabilities_prop, capabilities);
        let _ = self.set_property(id, sandboxed_prop, Value::Bool(true));
    }

    fn is_sandboxed(&self, id: InstanceId) -> bool {
        matches!(
            self.property(id, self.sandboxed_prop),
            Some(Value::Bool(true))
        )
    }

    fn capability_bits(&self, id: InstanceId) -> u64 {
        match self.property(id, self.capabilities_prop) {
            Some(Value::SecurityCapabilities(set)) => set.bits(),
            _ => 0,
        }
    }
}
