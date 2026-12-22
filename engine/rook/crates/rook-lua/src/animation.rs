//! Character animation: Animators play AnimationTracks of
//! KeyframeSequences on the Motor6Ds of their rig, writing each joint's
//! `Transform` once a frame, after `RunService.PreAnimation` and before
//! physics (docs/behavior/characters/animation.md).
//!
//! The parts: a sequence read into a [`clip::Clip`], a track's playback
//! ([`track::Track`]), how a joint's tracks blend ([`blend`]), and how
//! poses ease ([`easing`]). Here are the World's state and the step that
//! ties them to the DOM. Clips from asset ids load through the same
//! queue as `InsertService:LoadAsset` (`AssetRequests`), so a track
//! plays without waiting and moves its rig once its clip arrives.

mod animator;
pub(crate) mod blend;
pub(crate) mod clip;
pub(crate) mod easing;
mod loading;
pub(crate) mod track;
mod velocities;

pub(crate) use animator::{step, step_animator};
pub(crate) use loading::{
    active_id, animation_id, clip_key, is_animation_clip_id, loaded, register,
    register_animation_clip, registered_id, request, retrieve, retrieve_animation_clip,
    retrieve_keyframe_sequence,
};
pub(crate) use velocities::{apply as apply_joint_velocities, same_assembly};

use std::sync::Arc;

use rook_dom::{Dom, InstanceId};
use rustc_hash::FxHashMap;

use clip::Clip;
use track::Track;

/// `Enum.AnimationPriority.Core`: a new KeyframeSequence's priority, and
/// the lowest (creator-docs AnimationPriority).
pub(crate) const CORE: u32 = 1000;

/// The prefix of the ids
/// `KeyframeSequenceProvider:RegisterActiveKeyframeSequence` hands out (Inference: Roblox's temporary ids read `rbxtemp://`).
pub(crate) const REGISTERED: &str = "rbxtemp://";

/// The prefix of the ids
/// `AnimationClipProvider:RegisterActiveAnimationClip` hands out
/// (Confirmed: creator-docs names the `active://` URL form).
pub(crate) const ACTIVE: &str = "active://";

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

#[derive(Debug, Default)]
pub(crate) struct Animations {
    /// By AnimationTrack.
    pub(crate) tracks: FxHashMap<InstanceId, Track>,
    /// Each Animator's tracks, in the order they were loaded.
    pub(crate) animators: FxHashMap<InstanceId, Vec<InstanceId>>,
    pub(crate) clips: FxHashMap<ClipKey, ClipState>,
    pub(crate) next_registered: u64,
    /// The AnimationClip each registered id names, as a private copy
    /// taken when it was registered.
    pub(crate) registered: FxHashMap<u64, InstanceId>,
    pub(crate) registered_clips: FxHashMap<String, InstanceId>,
    /// The joints each Animator posed at its last step, which go back to
    /// rest when no track poses them any more.
    pub(crate) posed: FxHashMap<InstanceId, Vec<InstanceId>>,
    pub(crate) ik: FxHashMap<InstanceId, crate::api::methods::characters::ik::Control>,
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

    /// The tracks of `animator` a script can still reach, in load order.
    pub(crate) fn tracks_of(&self, dom: &Dom, animator: InstanceId) -> Vec<InstanceId> {
        (self.animators.get(&animator).into_iter().flatten())
            .copied()
            .filter(|&t| !dom.is_destroyed(t))
            .collect()
    }

    /// Whether no Animator has a track: the step has nothing to do.
    pub(crate) fn is_idle(&self) -> bool {
        self.animators.is_empty()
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
        self.registered.retain(|_, &mut sequence| sequence != id);
        self.registered_clips.retain(|_, &mut clip| clip != id);
        self.posed.remove(&id);
        self.ik.remove(&id);
    }
}

#[cfg(test)]
mod tests;
