use glam::Vec2;
use rook_dom::InstanceId;
use rook_types::{UserInputState, UserInputType, Value, Vector3};

use super::{ClickEvent, ClickKind, gui_point};
use crate::DataModel;

pub(super) type FingerId = (InstanceId, i64);

const TAP_SLOP: f32 = 8.0;

fn screen_point((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

#[derive(Debug)]
pub(super) struct Finger {
    id: FingerId,
    object: Option<InstanceId>,
    at: (f32, f32),
    start: Option<(f32, f32)>,
    began: Vec<InstanceId>,
    button: Option<InstanceId>,
    detector: Option<InstanceId>,
}

impl Finger {
    pub(super) fn forget(&mut self, id: InstanceId) {
        self.began.retain(|&b| b != id);
        for slot in [&mut self.object, &mut self.button, &mut self.detector] {
            slot.take_if(|s| *s == id);
        }
    }
}

impl DataModel {
    pub(super) fn touch(
        &mut self,
        id: FingerId,
        state: UserInputState,
        at: (f32, f32),
    ) -> Vec<ClickEvent> {
        self.ensure_mouse();
        self.note_input_type(UserInputType::Touch, None);
        let mut clicks = Vec::new();
        self.input.processed = match state {
            UserInputState::Begin => self.touch_began(id, at),
            UserInputState::Change => self.touch_moved(id, at),
            _ => self.touch_ended(id, at, &mut clicks),
        };
        clicks
    }

    fn touch_object(
        &self,
        existing: Option<InstanceId>,
        state: UserInputState,
        at: (f32, f32),
        delta: (f32, f32),
    ) -> Option<InstanceId> {
        let pos = gui_point(at);
        let live = existing.filter(|&id| !self.runtime.world().dom.is_destroyed(id));
        let Some(id) = live else {
            return self.new_input_object(0, UserInputType::Touch, state, pos, delta);
        };
        self.set_property(id, "UserInputState", state.into());
        for (name, (x, y)) in [("Position", pos), ("Delta", delta)] {
            self.set_property(id, name, Value::Vector3(Vector3::new(x, y, 0.0)));
        }
        Some(id)
    }

    fn deliver_touch(
        &self,
        events: [&'static str; 2],
        object: Option<InstanceId>,
        gui_took: bool,
    ) -> bool {
        let Some(object) = object else {
            return gui_took;
        };
        let [event, touch_event] = events;
        let processed = self.deliver(event, object, gui_took);
        if let (Some(uis), Ok(obj)) = (self.uis(), self.runtime.push_instance(object)) {
            self.fire(uis, touch_event, (obj, processed));
        }
        processed
    }

    fn tap(&self, began: &[InstanceId], hits: &[InstanceId], at: (f32, f32), gui_took: bool) {
        let at = gui_point(at);
        for &hit in began {
            if hits.contains(&hit) && !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime.touch_tap(hit, at, None);
            }
        }
        if let Some(uis) = self.uis() {
            self.runtime.touch_tap(uis, at, Some(gui_took));
        }
    }

    fn touch_began(&mut self, id: FingerId, at: (f32, f32)) -> bool {
        let object = self.touch_object(None, UserInputState::Begin, at, (0.0, 0.0));
        let hits = self.gui_hits_at(at);
        let target = self.press_target(&hits);
        self.leave_text_box(target, object);
        let is_box = target.is_some_and(|t| self.runtime.world().dom.is_a(t, "TextBox"));
        if !is_box && let Some(button) = target {
            self.fire(button, "MouseButton1Down", screen_point(at));
        }
        for &hit in &hits {
            self.fire_object_input(hit, "InputBegan", object);
        }
        if is_box && let Some(text_box) = target {
            let (x, y) = gui_point(at);
            self.focus_by_click(text_box, Vec2::new(x, y));
        }
        let gui_took = self.any_active(&hits);
        let detector = if gui_took { None } else { self.detector_at(at) };
        self.input.fingers.push(Finger {
            id,
            object,
            at,
            start: Some(at),
            began: hits,
            button: target.filter(|_| !is_box),
            detector,
        });
        self.deliver_touch(["InputBegan", "TouchStarted"], object, gui_took)
    }

    fn touch_moved(&mut self, id: FingerId, at: (f32, f32)) -> bool {
        let Some(finger) = self.input.fingers.iter_mut().find(|f| f.id == id) else {
            return false;
        };
        let delta = (at.0 - finger.at.0, at.1 - finger.at.1);
        finger.at = at;
        finger
            .start
            .take_if(|s| Vec2::from(*s).distance(Vec2::from(at)) > TAP_SLOP);
        let (began, existing) = (finger.began.clone(), finger.object);
        let object = self.touch_object(existing, UserInputState::Change, at, delta);
        if let Some(finger) = self.input.fingers.iter_mut().find(|f| f.id == id) {
            finger.object = object;
        }
        for &hit in &began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.fire_object_input(hit, "InputChanged", object);
            }
        }
        let gui_took = self.any_active(&began);
        self.deliver_touch(["InputChanged", "TouchMoved"], object, gui_took)
    }

    fn touch_ended(&mut self, id: FingerId, at: (f32, f32), clicks: &mut Vec<ClickEvent>) -> bool {
        let Some(index) = self.input.fingers.iter().position(|f| f.id == id) else {
            return false;
        };
        let finger = self.input.fingers.remove(index);
        let object = self.touch_object(finger.object, UserInputState::End, at, (0.0, 0.0));
        let gui_took = self.any_active(&finger.began);
        let hits = self.gui_hits_at(at);
        let over = self
            .press_target(&hits)
            .filter(|&t| self.runtime.world().dom.is_a(t, "GuiButton"));
        if let Some(button) = over {
            self.fire(button, "MouseButton1Up", screen_point(at));
            if finger.button == Some(button) {
                self.activate_button(button, object);
                self.fire(button, "MouseButton1Click", ());
            }
        }
        for &hit in &finger.began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.fire_object_input(hit, "InputEnded", object);
            }
        }
        let tapped = finger
            .start
            .is_some_and(|s| Vec2::from(s).distance(Vec2::from(at)) <= TAP_SLOP);
        if let Some(detector) = finger.detector
            && !self.any_active(&hits)
            && self.detector_at(at) == Some(detector)
        {
            clicks.push(ClickEvent {
                detector,
                kind: ClickKind::Click,
            });
        }
        let processed = self.deliver_touch(["InputEnded", "TouchEnded"], object, gui_took);
        if tapped {
            self.tap(&finger.began, &hits, at, gui_took);
        }
        processed
    }
}
