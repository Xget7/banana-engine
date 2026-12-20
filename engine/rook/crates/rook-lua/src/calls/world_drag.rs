use rbx_types::Ray;
use rook_dom::InstanceId;
use rook_types::CFrame;

use crate::Runtime;

impl Runtime {
    #[allow(clippy::too_many_arguments)]
    pub fn world_drag_start(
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
                &self.lua,
                player,
                detector,
                clicked_part,
                ray,
                view_frame,
                hit_frame,
                mode_switch,
            );
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    pub fn world_drag_continue(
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
                &self.lua,
                player,
                detector,
                ray,
                view_frame,
                mode_switch,
            );
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    pub fn world_drag_end(&self, player: InstanceId, detector: InstanceId) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::end(&self.lua, player, Some(detector));
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    pub fn world_drag_cancel(&self, player: InstanceId) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::world_drag::cancel_player(&self.lua, player);
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    pub fn step_world_drags(&self, dt: f64) {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            crate::api::methods::world_drag::step_physical(&self.lua, dt);
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }
}
