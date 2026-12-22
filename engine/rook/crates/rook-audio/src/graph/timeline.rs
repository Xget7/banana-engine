use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::SAMPLE_RATE;
use crate::effects::Frame;

const KEPT: usize = SAMPLE_RATE as usize / 4;

#[derive(Debug, Default)]
pub struct Timeline(Mutex<Played>);

#[derive(Debug, Default)]
struct Played {
    frames: VecDeque<Frame>,
    end: u64,
}

#[derive(Debug, Default)]
pub(super) struct Playhead(Option<f64>);

impl Timeline {
    pub fn push(&self, block: &[Frame]) {
        let mut played = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        played.frames.extend(block);
        let extra = played.frames.len().saturating_sub(KEPT);
        played.frames.drain(..extra);
        played.end += block.len() as u64;
    }

    pub(super) fn play(&self, head: &mut Playhead, out: &mut [Frame], rate: u32) {
        let played = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let step = f64::from(SAMPLE_RATE) / f64::from(rate);
        let end = played.end as f64;
        let start = end - played.frames.len() as f64;
        let behind = (end - step * out.len() as f64).max(start);
        let mut at = head.0.filter(|&at| at >= start).unwrap_or(behind);
        for frame in out {
            if at >= end {
                break;
            }
            let index = (at - start) as usize;
            let from = played.frames[index];
            let to = played.frames.get(index + 1).copied().unwrap_or(from);
            let part = at.fract() as f32;
            *frame = [0, 1].map(|side| from[side] + (to[side] - from[side]) * part);
            at += step;
        }
        head.0 = Some(at);
    }
}
