//! How a Pose eases toward the next one of its joint: `PoseEasingStyle`
//! and `PoseEasingDirection` (docs/behavior/characters/animation.md#easing).

use serde::{Deserialize, Serialize};

/// `Enum.PoseEasingStyle`, by item name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Style {
    #[default]
    Linear,
    /// Holds the pose until the next keyframe.
    Constant,
    Elastic,
    /// The legacy cubic, whose In and Out are each other's.
    Cubic,
    Bounce,
    CubicV2,
}

/// `Enum.PoseEasingDirection`, by item name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Direction {
    #[default]
    In,
    Out,
    InOut,
}

impl Style {
    pub(crate) fn from_item(item: Option<&str>) -> Self {
        match item {
            Some("Constant") => Self::Constant,
            Some("Elastic") => Self::Elastic,
            Some("Cubic") => Self::Cubic,
            Some("Bounce") => Self::Bounce,
            Some("CubicV2") => Self::CubicV2,
            _ => Self::Linear,
        }
    }
}

impl Direction {
    pub(crate) fn from_item(item: Option<&str>) -> Self {
        match item {
            Some("Out") => Self::Out,
            Some("InOut") => Self::InOut,
            _ => Self::In,
        }
    }
}

/// How far between two poses, 0 to 1, `alpha` of the way through their
/// segment is drawn. Elastic overshoots, so it can leave 0 to 1.
pub(crate) fn ease(style: Style, direction: Direction, alpha: f64) -> f64 {
    let t = alpha.clamp(0.0, 1.0);
    match style {
        Style::Linear => t,
        Style::Constant => 0.0,
        // Inference: CubicV2 was added because the animation editor's
        // Cubic eased the other way round from TweenService's; CubicV2
        // eases as TweenService's Cubic does, the legacy Cubic swaps In
        // and Out.
        Style::CubicV2 => directed(direction, t, cubic_in),
        Style::Cubic => directed(swapped(direction), t, cubic_in),
        // Inference: as TweenService's styles of the same names.
        Style::Elastic => directed(direction, t, elastic_in),
        Style::Bounce => directed(direction, t, bounce_in),
    }
}

fn swapped(direction: Direction) -> Direction {
    match direction {
        Direction::In => Direction::Out,
        Direction::Out => Direction::In,
        Direction::InOut => Direction::InOut,
    }
}

/// An In curve turned the way `direction` says: Out mirrors it, InOut
/// runs it over the first half and its Out over the second.
fn directed(direction: Direction, t: f64, ease_in: fn(f64) -> f64) -> f64 {
    match direction {
        Direction::In => ease_in(t),
        Direction::Out => 1.0 - ease_in(1.0 - t),
        Direction::InOut if t < 0.5 => ease_in(2.0 * t) / 2.0,
        Direction::InOut => 1.0 - ease_in(2.0 - 2.0 * t) / 2.0,
    }
}

fn cubic_in(t: f64) -> f64 {
    t * t * t
}

/// TweenService's elastic: a period of 0.3 of the segment.
fn elastic_in(t: f64) -> f64 {
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let period = 0.3;
    let shift = period / 4.0;
    let u = t - 1.0;
    -(2f64.powf(10.0 * u)) * ((u - shift) * std::f64::consts::TAU / period).sin()
}

fn bounce_in(t: f64) -> f64 {
    1.0 - bounce_out(1.0 - t)
}

/// Robert Penner's bounce, which TweenService's follows.
fn bounce_out(t: f64) -> f64 {
    const N: f64 = 7.5625;
    const D: f64 = 2.75;
    if t < 1.0 / D {
        N * t * t
    } else if t < 2.0 / D {
        let t = t - 1.5 / D;
        N * t * t + 0.75
    } else if t < 2.5 / D {
        let t = t - 2.25 / D;
        N * t * t + 0.9375
    } else {
        let t = t - 2.625 / D;
        N * t * t + 0.984375
    }
}
