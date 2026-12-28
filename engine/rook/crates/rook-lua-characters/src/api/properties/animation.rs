//! AnimationTrack's properties, which read and steer the track's playback
//! (`crate::animation::track`) rather than stored values.

use crate::animation::replication::TrackChange;
use crate::characters_area::AT;
use rook_dom::{DomError, InstanceId};
use rook_types::Value;

use crate::runtime::world::World;

pub(crate) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let a = &w.area[AT].animation;
    let track = a.tracks.get(&id)?;
    let frame = w.scheduler.frame();
    let clip = a.traits_clip(id, frame, w.is_client).map(|c| &**c);
    Some(match name {
        "Animation" => Value::Ref(Some(track.animation.to_ref())),
        "IsPlaying" => Value::Bool(track.playing),
        "Length" => {
            let arrived = a.arrived_clip(id, frame, w.is_client);
            Value::Float32(arrived.map_or(0.0, |c| c.length) as f32)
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

pub(crate) fn set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    let a = &mut w.area[AT].animation;
    let clip = a.track_clip(id).cloned();
    let track = a.tracks.get_mut(&id)?;
    let change = match (name, value) {
        ("Looped", Value::Bool(b)) => {
            track.looped = Some(*b);
            TrackChange::Looped(*b)
        }
        ("Priority", Value::Enum(p)) => {
            track.priority = Some(*p);
            TrackChange::Priority(*p)
        }
        ("TimePosition", v) => {
            if clip.as_deref().is_none_or(|c| c.length <= 0.0) {
                track.time = v.as_number()?.max(0.0);
            } else {
                track.seek(v.as_number()?, clip.as_deref());
            }
            TrackChange::Time(track.time as f32)
        }
        _ => return None,
    };
    a.record(id, change);
    Some(Ok(()))
}
