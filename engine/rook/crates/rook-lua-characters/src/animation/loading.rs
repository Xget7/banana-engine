//! Where tracks' clips come from: asset ids, read into clips on the
//! content loader's workers, and clips registered with
//! `KeyframeSequenceProvider` or `AnimationClipProvider`.

use crate::characters_area::AT;
use std::sync::Arc;

use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use super::clip::Clip;
use super::{Animations, ClipKey, ClipState};
use crate::runtime::world::World;

/// The `AnimationId` a track loaded from `animation` keeps: the identity
/// `Animator:GetTrackByAnimationId` matches, independent of the clip's
/// loading state and later changes to the Animation.
pub(crate) fn animation_id(dom: &Dom, animation: InstanceId) -> Option<String> {
    Some(animation_url(dom, animation)?.trim().to_owned())
}

pub(crate) fn animation_url(dom: &Dom, animation: InstanceId) -> Option<String> {
    // `AnimationId` reads `AnimationContent`, where it is stored.
    let id = dom.property_id(animation, "AnimationId")?;
    let stored = crate::api::properties::content_view(id).unwrap_or(id);
    let value = dom.property(animation, stored)?;
    Some(value.content_url()?.to_owned())
}

pub(crate) fn is_temporary_id(url: &str) -> bool {
    let url = url.trim();
    (url.strip_prefix("rbxtemp://")
        .or(url.strip_prefix("active://")))
    .is_some_and(|number| number.parse::<u64>().is_ok())
}

pub(crate) fn is_animation_clip_id(url: &str) -> bool {
    url.len() == 32 && url.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn hashed_clip_key(id: &str) -> u64 {
    let hi = u64::from_str_radix(&id[..16], 16).unwrap_or(0);
    let lo = u64::from_str_radix(&id[16..], 16).unwrap_or(0);
    (hi ^ lo) | (1 << 63)
}

fn hash_str(hasher: &mut blake3::Hasher, text: &str) {
    hasher.update(&(text.len() as u64).to_le_bytes());
    hasher.update(text.as_bytes());
}

fn hash_u32(hasher: &mut blake3::Hasher, value: u32) {
    hasher.update(&value.to_le_bytes());
}

fn hash_u64(hasher: &mut blake3::Hasher, value: u64) {
    hasher.update(&value.to_le_bytes());
}

fn relative_path(dom: &Dom, root: InstanceId, target: InstanceId) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    let mut current = target;
    for _ in 0..256 {
        if current == root {
            path.reverse();
            return Some(path);
        }
        let parent = dom.parent(current)?;
        let index = dom
            .children(parent)
            .iter()
            .position(|&child| child == current)?;
        path.push(index);
        current = parent;
    }
    None
}

fn hash_value(dom: &Dom, root: InstanceId, value: &Value, hasher: &mut blake3::Hasher) {
    if let Value::Ref(reference) = value {
        match reference {
            None => {
                hasher.update(b"ref:none");
            }
            Some(reference) => {
                let target = InstanceId::from_ref(*reference);
                match relative_path(dom, root, target) {
                    Some(path) => {
                        hasher.update(b"ref:in:");
                        hash_u64(hasher, path.len() as u64);
                        for index in path {
                            hash_u64(hasher, index as u64);
                        }
                    }
                    None => {
                        hasher.update(b"ref:out:");
                        hash_u64(hasher, reference.0);
                    }
                }
            }
        }
        return;
    }
    hash_str(hasher, &format!("{value:?}"));
}

fn hash_instance(dom: &Dom, root: InstanceId, id: InstanceId, hasher: &mut blake3::Hasher) {
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let Some(instance) = dom.get(id) else {
            hasher.update(b"missing");
            continue;
        };
        hash_str(hasher, dom.class_name(id));
        hash_str(hasher, instance.name());
        let mut properties: Vec<_> = instance
            .properties()
            .iter()
            .map(|(property, value)| (property.0, value))
            .collect();
        properties.sort_unstable_by_key(|(property, _)| *property);
        hash_u64(hasher, properties.len() as u64);
        for (property, value) in properties {
            hash_u32(hasher, property);
            hash_value(dom, root, value, hasher);
        }
        let mut attributes: Vec<_> = instance.attributes.iter().collect();
        attributes.sort_unstable_by(|a, b| a.0.cmp(b.0));
        hash_u64(hasher, attributes.len() as u64);
        for (name, value) in attributes {
            hash_str(hasher, name);
            hash_value(dom, root, value, hasher);
        }
        let mut tags: Vec<_> = instance.tags().iter().map(String::as_str).collect();
        tags.sort_unstable();
        hash_u64(hasher, tags.len() as u64);
        for tag in tags {
            hash_str(hasher, tag);
        }
        let children = dom.children(id);
        hash_u64(hasher, children.len() as u64);
        stack.extend(children.iter().rev().copied());
    }
}

