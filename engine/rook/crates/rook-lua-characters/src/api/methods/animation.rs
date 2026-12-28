//! Animation members: Animators loading AnimationTracks, tracks playing,
//! and the methods that build KeyframeSequences. The playback itself is
//! `crate::animation`; behaviour is in docs/behavior/characters/animation.md.

use crate::api::methods::{RawMethod, first};

mod animator;
pub(crate) mod composite_value_curve;
mod euler_rotation_curve;
pub(crate) mod float_curve;
mod keyframes;
mod loading;
pub(crate) mod marker_curve;
pub(crate) mod node_definition;
pub(crate) mod player;
pub(crate) mod replication;
pub(crate) mod rotation_curve;
mod tracks;
pub(crate) mod value_curve;
mod vector3_curve;

pub(crate) use tracks::fire_events;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            loading::native,
            animator::native,
            node_definition::native,
            player::native,
            tracks::native,
            keyframes::native,
            float_curve::native,
            marker_curve::native,
            rotation_curve::native,
            euler_rotation_curve::native,
            value_curve::native,
            composite_value_curve::native,
            vector3_curve::native,
        ],
        owner,
        name,
    )
}

/// Emotes use the same clip queue, track and AnimationPlayed signals as
/// a script loading and playing the animation itself.
pub(super) fn play_on(
    lua: &mlua::Lua,
    holder: rook_dom::InstanceId,
    animation: rook_dom::InstanceId,
) -> crate::runtime::ctx::ApiResult<bool> {
    let animator = loading::holder_animator(lua, holder)?;
    let track = loading::load_track(lua, animator, animation)?;
    tracks::start(lua, track, crate::animation::track::DEFAULT_FADE, 1.0, 1.0)
}
