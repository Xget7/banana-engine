//! Keys pressed and released: KeyCode values, the legacy key strings
//! and the InputObjects each key's input fires with.

use super::*;
use rook_lua_characters::prelude::*;
use rook_lua_interface::InterfaceRuntime;

/// What `Mouse.KeyDown` passes for a key: the character it types, for the
/// keys that type one (creator-docs Mouse.KeyDown, deprecated).
pub(super) fn legacy_key_string(code: &str) -> Option<String> {
    pub(super) const DIGITS: [&str; 10] = [
        "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
    ];
    if code.len() == 1 && code.as_bytes()[0].is_ascii_uppercase() {
        return Some(code.to_ascii_lowercase());
    }
    if let Some(d) = DIGITS.iter().position(|d| *d == code) {
        return Some(d.to_string());
    }
    Some(
        match code {
            "Space" => " ",
            "Return" => "\r",
            "Tab" => "\t",
            "Backspace" => "\u{8}",
            _ => return None,
        }
        .to_owned(),
    )
}

pub(super) fn key_code_value(code: &str) -> Option<u32> {
    let e = rook_reflection::database().enum_by_name("KeyCode")?;
    rook_reflection::enum_item_value(e.id, code)
}

impl DataModel {
    pub(super) fn new_input_object(
        &self,
        key: u32,
        input_type: UserInputType,
        state: UserInputState,
        pos: (f32, f32),
        delta: (f32, f32),
    ) -> Option<InstanceId> {
        let mut w = self.runtime.world_mut();
        rook_lua::input_object(&mut w.dom, key, input_type, state, pos, delta)
    }

