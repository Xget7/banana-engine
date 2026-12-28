use mlua::ObjectLike;
use rook_dom::InstanceId;

use crate::Runtime;
use crate::api::properties::stored_property;
use crate::interface_area::INTERFACE;
use crate::runtime::world::World;

pub trait InterfaceRuntime {
    fn pointer_action(&self, wheel: f32, pan: (f32, f32), pinch: f32, processed: bool);
    fn turn_page(&self, layout: InstanceId, forward: bool);
    fn touch_tap(&self, id: InstanceId, at: (f32, f32), processed: Option<bool>);
    fn touch_tap_in_world(&self, id: InstanceId, at: (f32, f32), processed: bool);
    fn touch_long_press(
        &self,
        id: InstanceId,
        at: (f32, f32),
        state: rook_types::UserInputState,
        processed: Option<bool>,
    );
    fn touch_pan(
        &self,
        id: InstanceId,
        at: (f32, f32),
        motion: [(f32, f32); 2],
        state: rook_types::UserInputState,
        processed: Option<bool>,
    );
    fn touch_direction(
        &self,
        id: InstanceId,
        event: &'static str,
        direction: u32,
        processed: Option<bool>,
    );
    fn touch_pinch(
        &self,
        id: InstanceId,
        points: [(f32, f32); 2],
        scale_and_velocity: [f32; 2],
        state: rook_types::UserInputState,
        processed: Option<bool>,
    );
    fn context_action(&self, object: InstanceId) -> bool;
    fn focus_text_box(&self, id: InstanceId, caret: Option<usize>);
    fn release_text_box(&self, enter_pressed: bool, cause: Option<InstanceId>);
    fn focused_text_box(&self) -> Option<InstanceId>;
    fn controller_key(&self, name: &str, down: bool);
    fn controller_button(&self, button: u32, down: bool);
    fn gui_drag_press(&self, hits: &[InstanceId], at: (f32, f32)) -> bool;
    fn gui_dragged(&self) -> Option<InstanceId>;
    fn gui_drag_move(&self, at: (f32, f32)) -> bool;
    fn gui_drag_release(&self, at: (f32, f32)) -> bool;
    fn restyle(&self);
    fn sync_gui(&self);
}

impl InterfaceRuntime for Runtime {
    fn pointer_action(&self, wheel: f32, pan: (f32, f32), pinch: f32, processed: bool) {
        let Some(uis) = self.world().dom.find_service("UserInputService") else {
            return;
        };
        let pan = crate::types::LVector2(rook_types::Vector2::new(pan.0, pan.1));
        self.fire_event(uis, "PointerAction", (wheel, pan, pinch, processed));
    }

    fn turn_page(&self, layout: InstanceId, forward: bool) {
        let method = if forward { "Next" } else { "Previous" };
        let turned = self
            .push_instance(layout)
            .and_then(|layout| layout.call_method::<()>(method, ()));
        if let Err(e) = turned {
            tracing::warn!("UIPageLayout not turned: {e}");
        }
    }

