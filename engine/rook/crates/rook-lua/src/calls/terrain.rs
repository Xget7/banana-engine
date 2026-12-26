use crate::Runtime;

impl Runtime {
    pub fn take_material_slot_changes(&self) -> Vec<crate::MaterialSlotChange> {
        self.world_mut().material_slots.take_changes()
    }

    pub fn material_slots(&self) -> Vec<crate::MaterialSlotChange> {
        self.world().material_slots.all()
    }

    pub fn material_slot_replicated(&self, change: crate::MaterialSlotChange) {
        self.world_mut().material_slots.apply(change);
    }
}
