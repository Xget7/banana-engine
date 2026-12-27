//! Input events delivered to the DataModel: mouse moves, buttons and the
//! wheel, routed to the GUI, ClickDetectors and the mouse objects.

use super::input_type::Preferred;
use super::*;
use rook_lua_characters::prelude::*;
use rook_lua_interface::InterfaceRuntime;

impl DataModel {
    /// Whether GUI took the last input event (its `gameProcessedEvent`):
    /// the window shouldn't also use it.
    pub fn input_processed(&self) -> bool {
        self.input.processed
    }

    /// Where the game reads the mouse, in window pixels: the last
    /// [`InputEvent::MouseMove`].
    pub fn mouse_position(&self) -> (f32, f32) {
        self.runtime.world().input.mouse
    }

    pub fn focused_text_box(&self) -> Option<InstanceId> {
        self.runtime.focused_text_box()
    }

    /// The window's size in pixels (for the mouse ray and Mouse.ViewSize).
    pub fn set_viewport(&mut self, width: u32, height: u32) {
        self.input.viewport = (width.max(1), height.max(1));
        self.sync_viewport_size();
    }

    /// How many of the display's pixels the GUI is drawn at to each of
    /// the window's (`Gui::set_density`): small text is made and
    /// a client's text measured at the display's pixels, while every size
    /// scripts and layout read stays in the window's pixels
    /// [`DataModel::set_viewport`] gives.
    pub fn set_density(&mut self, density: f32) {
        self.runtime.world_mut().gui.set_density(density);
    }

    /// Give the current camera the window's size as its ViewportSize, which
    /// `Camera:ViewportPointToRay` and friends and GUI layout read. A
    /// change fires Changed, as a resize does in Roblox. Nothing happens
    /// before the host gives a window size.
    pub(crate) fn sync_viewport_size(&self) {
        let (w, h) = self.input.viewport;
        if (w, h) == (0, 0) {
            return;
        }
        let Some(camera) = self.current_camera() else {
            return;
        };
        let size = rook_types::Vector2::new(w as f32, h as f32);
        let current = self
            .runtime
            .world()
            .dom
            .vector2_property(camera, "ViewportSize");
        if current != Some(size) {
            self.set_property(camera, "ViewportSize", Value::Vector2(size));
        }
    }

    pub(crate) fn ensure_mouse(&self) {
        let mut w = self.runtime.world_mut();
        if w.input.mouse_object.is_none()
            && let Ok(m) = w.dom.create_by_name("PlayerMouse")
        {
            w.input.mouse_object = Some(m);
        }
    }

    /// Bindings hear input before UserInputService, and one that sinks it
    /// makes the event processed (measured,
    /// docs/behavior/input/context-actions.md). Input GUI took isn't
    /// offered (Inference).
    pub(super) fn deliver(&self, event: &'static str, object: InstanceId, gui_took: bool) -> bool {
        let processed = gui_took || self.runtime.context_action(object);
        self.announce(event, object, processed);
        processed
    }

    pub(super) fn announce(&self, event: &'static str, object: InstanceId, processed: bool) {
        let uis = self
            .runtime
            .world_mut()
            .dom
            .get_service("UserInputService")
            .ok();
        if let (Some(uis), Ok(obj)) = (uis, self.runtime.push_instance(object)) {
            self.fire(uis, event, (obj, processed));
        }
    }

    /// Look under the mouse again after a frame; the ClickDetector hovers
    /// it changed.
    pub fn refresh_hover(&mut self) -> Vec<ClickEvent> {
        let mut clicks = Vec::new();
        self.refresh_mouse(&mut clicks);
        clicks
    }

    pub(super) fn mouse_object(&self) -> Option<InstanceId> {
        self.runtime.world().input.mouse_object
    }

    /// The Mice that hear the mouse: those `Equipped` passed for the
    /// Tools the local character holds, then the PlayerMouse (measured:
    /// a tool Mouse's `Button1Down` fires first).
    pub(super) fn mice(&self) -> Vec<InstanceId> {
        let w = self.runtime.world();
        let tools = w.input.tool_mice.iter().map(|&(_, m)| m);
        tools.chain(w.input.mouse_object).collect()
    }

    /// Fire `event` on every Mouse.
    pub(crate) fn fire_mice(&self, event: &'static str) {
        for m in self.mice() {
            self.fire(m, event, ());
        }
    }

