use glam::Vec2;
use rook_dom::InstanceId;
use rook_lua_interface::InterfaceRuntime;
use rook_types::{UserInputState, UserInputType, Value, Vector3};

use super::{ClickEvent, ClickKind, gui_point};
use crate::DataModel;

pub(super) type FingerId = (Option<InstanceId>, i64);

const TAP_SLOP: f32 = 8.0;
const PAN_SLOP: f32 = 12.0;
const SWIPE_SLOP: f32 = 20.0;
const LONG_PRESS_SECONDS: f64 = 1.0;

fn screen_point((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

fn swipe_direction((x, y): (f32, f32)) -> u32 {
    match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
        (true, true, _) => 0,
        (true, false, _) => 1,
        (false, _, false) => 2,
        (false, _, true) => 3,
    }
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
    origin: (f32, f32),
    pressed_at: f64,
    moved_at: f64,
    long_pressed: bool,
    panning: bool,
    dragging: bool,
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
            _ => {
                let lifted = state == UserInputState::End;
                self.touch_ended(id, at, lifted, &mut clicks)
            }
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
        let window = at;
        let at = gui_point(at);
        for &hit in began {
            if hits.contains(&hit) && !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime.touch_tap(hit, at, None);
            }
        }
        if let Some(uis) = self.uis() {
            self.runtime.touch_tap(uis, at, Some(gui_took));
            self.runtime.touch_tap_in_world(uis, window, gui_took);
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
        let now = self.runtime.world().scheduler.now();
        self.input.fingers.push(Finger {
            id,
            object,
            at,
            start: Some(at),
            began: hits,
            button: target.filter(|_| !is_box),
            detector,
            origin: at,
            pressed_at: now,
            moved_at: now,
            long_pressed: false,
            panning: false,
            dragging: false,
        });
        self.deliver_touch(["InputBegan", "TouchStarted"], object, gui_took)
    }

    fn touch_moved(&mut self, id: FingerId, at: (f32, f32)) -> bool {
        let now = self.runtime.world().scheduler.now();
        let hits = self.gui_hits_at(at);
        let Some(finger) = self.input.fingers.iter_mut().find(|f| f.id == id) else {
            return false;
        };
        let delta = (at.0 - finger.at.0, at.1 - finger.at.1);
        let elapsed = (now - finger.moved_at) as f32;
        finger.at = at;
        finger.moved_at = now;
        finger
            .start
            .take_if(|s| Vec2::from(*s).distance(Vec2::from(at)) > TAP_SLOP);
        let total = (at.0 - finger.origin.0, at.1 - finger.origin.1);
        let pan = if finger.panning {
            let per_second = |step: f32| if elapsed > 0.0 { step / elapsed } else { 0.0 };
            Some((
                [total, (per_second(delta.0), per_second(delta.1))],
                UserInputState::Change,
            ))
        } else if Vec2::from(total).length() >= PAN_SLOP {
            finger.panning = true;
            Some(([total, (0.0, 0.0)], UserInputState::Begin))
        } else {
            None
        };
        let drag = !finger.dragging && Vec2::from(total).length() > PAN_SLOP;
        finger.dragging |= drag;
        let entered: Vec<InstanceId> = (hits.iter().copied())
            .filter(|hit| !finger.began.contains(hit))
            .collect();
        finger.began.extend(&entered);
        let (began, existing) = (finger.began.clone(), finger.object);
        let object = self.touch_object(existing, UserInputState::Change, at, delta);
        if let Some(finger) = self.input.fingers.iter_mut().find(|f| f.id == id) {
            finger.object = object;
        }
        for &hit in &began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                let event = if entered.contains(&hit) {
                    "InputBegan"
                } else {
                    "InputChanged"
                };
                self.fire_object_input(hit, event, object);
            }
        }
        let gui_took = self.any_active(&began);
        let processed = self.deliver_touch(["InputChanged", "TouchMoved"], object, gui_took);
        if let Some((motion, state)) = pan {
            self.pan(&began, gui_point(at), motion, state, gui_took);
        }
        if drag && let Some(uis) = self.uis() {
            self.runtime
                .touch_direction(uis, "TouchDrag", swipe_direction(total), Some(gui_took));
        }
        processed
    }

    fn pan(
        &self,
        began: &[InstanceId],
        at: (f32, f32),
        motion: [(f32, f32); 2],
        state: UserInputState,
        gui_took: bool,
    ) {
        for &hit in began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime.touch_pan(hit, at, motion, state, None);
            }
        }
        if let Some(uis) = self.uis() {
            self.runtime
                .touch_pan(uis, at, motion, state, Some(gui_took));
        }
    }

    fn swipe(&self, began: &[InstanceId], direction: u32) {
        for &hit in began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime
                    .touch_direction(hit, "TouchSwipe", direction, None);
            }
        }
        if let Some(uis) = self.uis() {
            let gui_took = self.any_active(began);
            self.runtime
                .touch_direction(uis, "TouchSwipe", direction, Some(gui_took));
        }
    }

    fn long_press(&self, began: &[InstanceId], at: (f32, f32), state: UserInputState) {
        let at = gui_point(at);
        for &hit in began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime.touch_long_press(hit, at, state, None);
            }
        }
        if let Some(uis) = self.uis() {
            let gui_took = self.any_active(began);
            self.runtime
                .touch_long_press(uis, at, state, Some(gui_took));
        }
    }

    pub(crate) fn hold_fingers(&mut self) {
        let now = self.runtime.world().scheduler.now();
        let mut held = Vec::new();
        for finger in &mut self.input.fingers {
            if !finger.long_pressed
                && finger.start.is_some()
                && now - finger.pressed_at >= LONG_PRESS_SECONDS
            {
                finger.long_pressed = true;
                held.push((finger.began.clone(), finger.at));
            }
        }
        for (began, at) in held {
            self.long_press(&began, at, UserInputState::Begin);
        }
    }

    fn touch_ended(
        &mut self,
        id: FingerId,
        at: (f32, f32),
        lifted: bool,
        clicks: &mut Vec<ClickEvent>,
    ) -> bool {
        let Some(index) = self.input.fingers.iter().position(|f| f.id == id) else {
            return false;
        };
        let finger = self.input.fingers.remove(index);
        let object = self.touch_object(finger.object, UserInputState::End, at, (0.0, 0.0));
        let hits = self.gui_hits_at(at);
        let gui_took = self.any_active(&hits);
        let over = self
            .press_target(&hits)
            .filter(|&t| self.runtime.world().dom.is_a(t, "GuiButton"));
        if let Some(button) = over {
            self.fire(button, "MouseButton1Up", screen_point(at));
            if lifted && finger.button == Some(button) {
                self.activate_button(button, object);
                self.fire(button, "MouseButton1Click", ());
            }
        }
        for &hit in &finger.began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.fire_object_input(hit, "InputEnded", object);
            }
        }
        let tapped = lifted
            && !finger.long_pressed
            && finger
                .start
                .is_some_and(|s| Vec2::from(s).distance(Vec2::from(at)) <= TAP_SLOP);
        if let Some(detector) = finger.detector
            && lifted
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
        if finger.long_pressed {
            self.long_press(&finger.began, at, UserInputState::End);
        }
        if finger.panning {
            let total = (at.0 - finger.origin.0, at.1 - finger.origin.1);
            let motion = [total, (0.0, 0.0)];
            let at = gui_point(at);
            self.pan(&finger.began, at, motion, UserInputState::End, gui_took);
        }
        let moved = (at.0 - finger.origin.0, at.1 - finger.origin.1);
        if lifted && Vec2::from(moved).length() > SWIPE_SLOP {
            self.swipe(&finger.began, swipe_direction(moved));
        }
        processed
    }
}
