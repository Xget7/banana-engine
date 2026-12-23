//! AnimationTrack's properties, which read and steer the track's playback
//! (`crate::animation::track`) rather than stored values.

use rook_dom::{DomError, InstanceId};
use rook_types::Value;

use crate::runtime::world::World;

pub(super) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let a = &w.animation;
    let track = a.tracks.get(&id)?;
    let clip = a.track_clip(id).map(|c| &**c);
    Some(match name {
        "Animation" => Value::Ref(Some(track.animation.to_ref())),
        "IsPlaying" => Value::Bool(track.playing),
        "Length" => {
            let registered = track.clip.and_then(|key| a.registered_at.get(&key));
            let ready = clip.filter(|_| match registered {
                Some(&at) => at != w.scheduler.frame() || (w.is_client && track.playing),
                None => track.stepped || w.is_client,
            });
            Value::Float32(ready.map_or(0.0, |c| c.length) as f32)
        }
        "Looped" => Value::Bool(track.looped(clip)),
        "Priority" => Value::Enum(track.priority(clip)),
        "Speed" => Value::Float32(track.speed as f32),
        "TimePosition" => Value::Float32(track.time as f32),
        "WeightCurrent" => Value::Float32(track.weight_current() as f32),
        "WeightTarget" => Value::Float32(track.weight_target() as f32),
        _ => return None,
    })
}

pub(super) fn set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    let a = &mut w.animation;
    let clip = a.track_clip(id).cloned();
    let track = a.tracks.get_mut(&id)?;
    match (name, value) {
        ("Looped", Value::Bool(b)) => track.looped = Some(*b),
        ("Priority", Value::Enum(p)) => track.priority = Some(*p),
        ("TimePosition", v) => track.seek(v.as_number()?, clip.as_deref()),
        _ => return None,
    }
    Some(Ok(()))
}
