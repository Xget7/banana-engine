//! A client's per-frame work scripts see: render-step bindings, cameras,
//! StyleSheets, GUI layout, the names over heads and teams.

use crate::Runtime;
use crate::runtime::signal::{SignalKey, SignalKind};

impl Runtime {
    /// Move interpolating cameras and keep a Scriptable camera's Focus
    /// (clients, each frame after RenderStepped).
    pub fn game_clock_moved(&self) {
        let Some((workspace, root, property)) = ({
            let w = self.world();
            w.dom.find_service("Workspace").and_then(|ws| {
                let property = w.dom.property_id(ws, "DistributedGameTime")?;
                Some((ws, w.dom.root(), property))
            })
        }) else {
            return;
        };
        let changed = SignalKey {
            instance: workspace,
            kind: SignalKind::Property(property),
        };
        self.guarded(|| {
            crate::runtime::threads::fire(&self.lua, &changed, &[]);
        });
        self.fire_event(workspace, "Changed", "DistributedGameTime");
        if let Ok(workspace) = self.push_instance(workspace) {
            self.fire_event(root, "ItemChanged", (workspace, "DistributedGameTime"));
        }
    }

    /// Run what scripts bound with `RunService:BindToRenderStep`, by
    /// priority (clients, each frame before RenderStepped).
    pub fn render_step(&self, dt: f64) {
        let Ok(step) = self
            .lua
            .named_registry_value::<mlua::Function>("rook.render_step")
        else {
            return;
        };
        self.guarded(|| {
            // Each binding runs on its own thread and reports its own errors.
            let _ = step.call::<()>(dt);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }

    /// Work out the names and health bars over heads for this frame's
    /// drawing, once a frame (they look through the world, so they cost
    /// a ray each, all through one filter).
    pub fn sync_overheads(&self) {
        let mut w = self.world_mut();
        let w = &mut *w;
        let physics = &mut w.physics;
        w.gui.sync_overheads(&mut w.dom, |dom, lines, ignore| {
            let filter = rook_physics::Filter::legacy_ray(ignore.iter().copied(), false);
            (lines.iter())
                .map(|&(from, to)| physics.raycast(dom, from, to - from, &filter).is_some())
                .collect()
        });
    }
}
