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
    let animators: Vec<InstanceId> = a.animators.keys().copied().collect();
    for animator in animators {
        events.extend(advance(dom, a, animator, dt));
        let posed = pose(dom, a, animator);
        write(dom, posed);
    }
    events
}

pub(crate) fn solve_controls(dom: &mut Dom, a: &mut Animations, dt: f64) {
    for animator in ik::animators(dom, a) {
        solve_animator(dom, a, animator, dt);
    }
}

/// Step one Animator, as `Animator:StepAnimations` does.
pub(crate) fn step_animator(
    dom: &mut Dom,
    a: &mut Animations,
    animator: InstanceId,
    dt: f64,
) -> Vec<(InstanceId, Event)> {
    let events = advance(dom, a, animator, dt);
    let posed = pose(dom, a, animator);
    write(dom, posed);
    solve_animator(dom, a, animator, dt);
    events
}

fn solve_animator(dom: &mut Dom, a: &mut Animations, animator: InstanceId, dt: f64) {
    let posed = pose(dom, a, animator);
    let animated = || posed.into_iter().collect();
    let solved = ik::solve(dom, a, animator, dt, animated);
    write(dom, solved);
}

fn advance(
    dom: &Dom,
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

fn pose(dom: &Dom, a: &Animations, animator: InstanceId) -> Vec<(InstanceId, CFrame)> {
    let Some(model) = dom.parent(animator).and_then(|holder| dom.parent(holder)) else {
        return Vec::new();
    };
    let mut writes: Vec<(InstanceId, CFrame)> = Vec::new();
    let has_pose = a.animators.get(&animator).is_some_and(|tracks| {
        tracks.iter().any(|t| {
            a.tracks
                .get(t)
                .is_some_and(|track| track.poses() && a.clip(track.clip).is_some())
        })
    });
    let weighted = a.animators.get(&animator).is_some_and(|tracks| {
        tracks.iter().any(|t| {
            a.tracks.get(t).is_some_and(|track| {
                track.poses() && track.weight_current() > 0.0 && a.clip(track.clip).is_some()
            })
        })
    });
    if has_pose {
        for joint in dom.descendants(model) {
            if !matches!(dom.class_name(joint), "Motor6D" | "AnimationConstraint") {
                continue;
            }
            let [Some(p0), Some(p1)] = rook_physics::joints::endpoints(dom, joint) else {
                continue;
            };
            let posed = joint_pose(dom, a, animator, p0, p1, 0.0);
            if let Some(transform) = posed.or(weighted.then_some(CFrame::IDENTITY)) {
                writes.push((joint, transform));
            }
        }
    }
    writes
}

fn write(dom: &mut Dom, writes: Vec<(InstanceId, CFrame)>) {
    for (joint, transform) in writes {
        if dom.cframe_property(joint, "Transform") != Some(transform) {
            rook_dom::ignore_stale(dom.set_property_by_name(
                joint,
                "Transform",
                Value::CFrame(transform),
            ));
        }
    }
}
