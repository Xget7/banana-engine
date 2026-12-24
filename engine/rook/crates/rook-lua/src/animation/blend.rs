//! One joint's `Transform` from every track that poses it
//! (docs/behavior/characters/animation.md#blending).
//!
//! Confirmed (creator-docs AnimationTrack.Priority): tracks are taken per
//! joint from the highest priority down while their weights add up to
//! less than 1; tracks of one priority blend in proportion to their
//! weights, normalized when those pass 1. What the weights leave goes to
//! the joint's rest pose, the identity (Inference).

use glam::{Mat3, Quat, Vec3};
use rook_types::{CFrame, unit_turn};

use super::CORE;
use super::clip::Turned;

/// Where a priority ranks, higher first: Core is the lowest
/// (creator-docs AnimationPriority), the rest rank by value.
fn rank(priority: u32) -> i64 {
    if priority == CORE {
        -1
    } else {
        i64::from(priority)
    }
}

/// One track's say over a joint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Contribution {
    pub(crate) priority: u32,
    pub(crate) weight: f64,
    pub(crate) pose: Turned,
}

/// The joint's `Transform`. Approximation: rotations are averaged by
/// weight as normalized quaternions (each turned to the first's
/// hemisphere) and positions by weight; Roblox's exact blend isn't known.
pub(crate) fn blend(mut contributions: Vec<Contribution>) -> CFrame {
    contributions.retain(|c| c.weight > 0.0);
    contributions.sort_by_key(|c| std::cmp::Reverse(rank(c.priority)));
    let mut left = 1.0f64;
    let mut parts: Vec<(f64, Turned)> = Vec::new();
    let mut i = 0;
    while i < contributions.len() && left > 0.0 {
        let level = rank(contributions[i].priority);
        let end = (i..contributions.len())
            .find(|&j| rank(contributions[j].priority) != level)
            .unwrap_or(contributions.len());
        let total: f64 = contributions[i..end].iter().map(|c| c.weight).sum();
        let scale = if total > left { left / total } else { 1.0 };
        for c in &contributions[i..end] {
            parts.push((c.weight * scale, c.pose));
        }
        left -= total * scale;
        i = end;
    }
    if parts.is_empty() {
        return CFrame::IDENTITY;
    }
    average(&parts, left.max(0.0))
}

/// The tracks' rotations averaged among themselves, then turned from rest
/// by their total weight, `1 - left`.
fn average(parts: &[(f64, Turned)], left: f64) -> CFrame {
    let first = parts[0].1.rotation;
    let mut rotation = Quat::from_xyzw(0.0, 0.0, 0.0, 0.0);
    let mut position = Vec3::ZERO;
    for &(weight, pose) in parts {
        let w = weight as f32;
        let side = if pose.rotation.dot(first) < 0.0 {
            -w
        } else {
            w
        };
        rotation += pose.rotation * side;
        position += pose.position * w;
    }
    let turn = if rotation.length_squared() > 0.0 {
        let tracks = unit_turn(rotation);
        if left > 0.0 {
            let tracks = if tracks.w < 0.0 { -tracks } else { tracks };
            unit_turn(Quat::IDENTITY * left as f32 + tracks * (1.0 - left) as f32)
        } else {
            tracks
        }
    } else {
        Quat::IDENTITY
    };
    CFrame {
        position,
        rotation: Mat3::from_quat(turn),
    }
}
