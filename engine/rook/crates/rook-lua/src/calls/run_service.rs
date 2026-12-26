//! Fixed-step RunService bindings, stepped by the engine frame and the
//! test frame loop.

use crate::Runtime;

impl Runtime {
    /// Run the `BindToAnimation` / `BindToAnimationParallel` bindings due
    /// this fixed step.
    pub fn step_run_service_animation(&self, dt: f64) {
        self.guarded(|| crate::api::methods::run_service::step_animation(&self.lua, dt));
    }

    /// Run the `BindToSimulation` / `BindToSimulationParallel` bindings
    /// due this fixed step.
    pub fn step_run_service_simulation(&self, dt: f64) {
        self.guarded(|| {
            crate::api::methods::procedural_models::step(&self.lua);
            crate::api::methods::run_service::step_simulation(&self.lua, dt);
        });
    }

    pub fn step_heartbeat(&self, dt: f64) {
        self.resume_tasks();
        {
            let mut w = self.world_mut();
            let w = &mut *w;
            w.physics.write_terrain(&mut w.dom);
        }
        self.world_mut().written_game_time = None;
        let service = self.world().dom.find_service("RunService");
        if let Some(service) = service {
            self.fire_event(service, "Heartbeat", dt);
        }
        self.deliver_messages();
        self.guarded(|| crate::api::methods::actors::deliver(&self.lua));
    }
}