pub(super) fn clip_content_id(dom: &Dom, clip: InstanceId) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"rook.animation-clip-id.v1\0");
    hash_instance(dom, clip, clip, &mut hasher);
    let hash = hasher.finalize();
    let mut id = String::with_capacity(32);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in &hash.as_bytes()[..16] {
        id.push(HEX[(byte >> 4) as usize] as char);
        id.push(HEX[(byte & 0xf) as usize] as char);
    }
    id
}

/// The clip `animation`'s `AnimationId` names, if it names one Rook can
/// load: an asset id in any form `rook_content` reads, or a registered
/// clip.
pub(crate) fn clip_key(dom: &Dom, animation: InstanceId) -> Option<ClipKey> {
    let url = animation_id(dom, animation)?;
    if is_animation_clip_id(&url) {
        return Some(ClipKey::Registered(hashed_clip_key(&url)));
    }
    match rook_content::ContentRef::parse(&url)? {
        rook_content::ContentRef::Asset { id, .. } => i64::try_from(id).ok().map(ClipKey::Asset),
        _ => None,
    }
}

pub(crate) fn register_animation_clip(w: &mut World, clip: InstanceId) -> (String, InstanceId) {
    let cloned = w.dom.copy_instance(clip);
    let parts = super::clips::pack(&w.dom, cloned);
    let copy = super::clips::build(&mut w.dom, &parts).unwrap_or(cloned);
    if copy != cloned {
        w.dom.destroy(cloned).ok();
    }
    let id = clip_content_id(&w.dom, copy);
    if let Some(&stored) = w.area[AT].animation.registered_clips.get(&id) {
        w.dom.destroy(copy).ok();
        return (id, stored);
    }
    let read = Clip::read(&w.dom, copy);
    let key = ClipKey::Registered(hashed_clip_key(&id));
    if w.is_client {
        delay_length(w, key);
    }
    let a = &mut w.area[AT].animation;
    a.clips.insert(key, ClipState::Ready(Arc::new(read)));
    a.registered_clips.insert(id.clone(), copy);
    (id, copy)
}

pub(crate) fn delay_length(w: &mut World, key: ClipKey) {
    let next = w.scheduler.frame() + 1;
    w.area[AT].animation.length_from.entry(key).or_insert(next);
}

pub(crate) fn retrieve_animation_clip(w: &World, id: &str) -> Option<InstanceId> {
    w.area[AT].animation.registered_clips.get(id).copied()
}

pub(crate) fn retrieve_keyframe_sequence(w: &mut World, id: &str) -> Option<InstanceId> {
    let source = retrieve_animation_clip(w, id)?;
    if w.is_client {
        let key = ClipKey::Registered(hashed_clip_key(id));
        w.area[AT]
            .animation
            .length_from
            .insert(key, w.scheduler.frame());
    }
    (w.dom.class_name(source) == "KeyframeSequence").then(|| w.dom.copy_instance(source))
}

/// Ask for `key`'s clip unless it is loaded or on its way.
pub(crate) fn request(w: &mut World, key: ClipKey) {
    if w.area[AT].animation.clips.contains_key(&key) {
        return;
    }
    match key {
        ClipKey::Asset(id) => {
            w.area[AT].animation.clips.insert(key, ClipState::Loading);
            w.assets.queue_animation(id);
        }
        // A registered id that was never handed out.
        ClipKey::Registered(_) => _ = w.area[AT].animation.clips.insert(key, ClipState::Failed),
    }
}

/// What a decode worker makes of an animation's file
/// (`rook_content::Want::Animation`): the clip of its first
/// KeyframeSequence, packed for [`loaded`].
pub fn read_animation(file: &[u8]) -> Option<Vec<u8>> {
    let file = rook_formats::load(file).ok()?;
    let mut dom = Dom::new();
    let model = dom.create_by_name("Model").ok()?;
    rook_formats::into_dom(file.dom, &mut dom, model);
    let sequence =
        (dom.descendants(model).into_iter()).find(|&d| dom.class_name(d) == "KeyframeSequence")?;
    rmp_serde::to_vec(&Clip::read(&dom, sequence)).ok()
}

/// An animation asset arrived: `clip` is what [`read_animation`] packed.
pub(crate) fn loaded(animations: &mut Animations, id: i64, clip: Option<&[u8]>) {
    let state = clip
        .and_then(|packed| rmp_serde::from_slice(packed).ok())
        .map_or(ClipState::Failed, |clip| ClipState::Ready(Arc::new(clip)));
    if let ClipState::Failed = state {
        tracing::debug!(asset = id, "animation asset held no KeyframeSequence");
    }
    animations.clips.insert(ClipKey::Asset(id), state);
}