    fn touch_tap(&self, id: InstanceId, at: (f32, f32), processed: Option<bool>) {
        let positions = self
            .lua()
            .create_sequence_from([crate::types::LVector2(rook_types::Vector2::new(at.0, at.1))]);
        let Ok(positions) = positions else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(id, "TouchTap", (positions, processed)),
            None => self.fire_event(id, "TouchTap", positions),
        }
    }

    fn touch_tap_in_world(&self, id: InstanceId, at: (f32, f32), processed: bool) {
        let at = crate::types::LVector2(rook_types::Vector2::new(at.0, at.1));
        self.fire_event(id, "TouchTapInWorld", (at, processed));
    }

    fn touch_long_press(
        &self,
        id: InstanceId,
        at: (f32, f32),
        state: rook_types::UserInputState,
        processed: Option<bool>,
    ) {
        let Some((positions, state)) = gesture(self, at, state) else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(id, "TouchLongPress", (positions, state, processed)),
            None => self.fire_event(id, "TouchLongPress", (positions, state)),
        }
    }

    fn touch_pan(
        &self,
        id: InstanceId,
        at: (f32, f32),
        [total, velocity]: [(f32, f32); 2],
        state: rook_types::UserInputState,
        processed: Option<bool>,
    ) {
        let Some((positions, state)) = gesture(self, at, state) else {
            return;
        };
        let total = crate::types::LVector2(rook_types::Vector2::new(total.0, total.1));
        let velocity = crate::types::LVector2(rook_types::Vector2::new(velocity.0, velocity.1));
        match processed {
            Some(processed) => self.fire_event(
                id,
                "TouchPan",
                (positions, total, velocity, state, processed),
            ),
            None => self.fire_event(id, "TouchPan", (positions, total, velocity, state)),
        }
    }

    fn touch_pinch(
        &self,
        id: InstanceId,
        points: [(f32, f32); 2],
        [scale, velocity]: [f32; 2],
        state: rook_types::UserInputState,
        processed: Option<bool>,
    ) {
        let points = points.map(|(x, y)| crate::types::LVector2(rook_types::Vector2::new(x, y)));
        let Ok(points) = self.lua().create_sequence_from(points) else {
            return;
        };
        let Ok(state) = self.push_enum_item("UserInputState", state.value()) else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(
                id,
                "TouchPinch",
                (points, scale, velocity, state, processed),
            ),
            None => self.fire_event(id, "TouchPinch", (points, scale, velocity, state)),
        }
    }

    fn touch_direction(
        &self,
        id: InstanceId,
        event: &'static str,
        direction: u32,
        processed: Option<bool>,
    ) {
        let Ok(direction) = self.push_enum_item("SwipeDirection", direction) else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(id, event, (direction, 1, processed)),
            None => self.fire_event(id, event, (direction, 1)),
        }
    }

    fn context_action(&self, object: InstanceId) -> bool {
        let Ok(offer) = self
            .lua()
            .named_registry_value::<mlua::Function>("rook.context_action")
        else {
            return false;
        };
        self.guarded(|| {
            let taken = crate::api::instance::push_instance(self.lua(), object)
                .and_then(|obj| offer.call::<bool>(obj))
                .unwrap_or_else(|e| {
                    tracing::warn!("ContextActionService: {e}");
                    false
                });
            crate::runtime::threads::drain_deferred(self.lua());
            taken
        })
    }

    fn focus_text_box(&self, id: InstanceId, caret: Option<usize>) {
        let focused =
            self.guarded(|| crate::api::methods::gui::textbox::focus(self.lua(), id, caret));
        if let Err(e) = focused {
            tracing::warn!("focusing a TextBox failed: {e}");
        }
    }

    fn release_text_box(&self, enter_pressed: bool, cause: Option<InstanceId>) {
        let released = self.guarded(|| {
            let cause = match cause {
                Some(id) => {
                    mlua::Value::UserData(crate::api::instance::push_instance(self.lua(), id)?)
                }
                None => mlua::Value::Nil,
            };
            crate::api::methods::gui::textbox::release(self.lua(), enter_pressed, cause, false)
        });
        if let Err(e) = released {
            tracing::warn!("releasing a TextBox failed: {e}");
        }
    }

    fn focused_text_box(&self) -> Option<InstanceId> {
        crate::api::methods::gui::textbox::focused(self.lua())
    }

    fn controller_key(&self, name: &str, down: bool) {
        if let Some(button) = crate::api::methods::controller::button_for_key(name) {
            self.controller_button(button, down);
        }
    }

    fn controller_button(&self, button: u32, down: bool) {
        let targets = {
            let mut w = self.world_mut();
            if !w.area[INTERFACE].controllers.press(button, down) {
                return;
            }
            w.area[INTERFACE].controllers.bound_to(button)
        };
        for controller in targets {
            let Ok(item) = self.push_enum_item("Button", button) else {
                continue;
            };
            self.fire_event(controller, "ButtonChanged", item);
        }
    }

    fn gui_drag_press(&self, hits: &[InstanceId], at: (f32, f32)) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::gui::drag::press(self.lua(), hits, at);
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn gui_dragged(&self) -> Option<InstanceId> {
        self.world().area[INTERFACE].drag_detectors.dragged()
    }

    fn gui_drag_move(&self, at: (f32, f32)) -> bool {
        self.guarded(|| {
            let start = self.world().dom.journal().end();
            let took = crate::api::methods::gui::drag::move_to(self.lua(), at);
            crate::runtime::threads::dispatch(self.lua(), start);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn gui_drag_release(&self, at: (f32, f32)) -> bool {
        self.guarded(|| {
            let took = crate::api::methods::gui::drag::release(self.lua(), at);
            crate::runtime::threads::drain_deferred(self.lua());
            took
        })
    }

    fn restyle(&self) {
        let start = self.world().dom.journal().end();
        let styled = self.guarded(|| crate::styles::restyle(self.lua()));
        if let Err(e) = styled {
            tracing::warn!("styling failed: {e}");
        }
        crate::styles::settle_queries(&mut self.world_mut());
        self.dispatch_since(start);
        self.guarded(|| crate::styles::tell_observers(self.lua()));
    }

    fn sync_gui(&self) {
        crate::api::methods::gui::layouts::refresh(self.lua(), None, false);
        let start = {
            let mut w = self.world_mut();
            let w = &mut *w;
            let start = w.dom.journal().end();
            w.gui.set_time(w.scheduler.now());
            w.gui.hold_until_read(!w.is_client);
            if !w.is_client {
                for id in listened_layout(w) {
                    w.gui.sync_for(&mut w.dom, id);
                }
            }
            w.gui.sync(&mut w.dom);
            start
        };
        self.dispatch_since(start);
        let first_pages = self.world_mut().gui.take_first_pages();
        for layout in first_pages {
            self.fire_event(layout, "Stopped", mlua::Value::Nil);
        }
    }
}

fn gesture(
    rt: &Runtime,
    at: (f32, f32),
    state: rook_types::UserInputState,
) -> Option<(mlua::Table, mlua::Value)> {
    let at = crate::types::LVector2(rook_types::Vector2::new(at.0, at.1));
    let positions = rt.lua().create_sequence_from([at]).ok()?;
    let state = rt.push_enum_item("UserInputState", state.value()).ok()?;
    Some((positions, state))
}

fn listened_layout(w: &World) -> Vec<InstanceId> {
    (w.signals.connected_properties())
        .filter(|&(id, property)| {
            ["AbsolutePosition", "AbsoluteSize", "AbsoluteRotation"]
                .iter()
                .any(|name| stored_property(w, id, name) == Some(property))
        })
        .map(|(id, _)| id)
        .collect()
}
