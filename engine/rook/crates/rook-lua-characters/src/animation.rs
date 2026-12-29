//! Character animation: Animators play AnimationTracks of
//! KeyframeSequences on the Motor6Ds of their rig, writing each joint's
//! `Transform` once a frame, after `RunService.PreAnimation` and before
//! physics (docs/behavior/characters/animation.md).
//!
//! The parts: a sequence read into a [`clip::Clip`], a track's playback
//! ([`track::Track`]), how a joint's tracks blend ([`blend`]), and how
//! poses ease ([`easing`]). Here are the World's state and the step that
//! ties them to the DOM. Clips from asset ids are read on the content
//! loader's workers (`rook_content::Want::Animation`), so a track
//! plays without waiting and moves its rig once its clip arrives.

mod animator;
pub(crate) mod blend;
pub(crate) mod clip;
pub(crate) mod clips;
pub(crate) mod easing;
mod loading;
pub(crate) mod memory;
pub(crate) mod replication;
pub(crate) mod track;
mod velocities;

pub(crate) use animator::{solve_controls, step, step_animator};
pub use loading::read_animation;
pub(crate) use loading::{
    animation_id, animation_url, clip_key, delay_length, is_animation_clip_id, is_temporary_id,
    loaded, register_animation_clip, request, retrieve_animation_clip, retrieve_keyframe_sequence,
};
pub(crate) use velocities::{apply as apply_joint_velocities, same_assembly};

use std::sync::Arc;

use rook_dom::{Dom, InstanceId};
use rustc_hash::{FxHashMap, FxHashSet};

use clip::Clip;
use track::Track;

/// `Enum.AnimationPriority.Core`: a new KeyframeSequence's priority, and
/// the lowest (creator-docs AnimationPriority).
pub(crate) const CORE: u32 = 1000;

/// Where a track's clip comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ClipKey {
    Asset(i64),
    Registered(u64),
}

#[derive(Debug, Clone)]
pub(crate) enum ClipState {
    Loading,
    Ready(Arc<Clip>),
    /// It didn't load, or held no KeyframeSequence: its tracks play
    /// moving nothing.
    Failed,
}

const FETCH_FRAMES: u64 = 2;

#[derive(Debug, Default)]
pub(crate) struct Animations {
    /// By AnimationTrack.
    pub(crate) tracks: FxHashMap<InstanceId, Track>,
    /// Each Animator's tracks, in the order they were loaded.
    pub(crate) animators: FxHashMap<InstanceId, Vec<InstanceId>>,
    pub(crate) clips: FxHashMap<ClipKey, ClipState>,
    /// The AnimationClip each registered id names, as a private copy
    /// taken when it was registered.
    pub(crate) registered_clips: FxHashMap<String, InstanceId>,
    pub(crate) length_from: FxHashMap<ClipKey, u64>,
    fetched: FxHashMap<ClipKey, u64>,
    pub(crate) ik: FxHashMap<InstanceId, crate::api::methods::characters::ik::Control>,
    pub(crate) log: Vec<replication::TrackChanged>,
    pub(crate) clip_holders: FxHashMap<String, clips::Holders>,
    pub(crate) clip_order: Vec<String>,
    pub(crate) clips_unsent: Vec<String>,
    pub(crate) clips_sent: FxHashSet<String>,
    pub(crate) replicas: FxHashMap<(Option<InstanceId>, InstanceId), InstanceId>,
    pub(crate) replica_from: FxHashMap<InstanceId, Option<InstanceId>>,
    pub(crate) replica_ids: FxHashMap<InstanceId, FxHashSet<String>>,
}

impl Animations {
    pub(crate) fn clip(&self, key: Option<ClipKey>) -> Option<&Arc<Clip>> {
        match self.clips.get(&key?)? {
            ClipState::Ready(clip) => Some(clip),
            ClipState::Loading | ClipState::Failed => None,
        }
    }

    pub(crate) fn track_clip(&self, track: InstanceId) -> Option<&Arc<Clip>> {
        self.clip(self.tracks.get(&track)?.clip)
    }

    pub(crate) fn traits_clip(
        &self,
        track: InstanceId,
        frame: u64,
        is_client: bool,
    ) -> Option<&Arc<Clip>> {
        let held = self.tracks.get(&track).filter(|t| frame >= t.read_from)?;
        let from = held.clip.and_then(|key| self.length_from.get(&key));
        self.track_clip(track)
            .filter(|_| is_client || from.is_none_or(|&first| frame >= first))
    }

    pub(crate) fn arrived_clip(
        &self,
        track: InstanceId,
        frame: u64,
        is_client: bool,
    ) -> Option<&Arc<Clip>> {
        let held = self.tracks.get(&track).filter(|t| frame >= t.read_from)?;
        let from = held.clip.and_then(|key| self.length_from.get(&key));
        self.track_clip(track).filter(|_| match from {
            Some(&first) => frame >= first || (is_client && held.playing),
            None => held.stepped || is_client,
        })
    }

    pub(crate) fn fetch_replica(&mut self, track: InstanceId, frame: u64) {
        let Some(t) = self.tracks.get_mut(&track) else {
            return;
        };
        if let Some(key @ ClipKey::Registered(_)) = t.clip {
            t.read_from = *self.fetched.entry(key).or_insert(frame + FETCH_FRAMES);
        }
    }

    /// The tracks of `animator` a script can still reach, and destroyed
    /// ones still playing, in load order.
    pub(crate) fn tracks_of(&self, dom: &Dom, animator: InstanceId) -> Vec<InstanceId> {
        (self.animators.get(&animator).into_iter().flatten())
            .copied()
            .filter(|&t| {
                !dom.is_destroyed(t) || self.tracks.get(&t).is_some_and(track::Track::poses)
            })
            .collect()
    }

    /// Drop what is kept about `id`, which is being freed.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        if let Some(track) = self.tracks.remove(&id)
            && let Some(list) = self.animators.get_mut(&track.animator)
        {
            list.retain(|&t| t != id);
        }
        if let Some(tracks) = self.animators.remove(&id) {
            for t in tracks {
                self.tracks.remove(&t);
            }
        }
        self.registered_clips.retain(|_, &mut clip| clip != id);
        self.ik.remove(&id);
        if self.replica_from.remove(&id).is_some() {
            self.replicas.retain(|_, &mut track| track != id);
        }
        self.replica_ids.remove(&id);
    }
}

#[cfg(test)]
mod tests;
