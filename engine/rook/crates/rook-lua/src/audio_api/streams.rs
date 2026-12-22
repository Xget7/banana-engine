use std::collections::VecDeque;

use rook_audio::effects::Frame;
use rook_audio::graph::{Channel, Side};
use rook_dom::{Dom, InstanceId};
use rustc_hash::FxHashMap;

#[derive(Debug, Default)]
pub struct Streams {
    kept: FxHashMap<InstanceId, VecDeque<Frame>>,
}

impl Streams {
    pub fn hear(&mut self, dom: &Dom, reader: InstanceId, block: &[Frame]) {
        let window = window(dom, reader);
        let kept = self.kept.entry(reader).or_default();
        kept.extend(block);
        kept.drain(..kept.len().saturating_sub(window));
    }

    pub fn play(&mut self, writer: InstanceId, block: &mut [Frame]) {
        block.fill([0.0; 2]);
        if let Some(kept) = self.kept.get_mut(&writer) {
            let frames = kept.len().min(block.len());
            for (to, from) in block.iter_mut().zip(kept.drain(..frames)) {
                *to = from;
            }
        }
    }

    pub(crate) fn space(&self, dom: &Dom, writer: InstanceId) -> usize {
        let kept = self.kept.get(&writer).map_or(0, VecDeque::len);
        window(dom, writer).saturating_sub(kept)
    }

    pub(crate) fn write(&mut self, writer: InstanceId, frames: impl IntoIterator<Item = Frame>) {
        self.kept.entry(writer).or_default().extend(frames);
    }

    pub(crate) fn peek(&self, reader: InstanceId, frames: usize) -> Vec<Frame> {
        self.kept
            .get(&reader)
            .map(|kept| kept.iter().take(frames).copied().collect())
            .unwrap_or_default()
    }

    pub(crate) fn read(&mut self, reader: InstanceId, frames: usize) -> Vec<Frame> {
        let Some(kept) = self.kept.get_mut(&reader) else {
            return Vec::new();
        };
        kept.drain(..frames.min(kept.len())).collect()
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.kept.remove(&id);
    }
}

fn window(dom: &Dom, id: InstanceId) -> usize {
    match dom.enum_item_property(id, "WindowSize") {
        Some("Small") => 256,
        Some("Large") => 4096,
        _ => 1024,
    }
}

pub(crate) fn channels(layout: &str) -> &'static [Channel] {
    use Channel::*;
    match layout {
        "Mono" => &[Center],
        "Quad" => &[Left, Right, BackLeft, BackRight],
        "Surround_5" => &[Left, Right, Center, BackLeft, BackRight],
        "Surround_5_1" => &[Left, Right, Center, BackLeft, BackRight, Sub],
        "Surround_7_1" => &[
            Left,
            Right,
            Center,
            SurroundLeft,
            SurroundRight,
            BackLeft,
            BackRight,
            Sub,
        ],
        "Surround_7_1_4" => &[
            Left,
            Right,
            Center,
            SurroundLeft,
            SurroundRight,
            BackLeft,
            BackRight,
            Sub,
            TopLeft,
            TopRight,
            TopBackLeft,
            TopBackRight,
        ],
        _ => &[Left, Right],
    }
}

pub(crate) fn split(frame: Frame, channel: Channel, layout: &[Channel]) -> f32 {
    match channel {
        Channel::Left => frame[0],
        Channel::Right => frame[1],
        Channel::Center if layout.len() == 1 => (frame[0] + frame[1]) * 0.5,
        _ => 0.0,
    }
}

pub(crate) fn join(samples: impl IntoIterator<Item = (Channel, f32)>) -> Frame {
    let mut frame = [0.0; 2];
    for (channel, sample) in samples {
        match channel.side() {
            Side::Left => frame[0] += sample,
            Side::Right => frame[1] += sample,
            Side::Both => {
                frame[0] += sample;
                frame[1] += sample;
            }
        }
    }
    frame
}
