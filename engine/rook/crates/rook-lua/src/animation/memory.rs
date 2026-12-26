use crate::characters_area::AT;
use std::collections::BTreeMap;
use std::mem::size_of;

use rook_dom::InstanceId;

use super::clip::{Clip, Curve, Key, Marker, Named};
use super::{ClipKey, ClipState};
use crate::api::methods::instances::scene_analysis::AnimationClipReport;
use crate::runtime::world::World;

fn clip_bytes(clip: &Clip) -> u64 {
    let mut total = size_of::<Clip>();
    total += clip.curves.capacity() * size_of::<Curve>();
    for curve in &clip.curves {
        total += curve.part0.capacity() + curve.part1.capacity();
        total += curve.keys.capacity() * size_of::<Key>();
    }
    total += clip.keyframes.capacity() * size_of::<Named>();
    for named in &clip.keyframes {
        total += named.name.capacity();
    }
    total += clip.reached.capacity() * size_of::<Named>();
    for named in &clip.reached {
        total += named.name.capacity();
    }
    total += clip.markers.capacity() * size_of::<Marker>();
    for marker in &clip.markers {
        total += marker.name.capacity() + marker.value.capacity();
    }
    total as u64
}

pub(crate) fn clip_reports(w: &World) -> Vec<AnimationClipReport> {
    let root = w.dom.root();
    let mut reports = Vec::new();
    for (key, state) in &w.area[AT].animation.clips {
        let ClipState::Ready(clip) = state else {
            continue;
        };
        let mut registered = None;
        let mut owners: BTreeMap<InstanceId, (String, &'static str, bool)> = BTreeMap::new();
        for (&track_id, track) in &w.area[AT].animation.tracks {
            if track.clip != Some(*key) {
                continue;
            }
            if let ClipKey::Registered(_) = key {
                if !track.running() || w.dom.is_destroyed(track_id) {
                    continue;
                }
                registered = Some(track.animation_id.clone());
            }
            let animator = track.animator;
            let in_model = w.dom.is_ancestor_of(root, animator);
            let name = if in_model {
                w.dom.full_name(animator)
            } else {
                w.dom.class_name(animator).to_owned()
            };
            owners
                .entry(animator)
                .or_insert((name, "Animator", in_model));
        }
        let name = match key {
            ClipKey::Asset(asset) => format!("rbxassetid://{asset}"),
            ClipKey::Registered(_) => match registered {
                Some(id) => id,
                None => continue,
            },
        };
        let in_model = owners.is_empty() || owners.values().any(|(_, _, in_model)| *in_model);
        reports.push(AnimationClipReport {
            name,
            size: clip_bytes(clip),
            owners: owners
                .into_values()
                .map(|(name, class, _)| (name, class))
                .collect(),
            in_model,
        });
    }
    reports
}
