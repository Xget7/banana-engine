//! An Animator's step: its tracks move on, then the joints of its rig
//! that they pose get their `Transform`.

use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::track::Event;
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
        a.forget(animator);
        return events;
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
            .filter(|t| !dom.is_destroyed(**t))
            .filter_map(|t| {
                let track = a.tracks.get(t)?;
                if !track.active {
                    return None;
                }
                let clip = a.clip(track.clip)?;
                let curve = (clip.curves.iter()).find(|c| {
                    track.matches_part(&c.part0, part0, part0_name)
                        && track.matches_part(&c.part1, part1, part1_name)
                })?;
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

#[derive(Debug, Default)]
pub(crate) struct Posed {
    tracked: Vec<InstanceId>,
    solved: Vec<InstanceId>,
}

/// Write the `Transform` of each joint of `animator`'s rig that a track
/// poses; ones posed last step and not now go back to rest.
fn pose(dom: &mut Dom, a: &mut Animations, animator: InstanceId, dt: f64) {
    let Some(model) = dom.parent(animator).and_then(|holder| dom.parent(holder)) else {
        return;
    };
    let posed_before = a.posed.remove(&animator).unwrap_or_default();
    let mut posed = Posed::default();
    let mut writes: Vec<(InstanceId, CFrame)> = Vec::new();
    let has_active = a.animators.get(&animator).is_some_and(|tracks| {
        tracks.iter().any(|t| {
            !dom.is_destroyed(*t)
                && a.tracks
                    .get(t)
                    .is_some_and(|track| track.active && a.clip(track.clip).is_some())
        })
    });
    if has_active {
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
            posed.tracked.push(joint);
            writes.push((joint, transform));
        }
    }
    let resting = (posed_before.tracked.iter())
        .filter(|joint| !posed.tracked.contains(joint))
        .map(|&joint| (joint, CFrame::IDENTITY));
    let animated = || resting.chain(writes.iter().copied()).collect();
    for (joint, transform) in ik::solve(dom, a, animator, dt, animated) {
        posed.solved.push(joint);
        writes.push((joint, transform));
    }
    for joint in posed_before.tracked.into_iter().chain(posed_before.solved) {
        if !posed.tracked.contains(&joint)
            && !posed.solved.contains(&joint)
            && !dom.is_destroyed(joint)
        {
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
    if !(posed.tracked.is_empty() && posed.solved.is_empty()) {
        a.posed.insert(animator, posed);
    }
}