    /// Handle one input event. Returns the ClickDetector interactions it
    /// caused, for the session to fire on both sides.
    pub fn input(&mut self, event: InputEvent) -> Vec<ClickEvent> {
        profiling::scope!("DataModel::input");
        self.ensure_mouse();
        let mut clicks = Vec::new();
        self.input.processed = match event {
            InputEvent::Focus { focused } => {
                let processed = self.focus(focused);
                if !focused {
                    self.drag_cancel();
                }
                processed
            }
            InputEvent::GamepadConnected {
                pad,
                kind,
                supported,
            } => self.gamepad_connected(pad, kind, supported),
            InputEvent::GamepadDisconnected { pad } => self.gamepad_disconnected(pad),
            InputEvent::Touch {
                finger,
                state,
                x,
                y,
            } => {
                clicks = self.touch((None, finger), state, (x, y));
                self.input.processed
            }
            InputEvent::TouchScreen => {
                self.set_uis_bool("TouchEnabled", true);
                if !self.runtime.world().input.any_gamepad() {
                    self.set_preferred_input(Preferred::Touch);
                }
                false
            }
            InputEvent::GamepadButton { pad, key, down } => self.gamepad_button(pad, key, down),
            InputEvent::GamepadAxis { pad, axis, value } => self.gamepad_axis(pad, axis, value),
            InputEvent::Key { code, down } => self.hardware_key(&code, down),
            InputEvent::Text { text } => self.type_text(&text),
            InputEvent::MouseButton { button, down } => {
                if self.focused_text_box().is_some() {
                    self.runtime.world_mut().gui.input_reached_focus();
                }
                self.mouse_button(button, down, &mut clicks)
            }
            InputEvent::MouseCancel { button } => self.mouse_cancel(button, &mut clicks),
            InputEvent::MouseMove { x, y } => {
                self.input.virtual_cursor = false;
                self.mouse_move(x, y, true, &mut clicks)
            }
            InputEvent::MouseMotion { dx, dy } => self.mouse_motion(dx, dy),
            InputEvent::Wheel { delta } => self.wheel(delta),
        };
        clicks
    }

    /// The cursor moved while the mouse is free. Observed: its
    /// InputChanged `Delta` and `GetMouseDelta` are zero then; only a held
    /// mouse ([`InputEvent::MouseMotion`]) moves by deltas, which the
    /// default camera turns by.
    pub(super) fn mouse_move(
        &mut self,
        x: f32,
        y: f32,
        heard: bool,
        clicks: &mut Vec<ClickEvent>,
    ) -> bool {
        let moved = self.runtime.world().input.mouse != (x, y);
        if heard || moved {
            self.note_input_type(UserInputType::MouseMovement, None);
        }
        {
            let mut w = self.runtime.world_mut();
            w.input.mouse = (x, y);
            w.input.mouse_delta = (0.0, 0.0);
        }
        let (gx, gy) = gui_point((x, y));
        let obj =
            self.changed_input_object(UserInputType::MouseMovement, (gx, gy, 0.0), (0.0, 0.0));
        let mut processed = self.gui_move(obj, heard);
        if heard || moved {
            self.adornments_move(processed);
        }
        if let Some(obj) = obj.filter(|_| heard) {
            processed = self.deliver("InputChanged", obj, processed);
        }
        self.refresh_mouse(clicks);
        self.drag_move();
        self.fire_mice("Move");
        processed
    }

    /// Movement of a held mouse: InputChanged with the movement in
    /// `Delta`, and the frame's movement so far in `GetMouseDelta` (summed
    /// over the frame's motion events, zeroed when the frame ends), the
    /// cursor at the window's center for
    /// [`MouseLock::Center`](crate::MouseLock) (Inference: where Roblox
    /// draws it in first person), else where it was.
    pub(super) fn mouse_motion(&mut self, dx: f32, dy: f32) -> bool {
        self.note_input_type(UserInputType::MouseMovement, None);
        self.hold_mouse();
        let pos = {
            let mut w = self.runtime.world_mut();
            w.input.mouse_delta.0 += dx;
            w.input.mouse_delta.1 += dy;
            w.input.mouse
        };
        let (gx, gy) = gui_point(pos);
        let obj = self.changed_input_object(UserInputType::MouseMovement, (gx, gy, 0.0), (dx, dy));
        obj.is_some_and(|obj| self.deliver("InputChanged", obj, false))
    }

