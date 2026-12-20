//! Where tracks' clips come from: asset ids, fetched through the same
//! queue as `InsertService:LoadAsset`, and clips registered with
//! `KeyframeSequenceProvider` or `AnimationClipProvider`.

use std::sync::Arc;

use rook_dom::{Dom, InstanceId};

use super::clip::Clip;
use super::{ACTIVE, Animations, ClipKey, ClipState, REGISTERED};
use crate::runtime::world::World;

/// The `AnimationId` a track loaded from `animation` keeps: the identity
/// `Animator:GetTrackByAnimationId` matches, independent of the clip's
/// loading state and later changes to the Animation.
pub(crate) fn animation_id(dom: &Dom, animation: InstanceId) -> Option<String> {
    // `AnimationId` reads `AnimationContent`, where it is stored.
    let id = dom.property_id(animation, "AnimationId")?;
    let stored = crate::api::properties::content_view(id).unwrap_or(id);
    let value = dom.property(animation, stored)?;
    Some(value.content_url()?.trim().to_owned())
}

/// The number in a registered temporary id (`rbxtemp://12`).
pub(crate) fn registered_id(url: &str) -> Option<u64> {
    url.trim().strip_prefix(REGISTERED)?.parse().ok()
}

/// The number in an `active://12` id.
pub(crate) fn active_id(url: &str) -> Option<u64> {
    url.trim().strip_prefix(ACTIVE)?.parse().ok()
}

/// The clip `animation`'s `AnimationId` names, if it names one Rook can
/// load: an asset id in any form `rook_content` reads, or a registered
/// clip.
pub(crate) fn clip_key(dom: &Dom, animation: InstanceId) -> Option<ClipKey> {
    let url = animation_id(dom, animation)?;
    if let Some(n) = registered_id(&url).or_else(|| active_id(&url)) {
        return Some(ClipKey::Registered(n));
    }
    match rook_content::ContentRef::parse(&url)? {
        rook_content::ContentRef::Asset { id, .. } => i64::try_from(id).ok().map(ClipKey::Asset),
        _ => None,
    }
}

/// Register `clip`, an AnimationClip, under the next temporary id: its
/// clip is read once and a private copy is kept for retrieval.
fn register_clip(w: &mut World, clip: InstanceId) -> u64 {
    let id = w.animation.next_registered;
    w.animation.next_registered += 1;
    let read = Clip::read(&w.dom, clip);
    let copy = w.dom.copy_instance(clip);
    let a = &mut w.animation;
    a.clips
        .insert(ClipKey::Registered(id), ClipState::Ready(Arc::new(read)));
    a.registered.insert(id, copy);
    id
}

/// A clip registered under a `rbxtemp://` id, the hash form
/// `KeyframeSequenceProvider:RegisterKeyframeSequence` and
/// `AnimationClipProvider:RegisterAnimationClip` return.
pub(crate) fn register(w: &mut World, clip: InstanceId) -> String {
    format!("{REGISTERED}{}", register_clip(w, clip))
}

/// A clip registered under an `active://` id, which
/// `AnimationClipProvider:RegisterActiveAnimationClip` returns.
pub(crate) fn register_active(w: &mut World, clip: InstanceId) -> String {
    format!("{ACTIVE}{}", register_clip(w, clip))
}

/// A fresh copy of the clip registered under `id`, or `None` when no id
/// was handed out or its copy is gone.
pub(crate) fn retrieve(w: &mut World, id: u64) -> Option<InstanceId> {
    let source = *w.animation.registered.get(&id)?;
    (!w.dom.is_destroyed(source)).then(|| w.dom.copy_instance(source))
}

/// Ask for `key`'s clip unless it is loaded or on its way.
pub(crate) fn request(w: &mut World, key: ClipKey) {
    if w.animation.clips.contains_key(&key) {
        return;
    }
    match key {
        ClipKey::Asset(id) => {
            w.animation.clips.insert(key, ClipState::Loading);
            w.assets.queue_animation(id);
        }
        // A registered id that was never handed out.
        ClipKey::Registered(_) => _ = w.animation.clips.insert(key, ClipState::Failed),
    }
}

/// An animation asset arrived: `model` holds its instances. Its first
/// KeyframeSequence is the clip; the model goes.
pub(crate) fn loaded(
    dom: &mut Dom,
    animations: &mut Animations,
    id: i64,
    model: Option<InstanceId>,
) {
    let state = model
        .and_then(|m| {
            (dom.descendants(m).into_iter()).find(|&d| dom.class_name(d) == "KeyframeSequence")
        })
        .map_or(ClipState::Failed, |sequence| {
            ClipState::Ready(Arc::new(Clip::read(dom, sequence)))
        });
    if let ClipState::Failed = state {
        tracing::debug!(asset = id, "animation asset held no KeyframeSequence");
    }
    animations.clips.insert(ClipKey::Asset(id), state);
    if let Some(m) = model {
        rook_dom::ignore_stale(dom.destroy(m));
    }
}
