use glam::Vec2;
use rook_dom::InstanceId;
use rook_lua_interface::InterfaceRuntime;
use rook_types::{UserInputState, UserInputType, Value, Vector3};

use super::{ClickEvent, ClickKind, gui_point};
use crate::DataModel;

pub(super) type FingerId = (Option<InstanceId>, i64);

const TAP_SLOP: f32 = 4.0;
const TAP_SECONDS: f64 = 0.2;
const PAN_SLOP: f32 = 10.0;
const DRAG_SLOP: f32 = 12.0;
const SWIPE_SPEED: f32 = 220.0;
const PINCH_SLOP: f32 = 10.0;
const LONG_PRESS_SECONDS: f64 = 0.5;
const ROTATE_SLOP: f32 = 5.0 * std::f32::consts::PI / 180.0;
const CLOCK_SLACK: f64 = 1e-6;

#[derive(Debug, Clone, Copy)]
struct Rate<T> {
    from: T,
    since: f64,
}

fn per_second(change: f32, seconds: f64) -> f32 {
    if seconds > 0.0 {
        change / seconds as f32
    } else {
        0.0
    }
}

fn velocity(total: (f32, f32), pan: Rate<(f32, f32)>, now: f64) -> (f32, f32) {
    let seconds = now - pan.since;
    (
        per_second(total.0 - pan.from.0, seconds),
        per_second(total.1 - pan.from.1, seconds),
    )
}

#[derive(Debug, Default)]
pub(super) struct Gesture {
    total: (f32, f32),
    pan: Option<Rate<(f32, f32)>>,
    pair: Option<Pair>,
    taps: Vec<Tap>,
    presses: u64,
}

impl Gesture {
    pub(super) fn forget(&mut self, id: InstanceId) {
        for tap in &mut self.taps {
            tap.hits.retain(|&hit| hit != id);
        }
    }
}

#[derive(Debug)]
struct Tap {
    order: u64,
    at: (f32, f32),
    hits: Vec<InstanceId>,
    gui_took: bool,
}

#[derive(Debug)]
struct Pair {
    fingers: [FingerId; 2],
    spread: f32,
    angle: f32,
    pinch: Option<Rate<f32>>,
    scale: f32,
    rotate: Option<Rate<f32>>,
    rotation: f32,
}

fn centroid(points: &[(f32, f32)]) -> (f32, f32) {
    let sum = points
        .iter()
        .fold((0.0, 0.0), |sum, p| (sum.0 + p.0, sum.1 + p.1));
    let count = points.len().max(1) as f32;
    (sum.0 / count, sum.1 / count)
}

fn apart([a, b]: [(f32, f32); 2]) -> f32 {
    Vec2::from(a).distance(Vec2::from(b))
}

