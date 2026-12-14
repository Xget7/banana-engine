//! An Animator's step: its tracks move on, then the joints of its rig
//! that they pose get their `Transform`.

use std::sync::Arc;

use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::clip::Clip;
use super::track::{Event, Track};
use super::{Animations, blend};

/// Step every Animator `dt` seconds: tracks move on, then each rig's
/// joints are posed. Returns the events to fire, track by track in load
/// order.
pub(crate) fn step(dom: &mut Dom, a: &mut Animations, dt: f64) -> Vec<(InstanceId, Event)> {
    let mut events = Vec::new();
    let animators: Vec<InstanceId> = a.animators.keys().copied().collect();
    for animator in animators {
        if dom.is_destroyed(animator) {
            a.forget(animator);
            continue;
        }
        let tracks = a.animators.get(&animator).cloned().unwrap_or_default();
        for t in tracks {
            if dom.is_destroyed(t) {
                a.forget(t);
                continue;
            }
            let Some(track) = a.tracks.get(&t) else {
                continue;
            };
            let clip = a.clip(track.clip).cloned();
            let Some(track) = a.tracks.get_mut(&t) else {
                continue;
            };
            events.extend(
                track
                    .advance(dt, clip.as_deref())
                    .into_iter()
                    .map(|e| (t, e)),
            );
        }
        pose(dom, a, animator);
    }
    events
}

/// Write the `Transform` of each joint of `animator`'s rig that a track
/// poses; ones posed last step and not now go back to rest.
fn pose(dom: &mut Dom, a: &mut Animations, animator: InstanceId) {
    let Some(model) = dom.parent(animator).and_then(|holder| dom.parent(holder)) else {
        return;
    };
    let posed_before = a.posed.remove(&animator).unwrap_or_default();
    let playing: Vec<(&Track, &Arc<Clip>)> = (a.animators.get(&animator).into_iter().flatten())
        .filter_map(|t| a.tracks.get(t))
        .filter(|t| t.active)
        .filter_map(|t| Some((t, a.clip(t.clip)?)))
        .collect();
    let mut posed = Vec::new();
    let mut writes: Vec<(InstanceId, CFrame)> = Vec::new();
    if !playing.is_empty() {
        for joint in dom.descendants(model) {
            if dom.class_name(joint) != "Motor6D" {
                continue;
            }
            let (Some(p0), Some(p1)) = (
                dom.ref_property(joint, "Part0"),
                dom.ref_property(joint, "Part1"),
            ) else {
                continue;
            };
            let (part0, part1) = (dom.name(p0), dom.name(p1));
            let contributions: Vec<blend::Contribution> = (playing.iter())
                .filter_map(|(track, clip)| {
                    let curve =
                        (clip.curves.iter()).find(|c| c.part0 == part0 && c.part1 == part1)?;
                    Some(blend::Contribution {
                        priority: track.priority(Some(clip)),
                        weight: track.weight_current(),
                        pose: curve.sample(track.time),
                    })
                })
                .collect();
            if contributions.is_empty() {
                continue;
            }
            posed.push(joint);
            writes.push((joint, blend::blend(contributions)));
        }
    }
    for joint in posed_before {
        if !posed.contains(&joint) && !dom.is_destroyed(joint) {
            writes.push((joint, CFrame::IDENTITY));
        }
    }
    for (joint, transform) in writes {
        if dom.cframe_property(joint, "Transform") != Some(transform) {
            rook_dom::ignore_stale(dom.set_property_by_name(
                joint,
                "Transform",
                Value::CFrame(transform),
            ));
        }
    }
    if !posed.is_empty() {
        a.posed.insert(animator, posed);
    }
}