    /// Put the mouse where [`DataModel::mouse_lock`] holds it: at the
    /// window's center for [`MouseLock::Center`](crate::MouseLock), as soon
    /// as the lock comes (on each held move, and each client frame once
    /// scripts have set `MouseBehavior`), not where the cursor was when it
    /// came. The engine's alone: a window only reports where its cursor
    /// is, so no signal fires (Inference), but a virtual cursor's is heard
    /// when the lock takes hold and when it lets go (measured).
    pub(crate) fn hold_mouse(&mut self) {
        let held = self.mouse_lock() == crate::MouseLock::Center;
        let was_held = std::mem::replace(&mut self.input.center_held, held);
        if held {
            let center = self.window_center();
            self.runtime.world_mut().input.mouse = center;
        }
        if held != was_held {
            self.hear_virtual_recenter();
        }
    }

    fn window_center(&self) -> (f32, f32) {
        let (width, height) = self.input.viewport;
        (width as f32 / 2.0, height as f32 / 2.0)
    }

    fn hear_virtual_recenter(&mut self) {
        if !self.input.virtual_cursor {
            return;
        }
        let (x, y) = gui_point(self.window_center());
        let obj = self.changed_input_object(UserInputType::MouseMovement, (x, y, 0.0), (0.0, 0.0));
        if let Some(obj) = obj {
            self.deliver("InputChanged", obj, false);
        }
    }

    pub(super) fn wheel(&mut self, delta: f32) -> bool {
        let (x, y) = self.runtime.world().input.mouse;
        self.wheel_at(x, y, delta, (delta, (0.0, 0.0), 0.0))
    }

    /// The wheel (and any virtual trackpad pan or pinch) at a window
    /// point: Position.Z holds the wheel amount and UserInputService's
    /// PointerAction hears all three.
    pub(super) fn wheel_at(
        &mut self,
        x: f32,
        y: f32,
        delta: f32,
        (wheel, pan, pinch): (f32, (f32, f32), f32),
    ) -> bool {
        self.note_input_type(UserInputType::MouseWheel, None);
        self.runtime.world_mut().input.mouse = (x, y);
        let pos = gui_point((x, y));
        // The wheel amount is in Position.Z (creator-docs InputObject).
        let obj =
            self.changed_input_object(UserInputType::MouseWheel, (pos.0, pos.1, delta), (0.0, 0.0));
        let turned = wheel != 0.0 || pan.1 != 0.0;
        let mut processed = if turned {
            self.gui_wheel(delta, obj)
        } else {
            self.gui_covers_active()
        };
        if let Some(obj) = obj {
            processed = self.deliver("InputChanged", obj, processed);
        }
        // Inference: after InputChanged, as Roblox's camera reads both.
        self.runtime.pointer_action(wheel, pan, pinch, processed);
        if turned || pinch != 0.0 {
            let event = if delta > 0.0 {
                "WheelForward"
            } else {
                "WheelBackward"
            };
            for _ in 0..delta.abs().ceil().min(1000.0) as u32 {
                self.fire_mice(event);
            }
        }
        processed
    }

    fn virtual_text(&mut self, text: String) -> Vec<ClickEvent> {
        let typing = self.focused_text_box().is_some();
        let clicks = self.input(InputEvent::Text { text });
        if typing
            && let Some(obj) = self.new_input_object(
                0,
                UserInputType::TextInput,
                UserInputState::Change,
                (0.0, 0.0),
                (0.0, 0.0),
            )
        {
            self.deliver("InputChanged", obj, true);
        }
        clicks
    }

    /// ClickDetector interactions virtual input produced in this frame's
    /// drain, for the client host to fire and send to the server.
    pub fn take_virtual_clicks(&mut self) -> Vec<ClickEvent> {
        std::mem::take(&mut self.input.virtual_clicks)
    }

