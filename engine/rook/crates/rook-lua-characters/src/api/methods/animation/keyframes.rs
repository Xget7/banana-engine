//! Building KeyframeSequences: each `Add` method parents its argument
//! under the receiver, each `Remove` unparents it, and each `Get` lists the
//! children of that class (creator-docs KeyframeSequence, Keyframe, Pose).

use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, ret_instances};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::removal::set_parent;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("KeyframeSequence", "AddKeyframe") => |l, t, a| add(l, t, a, "Keyframe"),
        ("KeyframeSequence", "RemoveKeyframe") => |l, t, a| remove(l, t, a, "Keyframe"),
        ("KeyframeSequence", "GetKeyframes") => |l, t, _| list(l, t, "Keyframe"),
        ("Keyframe", "AddPose") => |l, t, a| add(l, t, a, "Pose"),
        ("Keyframe", "RemovePose") => |l, t, a| remove(l, t, a, "Pose"),
        ("Keyframe", "GetPoses") => |l, t, _| list(l, t, "Pose"),
        ("Keyframe", "AddMarker") => |l, t, a| add(l, t, a, "KeyframeMarker"),
        ("Keyframe", "RemoveMarker") => |l, t, a| remove(l, t, a, "KeyframeMarker"),
        ("Keyframe", "GetMarkers") => |l, t, _| list(l, t, "KeyframeMarker"),
        ("Pose", "AddSubPose") => |l, t, a| add(l, t, a, "Pose"),
        ("Pose", "RemoveSubPose") => |l, t, a| remove(l, t, a, "Pose"),
        ("Pose", "GetSubPoses") => |l, t, _| list(l, t, "Pose"),
        _ => return None,
    })
}

/// The argument, which must be a `class` (Inference: other classes are
/// refused with the cast error, as for a nil).
fn child(lua: &Lua, a: &Args, class: &str) -> ApiResult<Option<InstanceId>> {
    match a.object(0)? {
        Some(id) if !with_world(lua, |w| w.dom.is_a(id, class)) => {
            Err(ScriptError("Unable to cast value to Object".into()))
        }
        id => Ok(id),
    }
}

fn add(lua: &Lua, this: InstanceId, a: &Args, class: &str) -> ApiResult<Outcome> {
    if let Some(child) = child(lua, a, class)? {
        set_parent(lua, child, Some(this)).map_err(ScriptError::from)?;
    }
    Outcome::ret(lua, ())
}

/// Unparent the argument if it is the receiver's child; otherwise nothing
/// happens (Inference).
fn remove(lua: &Lua, this: InstanceId, a: &Args, class: &str) -> ApiResult<Outcome> {
    if let Some(child) = child(lua, a, class)?
        && with_world(lua, |w| w.dom.parent(child)) == Some(this)
    {
        set_parent(lua, child, None).map_err(ScriptError::from)?;
    }
    Outcome::ret(lua, ())
}

fn list(lua: &Lua, this: InstanceId, class: &str) -> ApiResult<Outcome> {
    let children = with_world(lua, |w| {
        (w.dom.children(this).iter().copied())
            .filter(|&c| w.dom.is_a(c, class))
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &children)
}
