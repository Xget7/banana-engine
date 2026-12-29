use rook_dom::{Dom, InstanceId};

use super::Animations;
use super::track::Track;

const LOG_LIMIT: usize = 4096;
const LONGEST_ID: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub enum TrackChange {
    Play {
        animator: InstanceId,
        animation: String,
        looped: Option<bool>,
        priority: Option<u32>,
        fade: f32,
        weight: f32,
        speed: f32,
        time: f32,
    },
    Stop {
        fade: f32,
    },
    Speed(f32),
    Weight {
        weight: f32,
        fade: f32,
    },
    Time(f32),
    Looped(bool),
    Priority(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMessage {
    pub track: InstanceId,
    pub change: TrackChange,
}

impl TrackMessage {
    pub fn is_valid(&self) -> bool {
        let fade = |v: f32| (0.0..=60.0).contains(&v);
        let weight = |v: f32| (0.0..=1000.0).contains(&v);
        let speed = |v: f32| (-1000.0..=1000.0).contains(&v);
        let time = |v: f32| (0.0..=86_400.0).contains(&v);
        let priority = |v: u32| v <= 5 || v == super::CORE;
        match &self.change {
            TrackChange::Play {
                animation,
                priority: set,
                fade: f,
                weight: w,
                speed: s,
                time: t,
                ..
            } => {
                !animation.is_empty()
                    && animation.len() <= LONGEST_ID
                    && set.is_none_or(priority)
                    && fade(*f)
                    && weight(*w)
                    && speed(*s)
                    && time(*t)
            }
            TrackChange::Stop { fade: f } => fade(*f),
            TrackChange::Speed(s) => speed(*s),
            TrackChange::Weight { weight: w, fade: f } => weight(*w) && fade(*f),
            TrackChange::Time(t) => time(*t),
            TrackChange::Looped(_) => true,
            TrackChange::Priority(p) => priority(*p),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackChanged {
    pub animator: InstanceId,
    pub from: Option<Option<InstanceId>>,
    pub message: TrackMessage,
}

pub(crate) fn reaches_clients(dom: &Dom, animator: InstanceId) -> bool {
    let mut top = None;
    for ancestor in dom.ancestors(animator) {
        if ancestor == dom.root() {
            return top.is_some_and(|service| {
                !matches!(
                    dom.class_name(service),
                    "ServerStorage" | "ServerScriptService"
                )
            });
        }
        top = Some(ancestor);
    }
    false
}

impl Animations {
    pub(crate) fn record(&mut self, track: InstanceId, change: TrackChange) {
        let Some(animator) = self.tracks.get(&track).map(|t| t.animator) else {
            return;
        };
        if self.log.len() >= LOG_LIMIT {
            self.log.remove(0);
        }
        self.log.push(TrackChanged {
            animator,
            from: self.replica_from.get(&track).copied(),
            message: TrackMessage { track, change },
        });
    }

    pub(crate) fn playing_replica(
        &self,
        from: Option<InstanceId>,
        animator: InstanceId,
        animation: &str,
    ) -> Option<InstanceId> {
        self.animators.get(&animator)?.iter().copied().find(|id| {
            self.replica_from.get(id) == Some(&from)
                && (self.tracks.get(id)).is_some_and(|t| t.playing && t.animation_id == animation)
        })
    }

    pub(crate) fn play_of(&self, track: InstanceId, time: f32) -> Option<TrackChange> {
        let t: &Track = self.tracks.get(&track)?;
        Some(TrackChange::Play {
            animator: t.animator,
            animation: t.animation_id.clone(),
            looped: t.looped,
            priority: t.priority,
            fade: t.play_fade() as f32,
            weight: t.weight_target() as f32,
            speed: t.speed as f32,
            time,
        })
    }

    pub(crate) fn playing_tracks(&self, dom: &Dom) -> Vec<TrackChanged> {
        let mut animators: Vec<InstanceId> = self.animators.keys().copied().collect();
        animators.sort_unstable();
        animators.retain(|&animator| !dom.is_destroyed(animator));
        (animators.iter())
            .flat_map(|animator| self.animators.get(animator).into_iter().flatten())
            .filter_map(|&track| {
                let t = self.tracks.get(&track).filter(|t| t.playing && t.sent)?;
                Some(TrackChanged {
                    animator: t.animator,
                    from: self.replica_from.get(&track).copied(),
                    message: TrackMessage {
                        track,
                        change: self.play_of(track, 0.0)?,
                    },
                })
            })
            .collect()
    }
}