    /// Feed input queued by `VirtualInput` objects through the same input
    /// pipeline as window events, one after another before the frame's
    /// scripts resume.
    pub(crate) fn drain_virtual_input(&mut self) {
        loop {
            let events = std::mem::take(&mut self.runtime.world_mut().input.virtual_events);
            if events.is_empty() {
                break;
            }
            let mut events = events.into_iter().peekable();
            while let Some(event) = events.next() {
                let clicks = match event {
                    rook_lua::VirtualInputEvent::Key { code, down } => {
                        self.ensure_mouse();
                        self.hold_unsent_key(&code, down);
                        self.refocus_left_text_box(&code, down);
                        self.input.processed = self.typed_key(&code, down, true);
                        Vec::new()
                    }
                    rook_lua::VirtualInputEvent::KeyRepeat { code } => {
                        self.repeated_key(&code);
                        Vec::new()
                    }
                    rook_lua::VirtualInputEvent::Text { text } => self.virtual_text(text),
                    rook_lua::VirtualInputEvent::MouseMove { x, y } => {
                        let jump = matches!(
                            events.peek(),
                            Some(rook_lua::VirtualInputEvent::MouseButton { .. })
                        );
                        self.virtual_move(x, y, jump)
                    }
                    rook_lua::VirtualInputEvent::MouseMotion { dx, dy } => {
                        self.input(InputEvent::MouseMotion { dx, dy })
                    }
                    rook_lua::VirtualInputEvent::MouseButton { button, down } => {
                        self.input(InputEvent::MouseButton { button, down })
                    }
                    rook_lua::VirtualInputEvent::PointerAction {
                        x,
                        y,
                        wheel,
                        pan,
                        pinch,
                    } => {
                        let scroll = match wheel + pan.1 {
                            0.0 => pinch,
                            sum => sum,
                        };
                        let pan_heard = (pan.0 * 2.5, pan.1 * 2.5);
                        if scroll != 0.0 {
                            self.wheel_at(x, y, scroll, (wheel, pan_heard, pinch));
                        } else {
                            self.runtime.pointer_action(0.0, pan_heard, pinch, false);
                        }
                        Vec::new()
                    }
                    rook_lua::VirtualInputEvent::Touch {
                        finger,
                        state,
                        x,
                        y,
                    } => self.touch((Some(finger.0), finger.1), state, (x, y)),
                };
                self.input.virtual_clicks.extend(clicks);
            }
        }
    }

    fn virtual_move(&mut self, x: f32, y: f32, jump: bool) -> Vec<ClickEvent> {
        self.ensure_mouse();
        let mut clicks = Vec::new();
        if jump {
            let from = self
                .input
                .virtual_button_at
                .unwrap_or_else(|| self.mouse_position());
            self.input.button_delta = (x - from.0, y - from.1);
            self.input.virtual_button_at = Some((x, y));
        }
        self.input.virtual_cursor = true;
        self.input.processed = self.mouse_move(x, y, !jump, &mut clicks);
        clicks
    }

    pub(super) fn mouse_button(
        &mut self,
        button: u8,
        down: bool,
        clicks: &mut Vec<ClickEvent>,
    ) -> bool {
        if !(1..=3).contains(&button) {
            return false;
        }
        let index = usize::from(button - 1);
        self.note_input_type(
            UserInputType::MOUSE_BUTTONS[index],
            Some(Preferred::KeyboardAndMouse),
        );
        let pos = {
            let mut w = self.runtime.world_mut();
            w.input.buttons[index] = down;
            gui_point(w.input.mouse)
        };
        let delta = std::mem::take(&mut self.input.button_delta);
        let obj = self.mouse_button_object(index, down, pos, delta);
        // GUI hears of it first (measured).
        let gui_took = match (button, down) {
            (3, _) => self.gui_covers_active(),
            (_, true) => self.gui_press(button, obj),
            (_, false) => self.gui_release(button, obj),
        };
        let grip_took = button == 1 && self.adornments_button(down, gui_took);
        let event = if down { "InputBegan" } else { "InputEnded" };
        let taken = gui_took || grip_took;
        let processed = obj.map_or(taken, |obj| self.deliver(event, obj, taken));
        let detector = self.refresh_mouse(clicks);
        if button == 1 {
            if down {
                if !gui_took {
                    self.drag_press();
                }
            } else {
                self.drag_release();
            }
        }
        if button <= 2 {
            self.fire_mice(match (button, down) {
                (1, true) => "Button1Down",
                (1, false) => "Button1Up",
                (_, true) => "Button2Down",
                (_, false) => "Button2Up",
            });
        }
        // Measured: a left click GUI didn't take activates the Tools the
        // character holds; a right click nothing. After the Mouse's events
        // (Inference).
        if button == 1 && !processed {
            self.runtime.activate_tools(down);
        }
        // A click is a press and release over the same detector
        // (creator-docs ClickDetector.MouseClick); measured, an Active
        // GUI object over it takes the click.
        if button <= 2 {
            let slot = &mut self.input.pressed[index];
            if down {
                *slot = detector.filter(|_| !gui_took);
            } else if let (Some(pressed), Some(now)) = (slot.take(), detector)
                && pressed == now
                && !gui_took
            {
                clicks.push(ClickEvent {
                    detector: now,
                    kind: if button == 1 {
                        ClickKind::Click
                    } else {
                        ClickKind::RightClick
                    },
                });
            }
        }
        processed
    }
}
