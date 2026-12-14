//! One joint's `Transform` from every track that poses it
//! (docs/behavior/characters/animation.md#blending).
//!
//! Confirmed (creator-docs AnimationTrack.Priority): tracks are taken per
//! joint from the highest priority down while their weights add up to
//! less than 1; tracks of one priority blend in proportion to their
//! weights, normalized when those pass 1. What the weights leave goes to
//! the joint's rest pose, the identity (Inference).

use glam::{Quat, Vec3};
use rook_types::CFrame;

use super::CORE;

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
    pub(crate) pose: CFrame,
}

/// The joint's `Transform`. Approximation: rotations are averaged by
/// weight as normalized quaternions (each turned to the first's
/// hemisphere) and positions by weight; Roblox's exact blend isn't known.
pub(crate) fn blend(mut contributions: Vec<Contribution>) -> CFrame {
    contributions.retain(|c| c.weight > 0.0);
    contributions.sort_by_key(|c| std::cmp::Reverse(rank(c.priority)));
    let mut left = 1.0f64;
    let mut parts: Vec<(f64, CFrame)> = Vec::new();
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
    if left > 0.0 {
        parts.push((left, CFrame::IDENTITY));
    }
    average(&parts)
}

fn average(parts: &[(f64, CFrame)]) -> CFrame {
    let first = Quat::from_mat3(&parts[0].1.rotation).normalize();
    let mut rotation = glam::Vec4::ZERO;
    let mut position = Vec3::ZERO;
    for &(weight, pose) in parts {
        let w = weight as f32;
        let mut q = Quat::from_mat3(&pose.rotation).normalize();
        if q.dot(first) < 0.0 {
            q = -q;
        }
        rotation += glam::Vec4::from(q) * w;
        position += pose.position * w;
    }
    let q = Quat::from_vec4(rotation);
    let q = if q.length_squared() > 0.0 {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    CFrame {
        position,
        rotation: glam::Mat3::from_quat(q),
    }
}
