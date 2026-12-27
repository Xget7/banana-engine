use rook_dom::InstanceId;
use rook_lua_space::SpaceRuntime;

use super::{ClientDrag, DragInput};
use crate::DataModel;

impl DataModel {
    fn drag_mode_switch(&self, detector: InstanceId) -> bool {
        let w = self.runtime.world();
        let key = w.dom.enum_property(detector, "KeyboardModeSwitchKeyCode");
        let code = key.or_else(|| {
            let e = rook_reflection::database().enum_by_name("KeyCode")?;
            rook_reflection::enum_item_value(e.id, "LeftControl")
        });
        code.is_some_and(|code| w.input.keys.contains(&code))
    }

    fn drag_ray(&self) -> Option<(rook_types::Ray, rook_types::CFrame)> {
        let (origin, dir, camera) = self.mouse_ray()?;
        Some((
            rook_types::Ray::new(
                rook_types::Vector3(origin).into(),
                rook_types::Vector3(dir).into(),
            ),
            camera,
        ))
    }

    pub(super) fn drag_press(&mut self) {
        if self.input.drag.is_some() {
            return;
        }
        let Some(pick) = self.drag_pick() else {
            return;
        };
        let local = self.runtime.world().dom.local_player();
        let Some(local) = local else {
            return;
        };
        let run_locally = self
            .runtime
            .world()
            .dom
            .bool_property(pick.detector, "RunLocally")
            .unwrap_or(false);
        let mode = self.drag_mode_switch(pick.detector);
        if run_locally {
            let started = self.runtime.world_drag_start(
                local,
                pick.detector,
                pick.clicked_part,
                pick.ray,
                pick.view_frame,
                pick.hit_frame,
                mode,
            );
            if started {
                self.input.drag = Some(ClientDrag {
                    detector: pick.detector,
                    clicked_part: pick.clicked_part,
                    local: true,
                });
            }
        } else {
            self.input.drag_out.push(DragInput::Start {
                detector: pick.detector,
                clicked_part: pick.clicked_part,
                ray: pick.ray,
                view_frame: pick.view_frame,
                hit_frame: pick.hit_frame,
                mode_switch: mode,
            });
            self.input.drag = Some(ClientDrag {
                detector: pick.detector,
                clicked_part: pick.clicked_part,
                local: false,
            });
        }
    }

    pub(super) fn drag_move(&mut self) {
        let Some(active) = self.input.drag else {
            return;
        };
        let (alive, local) = {
            let w = self.runtime.world();
            let dom = &w.dom;
            (
                dom.get(active.detector).is_some()
                    && !dom.is_destroyed(active.detector)
                    && dom.bool_property(active.detector, "Enabled") != Some(false),
                dom.local_player(),
            )
        };
        if !alive {
            self.drag_release();
            return;
        }
        let Some((ray, view_frame)) = self.drag_ray() else {
            return;
        };
        let mode = self.drag_mode_switch(active.detector);
        if active.local {
            let Some(local) = local else {
                self.input.drag = None;
                return;
            };
            if !self
                .runtime
                .world_drag_continue(local, active.detector, ray, view_frame, mode)
            {
                self.input.drag = None;
            }
        } else {
            self.input.drag_out.push(DragInput::Continue {
                detector: active.detector,
                ray,
                view_frame,
                mode_switch: mode,
            });
        }
    }

    pub(super) fn drag_release(&mut self) {
        let Some(active) = self.input.drag.take() else {
            return;
        };
        if active.local {
            let local = { self.runtime.world().dom.local_player() };
            if let Some(local) = local {
                self.runtime.world_drag_end(local, active.detector);
            }
        } else {
            self.input.drag_out.push(DragInput::End {
                detector: active.detector,
            });
        }
    }

    pub(super) fn drag_cancel(&mut self) {
        self.drag_release();
    }

    pub(crate) fn take_drag_input(&mut self) -> Vec<DragInput> {
        std::mem::take(&mut self.input.drag_out)
    }
}
