//! Animation members: Animators loading AnimationTracks, tracks playing,
//! and the methods that build KeyframeSequences. The playback itself is
//! `crate::animation`; behaviour is in docs/behavior/characters/animation.md.

use crate::api::methods::{RawMethod, first};

mod keyframes;
mod loading;
mod tracks;

pub(crate) use tracks::fire_events;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[loading::native, tracks::native, keyframes::native],
        owner,
        name,
    )
}
