//! Where tracks' clips come from: asset ids, fetched through the same
//! queue as `InsertService:LoadAsset`, and sequences registered with
//! `KeyframeSequenceProvider`.

use std::sync::Arc;

use rook_dom::{Dom, InstanceId};

use super::clip::Clip;
use super::{Animations, ClipKey, ClipState, REGISTERED};
use crate::runtime::world::World;

/// The clip `animation`'s `AnimationId` names, if it names one Rook can
/// load: an asset id in any form `rook_content` reads, or a registered
/// sequence.
pub(crate) fn clip_key(dom: &Dom, animation: InstanceId) -> Option<ClipKey> {
    // `AnimationId` reads `AnimationContent`, where it is stored.
    let id = dom.property_id(animation, "AnimationId")?;
    let stored = crate::api::properties::content_view(id).unwrap_or(id);
    let value = dom.property(animation, stored)?;
    let url = value.content_url()?.trim();
    if let Some(n) = url.strip_prefix(REGISTERED) {
        return n.parse().ok().map(ClipKey::Registered);
    }
    match rook_content::ContentRef::parse(url)? {
        rook_content::ContentRef::Asset { id, .. } => i64::try_from(id).ok().map(ClipKey::Asset),
        _ => None,
    }
}

/// A clip from `sequence`, a KeyframeSequence, under a new registered id.
pub(crate) fn register(w: &mut World, sequence: InstanceId) -> String {
    let a = &mut w.animation;
    let id = a.next_registered;
    a.next_registered += 1;
    let clip = Clip::read(&w.dom, sequence);
    a.clips
        .insert(ClipKey::Registered(id), ClipState::Ready(Arc::new(clip)));
    format!("{REGISTERED}{id}")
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
