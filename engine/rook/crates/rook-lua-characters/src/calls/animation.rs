//! The engine's animation step: once a frame, after
//! `RunService.PreAnimation` and before physics, Animators move their
//! tracks on and pose their rigs (creator-docs RunService.PreAnimation).

use crate::Runtime;
use crate::characters_area::AT;

pub trait AnimationRuntime {
    fn step_controls(&self, dt: f64);
    fn step_animations(&self, dt: f64);
}

impl AnimationRuntime for Runtime {
    fn step_controls(&self, dt: f64) {
        let mut w = self.world_mut();
        let w = &mut *w;
        crate::animation::solve_controls(&mut w.dom, &mut w.area[AT].animation, dt);
    }

    /// Step every Animator `dt` seconds, then fire what the tracks reached
    /// (`KeyframeReached`, markers, `DidLoop`, `Stopped`, `Ended`).
    ///
    /// The joints' new `Transform`s go into the journal for physics and
    /// drawing without firing `Changed` (Inference: as physics' writes).
    fn step_animations(&self, dt: f64) {
        let events = {
            let mut w = self.world_mut();
            let w = &mut *w;
            crate::animation::step(&mut w.dom, &mut w.area[AT].animation, dt)
        };
        if events.is_empty() {
            return;
        }
        self.guarded(|| {
            crate::api::methods::animation::fire_events(self.lua(), events);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }
}
