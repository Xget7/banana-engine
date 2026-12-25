//! Input that reaches scripts: InputObjects, PointerAction,
//! ContextActionService's bindings and TextBox focus.

use mlua::ObjectLike;
use rook_dom::{Dom, InstanceId};
use rook_types::{UserInputState, UserInputType};

use crate::Runtime;

impl Runtime {
    /// Fire `UserInputService.PointerAction(wheel, pan, pinch,
    /// gameProcessedEvent)`: what the default camera zooms by.
    pub fn pointer_action(&self, wheel: f32, pan: (f32, f32), pinch: f32, processed: bool) {
        let Some(uis) = self.world().dom.find_service("UserInputService") else {
            return;
        };
        let pan = crate::types::LVector2(rook_types::Vector2::new(pan.0, pan.1));
        self.fire_event(uis, "PointerAction", (wheel, pan, pinch, processed));
    }

    pub fn turn_page(&self, layout: InstanceId, forward: bool) {
        let method = if forward { "Next" } else { "Previous" };
        let turned = self
            .push_instance(layout)
            .and_then(|layout| layout.call_method::<()>(method, ()));
        if let Err(e) = turned {
            tracing::warn!("UIPageLayout not turned: {e}");
        }
    }

    pub fn touch_tap(&self, id: InstanceId, at: (f32, f32), processed: Option<bool>) {
        let positions = self
            .lua
            .create_sequence_from([crate::types::LVector2(rook_types::Vector2::new(at.0, at.1))]);
        let Ok(positions) = positions else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(id, "TouchTap", (positions, processed)),
            None => self.fire_event(id, "TouchTap", positions),
        }
    }

    pub fn touch_tap_in_world(&self, id: InstanceId, at: (f32, f32), processed: bool) {
        let at = crate::types::LVector2(rook_types::Vector2::new(at.0, at.1));
        self.fire_event(id, "TouchTapInWorld", (at, processed));
    }

    pub fn touch_long_press(
        &self,
        id: InstanceId,
        at: (f32, f32),
        state: rook_types::UserInputState,
        processed: Option<bool>,
    ) {
        let Some((positions, state)) = self.gesture(at, state) else {
            return;
        };
        match processed {
            Some(processed) => self.fire_event(id, "TouchLongPress", (positions, state, processed)),
            None => self.fire_event(id, "TouchLongPress", (positions, state)),
        }
    }

    pub fn touch_pan(
        &self,
        id: InstanceId,
        at: (f32, f32),
        [total, velocity]: [(f32, f32); 2],
        state: rook_types::UserInputState,
        processed: Option<bool>,
    ) {
        let Some((positions, state)) = self.gesture(at, state) else {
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

    fn gesture(
        &self,
        at: (f32, f32),
        state: rook_types::UserInputState,
    ) -> Option<(mlua::Table, mlua::Value)> {
        let at = crate::types::LVector2(rook_types::Vector2::new(at.0, at.1));
        let positions = self.lua.create_sequence_from([at]).ok()?;
        let state = self.push_enum_item("UserInputState", state.value()).ok()?;
        Some((positions, state))
    }

    /// Offer an InputObject GUI didn't take to ContextActionService's
    /// bindings. Returns whether one took it.
    pub fn context_action(&self, object: InstanceId) -> bool {
        let Ok(offer) = self
            .lua
            .named_registry_value::<mlua::Function>("rook.context_action")
        else {
            return false;
        };
        self.guarded(|| {
            let taken = crate::api::instance::push_instance(&self.lua, object)
                .and_then(|obj| offer.call::<bool>(obj))
                .unwrap_or_else(|e| {
                    tracing::warn!("ContextActionService: {e}");
                    false
                });
            crate::runtime::threads::drain_deferred(&self.lua);
            taken
        })
    }

    /// Give TextBox `id` focus as clicking it does, its caret before
    /// character `caret` (`None`: at the end), firing what that fires.
    pub fn focus_text_box(&self, id: InstanceId, caret: Option<usize>) {
        let focused =
            self.guarded(|| crate::api::methods::gui::textbox::focus(&self.lua, id, caret));
        if let Err(e) = focused {
            tracing::warn!("focusing a TextBox failed: {e}");
        }
    }

    /// Take focus from the focused TextBox, as a key or a click elsewhere
    /// does: `FocusLost(enter_pressed, cause)`, then
    /// `TextBoxFocusReleased`.
    pub fn release_text_box(&self, enter_pressed: bool, cause: Option<InstanceId>) {
        let released = self.guarded(|| {
            let cause = match cause {
                Some(id) => {
                    mlua::Value::UserData(crate::api::instance::push_instance(&self.lua, id)?)
                }
                None => mlua::Value::Nil,
            };
            crate::api::methods::gui::textbox::release(&self.lua, enter_pressed, cause, false)
        });
        if let Err(e) = released {
            tracing::warn!("releasing a TextBox failed: {e}");
        }
    }

    pub fn focused_text_box(&self) -> Option<InstanceId> {
        crate::api::methods::gui::textbox::focused(&self.lua)
    }

    /// A key or gamepad button going down or up, for Controller buttons.
    pub fn controller_key(&self, name: &str, down: bool) {
        if let Some(button) = crate::api::methods::controller::button_for_key(name) {
            self.controller_button(button, down);
        }
    }

    /// Change the held state of a Controller button and fire
    /// `ButtonChanged` on every Controller that bound it.
    pub fn controller_button(&self, button: u32, down: bool) {
        let targets = {
            let mut w = self.world_mut();
            if !w.controllers.press(button, down) {
                return;
            }
            w.controllers.bound_to(button)
        };
        for controller in targets {
            let Ok(item) = self.push_enum_item("Button", button) else {
                continue;
            };
            self.fire_event(controller, "ButtonChanged", item);
        }
    }
}

/// Create an `InputObject` describing one input (an `Enum.KeyCode` value;
/// position and delta in pixels). Used by the engine when firing input events and by
/// UserInputService queries.
pub fn input_object(
    dom: &mut Dom,
    key_code: u32,
    input_type: UserInputType,
    state: UserInputState,
    position: (f32, f32),
    delta: (f32, f32),
) -> Option<InstanceId> {
    use rook_types::{Value, Vector3};
    let id = dom.create_by_name("InputObject").ok()?;
    let class = dom.get(id)?.class;
    let db = dom.database();
    let set = |dom: &mut Dom, name: &str, value: Value| {
        if let Some(p) = db.find_property(class, name) {
            dom.load_property(id, p.id, value);
        }
    };
    set(dom, "KeyCode", Value::Enum(key_code));
    set(dom, "UserInputType", input_type.into());
    set(dom, "UserInputState", state.into());
    set(
        dom,
        "Position",
        Value::Vector3(Vector3::new(position.0, position.1, 0.0)),
    );
    set(
        dom,
        "Delta",
        Value::Vector3(Vector3::new(delta.0, delta.1, 0.0)),
    );
    Some(id)
}
