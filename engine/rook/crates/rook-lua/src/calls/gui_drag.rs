//! UIDragDetector drag events the client input pipeline triggers.

use rook_dom::InstanceId;

use crate::Runtime;

impl Runtime {
    /// Begin a UIDragDetector drag on the first hit GuiObject with an
    /// enabled detector child.
    pub fn gui_drag_press(&self, hits: &[InstanceId], at: (f32, f32)) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::gui::drag::press(&self.lua, hits, at);
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    /// What a UIDragDetector is dragging.
    pub fn gui_dragged(&self) -> Option<InstanceId> {
        self.world().drag_detectors.dragged()
    }

    /// Move the active UIDragDetector drag to the window point.
    pub fn gui_drag_move(&self, at: (f32, f32)) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::gui::drag::move_to(&self.lua, at);
            crate::runtime::threads::dispatch(&self.lua, start);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }

    /// End the active UIDragDetector drag at the window point.
    pub fn gui_drag_release(&self, at: (f32, f32)) -> bool {
        self.guarded(|| {
            let took = crate::api::methods::gui::drag::release(&self.lua, at);
            crate::runtime::threads::drain_deferred(&self.lua);
            took
        })
    }
}