    /// The InputObject of mouse movement or the wheel, made on first use
    /// and updated in place after that.
    pub(super) fn changed_input_object(
        &mut self,
        input_type: UserInputType,
        pos: (f32, f32, f32),
        delta: (f32, f32),
    ) -> Option<InstanceId> {
        let slot = if input_type == UserInputType::MouseWheel {
            &mut self.input.mouse_wheel
        } else {
            &mut self.input.mouse_movement
        };
        // A script may have destroyed it.
        let existing = slot.filter(|id| !self.runtime.world().dom.is_destroyed(*id));
        let id = match existing {
            Some(id) => id,
            None => {
                let mut w = self.runtime.world_mut();
                let id = rook_lua::input_object(
                    &mut w.dom,
                    0,
                    input_type,
                    UserInputState::Change,
                    (pos.0, pos.1),
                    delta,
                )?;
                *slot = Some(id);
                id
            }
        };
        // In place, so scripts watching its Changed see each update.
        self.set_property(id, "UserInputState", UserInputState::Change.into());
        self.set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(pos.0, pos.1, pos.2)),
        );
        self.set_property(
            id,
            "Delta",
            Value::Vector3(Vector3::new(delta.0, delta.1, 0.0)),
        );
        Some(id)
    }

    pub(super) fn mouse_button_object(
        &mut self,
        index: usize,
        down: bool,
        pos: (f32, f32),
        delta: (f32, f32),
    ) -> Option<InstanceId> {
        let state = if down {
            UserInputState::Begin
        } else {
            UserInputState::End
        };
        let existing = self.input.mouse_buttons[index]
            .filter(|&id| !self.runtime.world().dom.is_destroyed(id));
        let id = match existing {
            Some(id) => {
                self.set_property(id, "UserInputState", state.into());
                self.set_property(
                    id,
                    "Position",
                    Value::Vector3(Vector3::new(pos.0, pos.1, 0.0)),
                );
                id
            }
            None => self.new_input_object(
                0,
                UserInputType::MOUSE_BUTTONS[index],
                state,
                pos,
                (0.0, 0.0),
            )?,
        };
        self.input.mouse_buttons[index] = Some(id);
        self.set_property(
            id,
            "Delta",
            Value::Vector3(Vector3::new(delta.0, delta.1, 0.0)),
        );
        self.runtime.world_mut().input.note_modifiers(id);
        Some(id)
    }

    fn press_key_object(&mut self, key: u32, pos: (f32, f32)) -> Option<InstanceId> {
        let existing = (self.input.keys.get(&key).copied())
            .filter(|&id| !self.runtime.world().dom.is_destroyed(id));
        let Some(id) = existing else {
            let id = self.new_input_object(
                key,
                UserInputType::Keyboard,
                UserInputState::Begin,
                pos,
                (0.0, 0.0),
            )?;
            self.input.keys.insert(key, id);
            self.runtime.world_mut().input.note_modifiers(id);
            return Some(id);
        };
        self.runtime.world_mut().input.note_modifiers(id);
        self.set_property(id, "UserInputState", UserInputState::Begin.into());
        self.set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(pos.0, pos.1, 0.0)),
        );
        Some(id)
    }

    pub(super) fn typed_key(&mut self, code: &str, down: bool, virtual_input: bool) -> bool {
        let processed = self.key(code, down, virtual_input);
        if down && code == "Escape" {
            self.drag_cancel();
        }
        processed
    }

    fn dispatch_key(
        &self,
        event: &'static str,
        object: InstanceId,
        gui_took: bool,
        code: &str,
        virtual_input: bool,
    ) -> bool {
        let mouse_event = if event == "InputBegan" {
            "KeyDown"
        } else {
            "KeyUp"
        };
        if !virtual_input {
            let processed = self.deliver(event, object, gui_took);
            if !gui_took {
                self.fire_mice_key(mouse_event, code);
            }
            return processed;
        }
        let processed = gui_took || self.runtime.context_action(object);
        if !processed {
            self.fire_mice_key(mouse_event, code);
        }
        self.announce(event, object, processed);
        processed
    }

    fn fire_mice_key(&self, event: &'static str, code: &str) {
        if let Some(s) = legacy_key_string(code) {
            for m in self.mice() {
                self.fire(m, event, s.clone());
            }
        }
    }

    pub(super) fn hold_unsent_key(&mut self, code: &str, down: bool) {
        let Some(value) = key_code_value(code) else {
            return;
        };
        if down
            || self.input.keys.contains_key(&value)
            || self.runtime.world().input.keys.contains(&value)
        {
            return;
        }
        let pos = self.runtime.world().input.mouse;
        if self.press_key_object(value, pos).is_some() {
            self.runtime.world_mut().input.keys.insert(value);
        }
    }

    pub(super) fn refocus_left_text_box(&self, code: &str, down: bool) {
        let Some(value) = key_code_value(code) else {
            return;
        };
        let left = {
            let mut w = self.runtime.world_mut();
            if w.input.keys.contains(&value) == down || w.gui.focus().is_some() {
                return;
            }
            let root = w.dom.root();
            (w.gui.take_focus_left()).filter(|&id| w.dom.is_ancestor_of(root, id))
        };
        if let Some(id) = left {
            self.runtime.focus_text_box(id, None);
        }
    }

    pub(super) fn repeated_key(&mut self, code: &str) {
        let held =
            key_code_value(code).is_some_and(|key| self.runtime.world().input.keys.contains(&key));
        if held {
            self.typed_key(code, true, true);
        }
    }

    pub(super) fn hardware_key(&mut self, code: &str, down: bool) -> bool {
        let turned = key_code_value(code)
            .is_some_and(|key| self.runtime.world().input.keys.contains(&key) != down);
        let processed = self.typed_key(code, down, false);
        if turned {
            self.runtime.controller_key(code, down);
        }
        processed
    }

    /// A key going down or up. A focused TextBox takes it first, and then
    /// it reaches scripts as processed, but not the legacy Mouse.
    fn key(&mut self, code: &str, down: bool, virtual_input: bool) -> bool {
        let Some(value) = key_code_value(code) else {
            return false;
        };
        let turned = self.runtime.world().input.keys.contains(&value) != down;
        if turned {
            self.runtime.world_mut().gui.input_reached_focus();
        }
        let pos = self.runtime.world().input.mouse;
        let mut processed = self.focused_text_box().is_some();
        if !down && code == "Escape" {
            processed |= std::mem::take(&mut self.input.escape_ended_box);
        }
        if down {
            // Auto-repeat doesn't begin the input again, but it repeats
            // a TextBox's editing keys (Inference).
            if !self.runtime.world_mut().input.keys.insert(value) {
                if processed && let Some(&obj) = self.input.keys.get(&value) {
                    self.edit_key(code, obj);
                }
                return processed;
            }
            let Some(obj) = self.press_key_object(value, pos) else {
                return processed;
            };
            if processed {
                self.edit_key(code, obj);
            } else {
                // Measured: shown prompts on the key trigger before
                // UserInputService hears it, as processed.
                processed = self.runtime.prompt_key(value, true);
            }
            self.note_input_type(UserInputType::Keyboard, Some(Preferred::KeyboardAndMouse));
            processed = self.dispatch_key("InputBegan", obj, processed, code, virtual_input);
        } else {
            if !self.runtime.world_mut().input.keys.remove(&value) {
                return processed;
            }
            let obj = self.input.keys.get(&value).copied().or_else(|| {
                self.new_input_object(
                    value,
                    UserInputType::Keyboard,
                    UserInputState::Begin,
                    pos,
                    (0.0, 0.0),
                )
            });
            let Some(obj) = obj else {
                return processed;
            };
            self.runtime.world_mut().input.note_modifiers(obj);
            // A release whose press a prompt took lets go of it, processed
            // (measured).
            processed |= self.runtime.prompt_key(value, false);
            self.set_property(obj, "UserInputState", UserInputState::End.into());
            self.note_input_type(UserInputType::Keyboard, Some(Preferred::KeyboardAndMouse));
            processed = self.dispatch_key("InputEnded", obj, processed, code, virtual_input);
        }
        // Measured: the engine drops the held Tool, not the backpack
        // CoreScript. On the press (Inference).
        if down && !processed && code == "Backspace" {
            self.runtime.drop_tools();
        }
        processed
    }
}
