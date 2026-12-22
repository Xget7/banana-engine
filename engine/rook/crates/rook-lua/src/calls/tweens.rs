use crate::Runtime;

impl Runtime {
    pub fn step_tweens(&self) {
        profiling::scope!("step_tweens");
        let Ok(step) = self
            .lua
            .named_registry_value::<mlua::Function>("rook.tween_step")
        else {
            return;
        };
        self.guarded(|| {
            let _ = step.call::<()>(());
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }
}
