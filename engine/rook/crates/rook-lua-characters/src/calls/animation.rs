//! The engine's animation step: once a frame, after
//! `RunService.PreAnimation` and before physics, Animators move their
//! tracks on and pose their rigs (creator-docs RunService.PreAnimation).

use crate::Runtime;
use crate::animation::clips::{self, SharedClip};
use crate::animation::replication::{TrackChanged, TrackMessage};
use crate::characters_area::AT;
use crate::runtime::world::MessageType;
use rook_dom::InstanceId;
use rustc_hash::FxHashSet;

pub trait AnimationRuntime {
    fn step_controls(&self, dt: f64);
    fn step_animations(&self, dt: f64);
    fn take_track_changes(&self) -> Vec<TrackChanged>;
    fn playing_tracks(&self) -> Vec<TrackChanged>;
    fn apply_track(&self, from: Option<InstanceId>, message: &TrackMessage);
    fn take_registered_clips(&self) -> Vec<SharedClip>;
    fn offered_clips(&self, player: InstanceId, told: &FxHashSet<String>) -> Vec<SharedClip>;
    fn receive_clip(&self, from: Option<InstanceId>, clip: &SharedClip);
    fn release_clips(&self, player: InstanceId);
}

impl AnimationRuntime for Runtime {
    fn take_track_changes(&self) -> Vec<TrackChanged> {
        std::mem::take(&mut self.world_mut().area[AT].animation.log)
    }

    fn playing_tracks(&self) -> Vec<TrackChanged> {
        let w = self.world();
        w.area[AT].animation.playing_tracks(&w.dom)
    }

    fn apply_track(&self, from: Option<InstanceId>, message: &TrackMessage) {
        self.guarded(|| {
            if let Err(e) =
                crate::api::methods::animation::replication::apply(self.lua(), from, message)
            {
                self.world_mut()
                    .push_log(MessageType::Error, format!("AnimationTrack: {e}"));
            }
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn take_registered_clips(&self) -> Vec<SharedClip> {
        let mut w = self.world_mut();
        let ids = std::mem::take(&mut w.area[AT].animation.clips_unsent);
        ids.iter().filter_map(|id| clips::shared(&w, id)).collect()
    }

    fn offered_clips(&self, player: InstanceId, told: &FxHashSet<String>) -> Vec<SharedClip> {
        let w = self.world();
        let ids = clips::offered(&w, player, told);
        ids.iter().filter_map(|id| clips::shared(&w, id)).collect()
    }

    fn receive_clip(&self, from: Option<InstanceId>, clip: &SharedClip) {
        self.guarded(|| {
            if let Err(e) =
                crate::api::methods::animation::replication::receive_clip(self.lua(), from, clip)
            {
                self.world_mut()
                    .push_log(MessageType::Error, format!("KeyframeSequence: {e}"));
            }
        });
    }

    fn release_clips(&self, player: InstanceId) {
        self.guarded(|| {
            if let Err(e) =
                crate::api::methods::animation::replication::release_clips(self.lua(), player)
            {
                self.world_mut()
                    .push_log(MessageType::Error, format!("KeyframeSequence: {e}"));
            }
        });
    }

    fn step_controls(&self, dt: f64) {
        let mut w = self.world_mut();
        let w = &mut *w;
        crate::animation::solve_controls(&mut w.dom, &mut w.area[AT].animation, dt);
    }

    /// Step every Animator `dt` seconds, then fire what the tracks reached
    /// (`KeyframeReached`, markers, `DidLoop`, `Stopped`, `Ended`).
    ///
    /// The joints' new `Transform`s go into the journal for physics and
    /// drawing without firing `Changed` (Inference: as physics' writes).
    fn step_animations(&self, dt: f64) {
        let events = {
            let mut w = self.world_mut();
            let w = &mut *w;
            crate::animation::step(&mut w.dom, &mut w.area[AT].animation, dt)
        };
        if events.is_empty() {
            return;
        }
        self.guarded(|| {
            crate::api::methods::animation::fire_events(self.lua(), events);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }
}
