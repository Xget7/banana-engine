use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

use crate::animation::clips::{self, SharedClip};
use crate::animation::replication::{TrackChange, TrackMessage};
use crate::characters_area::AT;
use crate::runtime::ctx::{ApiResult, with_world};

use super::{loading, tracks};

const TRACK_LIMIT: usize = 256;
const ID_LIMIT: usize = 256;

pub(crate) fn drives(dom: &Dom, player: InstanceId, animator: InstanceId) -> bool {
    dom.contains(animator)
        && dom.is_a(animator, "Animator")
        && dom
            .ref_property(player, "Character")
            .is_some_and(|character| dom.is_ancestor_of(character, animator))
}

pub(crate) fn apply(lua: &Lua, from: Option<InstanceId>, message: &TrackMessage) -> ApiResult<()> {
    if !message.is_valid() {
        return Ok(());
    }
    let key = (from, message.track);
    let local = with_world(lua, |w| {
        let a = &w.area[AT].animation;
        let &track = a.replicas.get(&key)?;
        let animator = a.tracks.get(&track)?.animator;
        from.is_none_or(|player| drives(&w.dom, player, animator))
            .then_some(track)
    });
    match message.change {
        TrackChange::Play {
            animator,
            ref animation,
            looped,
            priority,
            fade,
            weight,
            speed,
            time,
        } => {
            if !with_world(lua, |w| {
                w.dom.contains(animator)
                    && from.is_none_or(|player| drives(&w.dom, player, animator))
            }) {
                return Ok(());
            }
            let same = local.filter(|&track| {
                with_world(lua, |w| {
                    (w.area[AT].animation.tracks.get(&track)).is_some_and(|t| {
                        t.playing && t.animator == animator && t.animation_id == *animation
                    })
                })
            });
            let Some(track) = (match same {
                Some(track) => Some(track),
                None => load(lua, from, key, animator, animation)?,
            }) else {
                return Ok(());
            };
            with_world(lua, |w| {
                let frame = w.scheduler.frame();
                let a = &mut w.area[AT].animation;
                a.fetch_replica(track, frame);
                if let Some(t) = a.tracks.get_mut(&track) {
                    t.looped = looped;
                    t.priority = priority;
                }
            });
            tracks::start(lua, track, fade.into(), weight.into(), speed.into())?;
            if time > 0.0 {
                let change = TrackChange::Time(time);
                tracks::changed(lua, track, change, |t| t.time = time.into());
            }
        }
        TrackChange::Stop { fade } => {
            if let Some(track) = local {
                tracks::halt(lua, track, fade.into());
            }
        }
        ref change => {
            if let Some(track) = local {
                tracks::changed(lua, track, change.clone(), |t| match *change {
                    TrackChange::Speed(speed) => t.speed = speed.into(),
                    TrackChange::Weight { weight, fade } => {
                        t.adjust_weight(weight.into(), fade.into());
                    }
                    TrackChange::Time(time) => t.time = time.into(),
                    TrackChange::Looped(looped) => t.looped = Some(looped),
                    TrackChange::Priority(priority) => t.priority = Some(priority),
                    TrackChange::Play { .. } | TrackChange::Stop { .. } => {}
                });
            }
        }
    }
    Ok(())
}

pub(crate) fn receive_clip(
    lua: &Lua,
    from: Option<InstanceId>,
    clip: &SharedClip,
) -> ApiResult<()> {
    if let Some(stored) = with_world(lua, |w| clips::receive(w, from, clip)) {
        loading::hold_animation_clip(lua, &clip.id, stored)?;
    }
    Ok(())
}

pub(crate) fn release_clips(lua: &Lua, player: InstanceId) -> ApiResult<()> {
    let gone = with_world(lua, |w| clips::release(w, player));
    loading::drop_animation_clips(lua, &gone)
}

fn load(
    lua: &Lua,
    from: Option<InstanceId>,
    key: (Option<InstanceId>, InstanceId),
    animator: InstanceId,
    animation: &str,
) -> ApiResult<Option<InstanceId>> {
    if !with_world(lua, |w| admit(w, from, animation)) {
        return Ok(None);
    }
    let holder = with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let holder = w.dom.create_by_name("Animation")?;
        let content = Value::Content(rbx_types::Content::from_uri(animation));
        w.dom
            .set_property_by_name(holder, "AnimationContent", content)?;
        Ok(holder)
    })?;
    let playing = with_world(lua, |w| {
        let a = &mut w.area[AT].animation;
        let old = a.replicas.remove(&key)?;
        a.tracks.get(&old).is_some_and(|t| t.playing).then_some(old)
    });
    if let Some(old) = playing {
        tracks::halt(lua, old, 0.0);
        with_world(lua, |w| {
            w.area[AT].animation.forget(old);
            w.dom.destroy(old).ok();
        });
    }
    let track = loading::load_track(lua, animator, holder)?;
    with_world(lua, |w| {
        let a = &mut w.area[AT].animation;
        a.replicas.insert(key, track);
        a.replica_from.insert(track, from);
    });
    Ok(Some(track))
}

fn admit(w: &mut crate::runtime::world::World, from: Option<InstanceId>, animation: &str) -> bool {
    let a = &mut w.area[AT].animation;
    if let Some(player) = from {
        let ids = a.replica_ids.entry(player).or_default();
        if !ids.contains(animation) {
            if ids.len() >= ID_LIMIT {
                return false;
            }
            ids.insert(animation.to_owned());
        }
    }
    if a.replica_from.values().filter(|&&f| f == from).count() < TRACK_LIMIT {
        return true;
    }
    let done = a.replica_from.iter().find_map(|(&track, &held)| {
        let over = a
            .tracks
            .get(&track)
            .is_none_or(|t| w.dom.is_destroyed(t.animator) || (!t.playing && !t.poses()));
        (held == from && over).then_some(track)
    });
    if let Some(track) = done {
        a.forget(track);
        w.dom.destroy(track).ok();
    }
    done.is_some() || from.is_none()
}
