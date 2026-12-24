//! An Animator's step: its tracks move on, then the joints of its rig
//! that they pose get their `Transform`.

use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::track::{Event, Track};
use super::{Animations, blend};
use crate::api::methods::characters::ik;

/// Step every Animator with a track or an IKControl `dt` seconds: tracks
/// move on, then each rig's joints are posed. Returns the events to fire,
/// track by track in load order.
pub(crate) fn step(dom: &mut Dom, a: &mut Animations, dt: f64) -> Vec<(InstanceId, Event)> {
    let mut events = Vec::new();
    let mut animators: Vec<InstanceId> = a.animators.keys().copied().collect();
    for animator in ik::animators(dom) {
        if !animators.contains(&animator) {
            animators.push(animator);
        }
    }
    for animator in animators {
        events.extend(step_animator(dom, a, animator, dt));
    }
    events
}

/// Step one Animator, as `Animator:StepAnimations` and the frame step do.
pub(crate) fn step_animator(
    dom: &mut Dom,
    a: &mut Animations,
    animator: InstanceId,
    dt: f64,
) -> Vec<(InstanceId, Event)> {
    let mut events = Vec::new();
    if dom.is_destroyed(animator) {
        return events;
    }
    let tracks = a.animators.get(&animator).cloned().unwrap_or_default();
    for t in tracks {
        // A destroyed track plays on until it stops.
        if dom.is_destroyed(t) && !a.tracks.get(&t).is_some_and(Track::poses) {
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
    pose(dom, a, animator, dt);
    events
}

/// The blended pose a joint's active tracks put it in, sampled `advance`
/// seconds of each track's own time ahead (0 for now). A track that has not
/// moved since it began stays where it is. `None` when no active track poses
/// the joint.
pub(crate) fn joint_pose(
    dom: &Dom,
    a: &Animations,
    animator: InstanceId,
    part0: InstanceId,
    part1: InstanceId,
    advance: f64,
) -> Option<CFrame> {
    let (part0_name, part1_name) = (dom.name(part0), dom.name(part1));
    let contributions: Vec<blend::Contribution> =
        (a.animators.get(&animator).into_iter().flatten())
            .filter_map(|t| {
                let track = a.tracks.get(t)?;
                if !track.poses() {
                    return None;
                }
                let clip = a.clip(track.clip)?;
                let curve = (clip.curves.iter())
                    .find(|c| c.part0 == part0_name && c.part1 == part1_name)?;
                let ahead = if track.moved {
                    advance * track.speed
                } else {
                    0.0
                };
                Some(blend::Contribution {
                    priority: track.priority(Some(clip)),
                    weight: track.weight_current(),
                    pose: curve.sample(track.time + ahead),
                })
            })
            .collect();
    (!contributions.is_empty()).then(|| blend::blend(contributions))
}

/// Write the `Transform` of each joint of `animator`'s rig that a track
/// poses; the others keep theirs, but for one an IKControl let go of.
fn pose(dom: &mut Dom, a: &mut Animations, animator: InstanceId, dt: f64) {
    let Some(model) = dom.parent(animator).and_then(|holder| dom.parent(holder)) else {
        return;
    };
    let solved_before = a.solved.remove(&animator).unwrap_or_default();
    let mut solved = Vec::new();
    let mut writes: Vec<(InstanceId, CFrame)> = Vec::new();
    let has_pose = a.animators.get(&animator).is_some_and(|tracks| {
        tracks.iter().any(|t| {
            a.tracks
                .get(t)
                .is_some_and(|track| track.poses() && a.clip(track.clip).is_some())
        })
    });
    if has_pose {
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
            let Some(transform) = joint_pose(dom, a, animator, p0, p1, 0.0) else {
                continue;
            };
            writes.push((joint, transform));
        }
    }
    let animated = || writes.iter().copied().collect();
    for (joint, transform) in ik::solve(dom, a, animator, dt, animated) {
        solved.push(joint);
        writes.push((joint, transform));
    }
    for joint in solved_before {
        if !writes.iter().any(|(posed, _)| *posed == joint) && !dom.is_destroyed(joint) {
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
    if !solved.is_empty() {
        a.solved.insert(animator, solved);
    }
}