fn wrapped(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

fn heading([a, b]: [(f32, f32); 2]) -> f32 {
    (a.1 - b.1).atan2(a.0 - b.0)
}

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
    order: u64,
    long_pressed: bool,
    dragging: bool,
    moved: Option<(f32, f32)>,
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

    fn tap(&mut self) {
        let taps = std::mem::take(&mut self.input.gesture.taps);
        let Some(first) = taps.iter().min_by_key(|tap| tap.order) else {
            return;
        };
        let window: Vec<_> = taps.iter().map(|tap| tap.at).collect();
        for &hit in &first.hits {
            if taps.iter().all(|tap| tap.hits.contains(&hit))
                && !self.runtime.world().dom.is_destroyed(hit)
            {
                self.runtime.touch_tap(hit, &window, None);
            }
        }
        if let Some(uis) = self.uis() {
            let gui_took = taps.iter().any(|tap| tap.gui_took);
            let points: Vec<_> = window.iter().map(|&at| gui_point(at)).collect();
            self.runtime.touch_tap(uis, &points, Some(gui_took));
            self.runtime.touch_tap_in_world(uis, first.at, gui_took);
        }
    }

    fn points(&self) -> Vec<(f32, f32)> {
        self.input.fingers.iter().map(|f| f.at).collect()
    }

    fn over(&self, points: &[(f32, f32)]) -> Vec<InstanceId> {
        let Some((&first, rest)) = points.split_first() else {
            return Vec::new();
        };
        let mut hits = self.gui_hits_at(first);
        for &at in rest {
            let other = self.gui_hits_at(at);
            hits.retain(|hit| other.contains(hit));
        }
        hits
    }

    fn touch_began(&mut self, id: FingerId, at: (f32, f32)) -> bool {
        self.step_gestures();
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
        if self.input.fingers.is_empty() {
            self.input.gesture = Gesture::default();
        }
        let order = self.input.gesture.presses;
        self.input.gesture.presses += 1;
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
            order,
            long_pressed: false,
            dragging: false,
            moved: None,
        });
        self.pair_start();
        let processed = self.deliver_touch(["InputBegan", "TouchStarted"], object, gui_took);
        if self.input.fingers.len() > 1 {
            self.long_press_changed();
            self.pan(UserInputState::Change, gui_took);
        }
        processed
    }

    fn touch_moved(&mut self, id: FingerId, at: (f32, f32)) -> bool {
        let hits = self.gui_hits_at(at);
        let Some(finger) = self.input.fingers.iter_mut().find(|f| f.id == id) else {
            return false;
        };
        let delta = (at.0 - finger.at.0, at.1 - finger.at.1);
        finger.at = at;
        let waiting = finger.moved.unwrap_or_default();
        finger.moved = Some((waiting.0 + delta.0, waiting.1 + delta.1));
        finger
            .start
            .take_if(|s| Vec2::from(*s).distance(Vec2::from(at)) > TAP_SLOP);
        let total = (at.0 - finger.origin.0, at.1 - finger.origin.1);
        let drag = !finger.dragging && Vec2::from(total).length() > DRAG_SLOP;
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
        if self.input.fingers.len() == 1 {
            self.step_gestures();
        }
        if drag && let Some(uis) = self.uis() {
            self.runtime
                .touch_direction(uis, "TouchDrag", swipe_direction(total), Some(gui_took));
        }
        processed
    }

    pub(crate) fn step_gestures(&mut self) {
        let count = self.input.fingers.len() as f32;
        let mut sum = (0.0, 0.0);
        let mut before = Vec::new();
        let mut moved = Vec::new();
        for finger in &mut self.input.fingers {
            let delta = finger.moved.take();
            if delta.is_some() {
                moved.push((finger.id, finger.began.clone()));
            }
            let (x, y) = delta.unwrap_or_default();
            sum = (sum.0 + x, sum.1 + y);
            before.push((finger.at.0 - x, finger.at.1 - y));
        }
        if moved.is_empty() {
            self.hold_fingers();
            return;
        }
        if !self.long_press_changed() {
            self.hold_fingers();
        }
        let paired = self
            .input
            .gesture
            .pair
            .as_ref()
            .is_some_and(|pair| moved.iter().any(|(id, _)| pair.fingers.contains(id)));
        if paired {
            self.pinch_moved();
        }
        let gui_took = moved.iter().any(|(_, began)| self.any_active(began));
        self.pan_by(
            (sum.0 / count, sum.1 / count),
            centroid(&before),
            UserInputState::Change,
            gui_took,
        );
        if paired {
            self.rotate_moved();
        }
    }

    fn pan_by(
        &mut self,
        change: (f32, f32),
        before: (f32, f32),
        state: UserInputState,
        gui_took: bool,
    ) {
        let now = self.runtime.world().scheduler.now();
        let gesture = &mut self.input.gesture;
        gesture.total.0 += change.0;
        gesture.total.1 += change.1;
        if gesture.pan.is_some() {
            self.pan(state, gui_took);
        } else if Vec2::from(gesture.total).length() > PAN_SLOP {
            gesture.pan = Some(Rate {
                from: before,
                since: now,
            });
            self.pan(UserInputState::Begin, gui_took);
        }
    }

    fn pan(&self, state: UserInputState, gui_took: bool) {
        let Some(rate) = self.input.gesture.pan else {
            return;
        };
        let points = self.points();
        let now = self.runtime.world().scheduler.now();
        let speed = velocity(centroid(&points), rate, now);
        let motion = [self.input.gesture.total, speed];
        for hit in self.over(&points) {
            self.runtime.touch_pan(hit, &points, motion, state, None);
        }
        if let Some(uis) = self.uis() {
            let points: Vec<_> = points.into_iter().map(gui_point).collect();
            self.runtime
                .touch_pan(uis, &points, motion, state, Some(gui_took));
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
        for &hit in began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.runtime.touch_long_press(hit, at, state, None);
            }
        }
        if let Some(uis) = self.uis() {
            let gui_took = self.any_active(began);
            self.runtime
                .touch_long_press(uis, gui_point(at), state, Some(gui_took));
        }
    }

    fn long_press_changed(&self) -> bool {
        let Some(finger) = self.input.fingers.first().filter(|f| f.long_pressed) else {
            return false;
        };
        self.long_press(&finger.began, finger.at, UserInputState::Change);
        true
    }

    fn hold_fingers(&mut self) {
        let now = self.runtime.world().scheduler.now();
        let Some(finger) = self.input.fingers.first_mut() else {
            return;
        };
        if finger.long_pressed
            || now - finger.pressed_at < LONG_PRESS_SECONDS - CLOCK_SLACK
            || Vec2::from(finger.origin).distance(Vec2::from(finger.at)) > TAP_SLOP
        {
            return;
        }
        finger.long_pressed = true;
        let (began, at) = (finger.began.clone(), finger.at);
        self.long_press(&began, at, UserInputState::Begin);
    }

    fn touch_ended(
        &mut self,
        id: FingerId,
        at: (f32, f32),
        lifted: bool,
        clicks: &mut Vec<ClickEvent>,
    ) -> bool {
        let count = self.input.fingers.len() as f32;
        let Some(index) = self.input.fingers.iter().position(|f| f.id == id) else {
            return false;
        };
        let before = centroid(
            &(self.input.fingers.iter())
                .map(|f| {
                    let (x, y) = f.moved.unwrap_or_default();
                    (f.at.0 - x, f.at.1 - y)
                })
                .collect::<Vec<_>>(),
        );
        let finger = &mut self.input.fingers[index];
        let delta = (at.0 - finger.at.0, at.1 - finger.at.1);
        finger.at = at;
        let waiting = finger.moved.take();
        let moved = waiting.is_some() || delta != (0.0, 0.0);
        let (x, y) = waiting.unwrap_or_default();
        if self
            .input
            .gesture
            .pair
            .as_ref()
            .is_some_and(|pair| moved && pair.fingers.contains(&id))
        {
            self.pinch_moved();
            self.rotate_moved();
        }
        let gesture = &mut self.input.gesture;
        if waiting.is_some() && gesture.pan.is_none() {
            let gui_took = self.any_active(&self.input.fingers[index].began);
            self.pan_by(
                (x / count, y / count),
                before,
                UserInputState::Change,
                gui_took,
            );
        } else {
            gesture.total.0 += x / count;
            gesture.total.1 += y / count;
        }
        self.input.gesture.total.0 += delta.0 / count;
        self.input.gesture.total.1 += delta.1 / count;
        let finger = &self.input.fingers[index];
        let began = finger.began.clone();
        let (start, detector, button) = (finger.start, finger.detector, finger.button);
        let (order, pressed_at, long_pressed) =
            (finger.order, finger.pressed_at, finger.long_pressed);
        let object = self.touch_object(finger.object, UserInputState::End, at, (0.0, 0.0));
        self.input.fingers[index].object = object;
        let hits = self.gui_hits_at(at);
        let gui_took = self.any_active(&hits);
        let over = self
            .press_target(&hits)
            .filter(|&t| self.runtime.world().dom.is_a(t, "GuiButton"));
        if let Some(over) = over {
            self.fire(over, "MouseButton1Up", screen_point(at));
            if lifted && button == Some(over) {
                self.activate_button(over, object);
                self.fire(over, "MouseButton1Click", ());
            }
        }
        for &hit in &began {
            if !self.runtime.world().dom.is_destroyed(hit) {
                self.fire_object_input(hit, "InputEnded", object);
            }
        }
        let now = self.runtime.world().scheduler.now();
        let tapped = lifted
            && !long_pressed
            && now - pressed_at <= TAP_SECONDS + CLOCK_SLACK
            && start.is_some_and(|s| Vec2::from(s).distance(Vec2::from(at)) <= TAP_SLOP);
        if let Some(detector) = detector
            && lifted
            && !gui_took
            && self.detector_at(at) == Some(detector)
        {
            clicks.push(ClickEvent {
                detector,
                kind: ClickKind::Click,
            });
        }
        let processed = self.deliver_touch(["InputEnded", "TouchEnded"], object, gui_took);
        if tapped {
            self.input.gesture.taps.push(Tap {
                order,
                at,
                hits: began
                    .iter()
                    .copied()
                    .filter(|hit| hits.contains(hit))
                    .collect(),
                gui_took,
            });
        }
        let last = self.input.fingers.len() == 1;
        if last {
            self.tap();
        }
        if long_pressed {
            self.long_press(&began, at, UserInputState::End);
        } else {
            self.long_press_changed();
        }
        self.pinch_ended(id);
        let state = if last {
            UserInputState::End
        } else {
            UserInputState::Change
        };
        self.pan(state, gui_took);
        self.rotate_ended(id);
        if last
            && lifted
            && let Some(rate) = self.input.gesture.pan
        {
            let speed = velocity(at, rate, now);
            if Vec2::from(speed).length() > SWIPE_SPEED {
                self.swipe(&began, swipe_direction(speed));
            }
        }
        self.input.fingers.retain(|f| f.id != id);
        if long_pressed {
            self.hold_fingers();
        }
        processed
    }

    fn spread(&self, fingers: [FingerId; 2]) -> Option<[(f32, f32); 2]> {
        let at = |id| Some(self.input.fingers.iter().find(|f| f.id == id)?.at);
        Some([at(fingers[0])?, at(fingers[1])?])
    }

    fn pair_start(&mut self) {
        let [first, second] = self.input.fingers.as_slice() else {
            return;
        };
        let points = [first.at, second.at];
        self.input.gesture.pair = Some(Pair {
            fingers: [first.id, second.id],
            spread: apart(points),
            angle: heading(points),
            pinch: None,
            scale: 1.0,
            rotate: None,
            rotation: 0.0,
        });
    }

    fn pinch_moved(&mut self) {
        let now = self.runtime.world().scheduler.now();
        let Some(mut pair) = self.input.gesture.pair.take() else {
            return;
        };
        if let Some(points) = self.spread(pair.fingers)
            && pair.spread > 0.0
        {
            let distance = apart(points);
            let scale = distance / pair.spread;
            if let Some(rate) = pair.pinch {
                let speed = per_second(scale - rate.from, now - rate.since);
                self.paired("TouchPinch", points, [scale, speed], UserInputState::Change);
            } else if (distance - pair.spread).abs() > PINCH_SLOP {
                pair.pinch = Some(Rate {
                    from: pair.scale,
                    since: now,
                });
                self.paired("TouchPinch", points, [scale, 0.0], UserInputState::Begin);
            }
            pair.scale = scale;
        }
        self.input.gesture.pair = Some(pair);
    }

    fn rotate_moved(&mut self) {
        let now = self.runtime.world().scheduler.now();
        let Some(mut pair) = self.input.gesture.pair.take() else {
            return;
        };
        if let Some(points) = self.spread(pair.fingers) {
            let before = pair.rotation;
            pair.rotation = heading(points) - pair.angle;
            if let Some(rate) = pair.rotate {
                let speed = per_second(wrapped(pair.rotation - rate.from), now - rate.since);
                let motion = [pair.rotation, speed];
                self.paired("TouchRotate", points, motion, UserInputState::Change);
            } else if pair.rotation.abs() > ROTATE_SLOP {
                pair.rotate = Some(Rate {
                    from: before,
                    since: now,
                });
                let motion = [pair.rotation, 0.0];
                self.paired("TouchRotate", points, motion, UserInputState::Begin);
            }
        }
        self.input.gesture.pair = Some(pair);
    }

    fn pinch_ended(&mut self, id: FingerId) {
        let now = self.runtime.world().scheduler.now();
        let Some(pair) = &mut self.input.gesture.pair else {
            return;
        };
        if !pair.fingers.contains(&id) {
            return;
        }
        let (fingers, scale, rate) = (pair.fingers, pair.scale, pair.pinch.take());
        pair.spread = 0.0;
        if let Some(rate) = rate
            && let Some(points) = self.spread(fingers)
        {
            let speed = per_second(scale - rate.from, now - rate.since);
            self.paired("TouchPinch", points, [scale, speed], UserInputState::End);
        }
    }

    fn rotate_ended(&mut self, id: FingerId) {
        let now = self.runtime.world().scheduler.now();
        let Some(pair) = self.input.gesture.pair.take_if(|p| p.fingers.contains(&id)) else {
            return;
        };
        if let Some(rate) = pair.rotate
            && let Some(points) = self.spread(pair.fingers)
        {
            let speed = per_second(wrapped(pair.rotation - rate.from), now - rate.since);
            let motion = [pair.rotation, speed];
            self.paired("TouchRotate", points, motion, UserInputState::End);
        }
    }

    fn paired(
        &self,
        event: &'static str,
        points: [(f32, f32); 2],
        motion: [f32; 2],
        state: UserInputState,
    ) {
        let over = self.over(&points);
        for &hit in &over {
            self.runtime
                .touch_pair(hit, event, points, motion, state, None);
        }
        if let Some(uis) = self.uis() {
            let gui_took = self.any_active(&over);
            let points = points.map(gui_point);
            self.runtime
                .touch_pair(uis, event, points, motion, state, Some(gui_took));
        }
    }
}
