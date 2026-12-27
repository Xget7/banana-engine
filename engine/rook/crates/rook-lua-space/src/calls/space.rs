use rbx_types::Ray;
use rook_dom::InstanceId;
use rook_types::CFrame;

use crate::Runtime;
use crate::api::methods::terrain::MaterialSlotChange;
use crate::space_area::SPACE;

pub trait SpaceRuntime {
    #[allow(clippy::too_many_arguments)]
    fn world_drag_start(
        &self,
        player: InstanceId,
        detector: InstanceId,
        clicked_part: InstanceId,
        ray: Ray,
        view_frame: CFrame,
        hit_frame: CFrame,
        mode_switch: bool,
    ) -> bool;
    fn world_drag_continue(
        &self,
        player: InstanceId,
        detector: InstanceId,
        ray: Ray,
        view_frame: CFrame,
        mode_switch: bool,
    ) -> bool;
    fn world_drag_end(&self, player: InstanceId, detector: InstanceId) -> bool;
    fn world_drag_cancel(&self, player: InstanceId) -> bool;
    fn step_world_drags(&self, dt: f64);
    fn update_sensor(&self, sensor: InstanceId);
    fn sense_first(&self, sensor: InstanceId);
    fn dispatch_replicated(&self, start: u64);
    fn take_material_slot_changes(&self) -> Vec<MaterialSlotChange>;
    fn material_slots(&self) -> Vec<MaterialSlotChange>;
    fn material_slot_replicated(&self, change: MaterialSlotChange);
}

impl SpaceRuntime for Runtime {
    #[allow(clippy::too_many_arguments)]
    fn world_drag_start(
        &self,
        player: InstanceId,
        detector: InstanceId,
        clicked_part: InstanceId,
        ray: Ray,
        view_frame: CFrame,
        hit_frame: CFrame,
        mode_switch: bool,
    ) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::start(
                self.lua(),
                player,
                detector,
                clicked_part,
                ray,
                view_frame,
                hit_frame,
                mode_switch,
            );
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn world_drag_continue(
        &self,
        player: InstanceId,
        detector: InstanceId,
        ray: Ray,
        view_frame: CFrame,
        mode_switch: bool,
    ) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::continue_drag(
                self.lua(),
                player,
                detector,
                ray,
                view_frame,
                mode_switch,
            );
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn world_drag_end(&self, player: InstanceId, detector: InstanceId) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::end(self.lua(), player, Some(detector));
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn world_drag_cancel(&self, player: InstanceId) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::cancel_player(self.lua(), player);
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn step_world_drags(&self, dt: f64) {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            crate::api::methods::world_drag::step_physical(self.lua(), dt);
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn update_sensor(&self, sensor: InstanceId) {
        self.guarded(|| crate::api::methods::physics::sensors::update(self.lua(), sensor));
    }

    fn sense_first(&self, sensor: InstanceId) {
        self.guarded(|| crate::api::methods::physics::sensors::first(self.lua(), sensor));
    }

    fn dispatch_replicated(&self, start: u64) {
        let (pending, end) = {
            let w = self.world();
            (
                w.area[SPACE].procedural_models.pending(),
                w.dom.journal().end(),
            )
        };
        self.dispatch_since(start);
        let w = &mut *self.world_mut();
        w.area[SPACE]
            .procedural_models
            .settle_replicated(&w.dom, start..end, &pending);
    }

    fn take_material_slot_changes(&self) -> Vec<MaterialSlotChange> {
        self.world_mut().area[SPACE].material_slots.take_changes()
    }

    fn material_slots(&self) -> Vec<MaterialSlotChange> {
        self.world().area[SPACE].material_slots.all()
    }

    fn material_slot_replicated(&self, change: MaterialSlotChange) {
        self.world_mut().area[SPACE].material_slots.apply(change);
    }
}
