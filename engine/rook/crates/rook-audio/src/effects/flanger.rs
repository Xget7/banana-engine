//! AudioFlanger: overlays a copy of the sound delayed by a swept amount,
//! up to `Depth` times 10 ms at `Rate` Hz, adding `Mix` of it to the dry
//! signal (creator-docs). The sweep and mix are an approximation; Studio's
//! waveform and exact delay range aren't measured.

use super::Frame;
use super::line::Line;

const MAX_SECONDS: f32 = 0.010;

#[derive(Debug, Clone)]
pub(super) struct Flanger {
    rate: f32,
    depth: f32,
    mix: f32,
    speed: f32,
    phase: f32,
    line: Line,
}

impl Flanger {
    pub(super) fn new(rate: f32, depth: f32, mix: f32, speed: f32) -> Self {
        let mut f = Self {
            rate,
            depth: 0.0,
            mix: 0.0,
            speed: 0.0,
            phase: 0.0,
            line: Line::new((rate * MAX_SECONDS) as usize + 3),
        };
        f.set(depth, mix, speed);
        f
    }

    pub(super) fn set(&mut self, depth: f32, mix: f32, speed: f32) {
        self.depth = depth.clamp(0.01, 1.0);
        self.mix = mix.clamp(0.0, 1.0);
        self.speed = speed.clamp(0.0, 20.0);
    }

    pub(super) fn latency(&self) -> usize {
        self.line.len()
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        let swing = MAX_SECONDS * self.rate * self.depth;
        let step = self.speed / self.rate;
        for frame in frames {
            self.line.push(*frame);
            let lfo = 0.5 + 0.5 * (std::f32::consts::TAU * self.phase).sin();
            let delay = 1.0 + swing * lfo;
            for (c, s) in frame.iter_mut().enumerate() {
                let wet = self.line.read(delay, c);
                *s += wet * self.mix;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_a_swept_delayed_copy() {
        let mut f = Flanger::new(1000.0, 0.5, 0.5, 5.0);
        let input: Vec<Frame> = vec![[1.0, 1.0]; 256];
        let mut frames = input.clone();
        f.process(&mut frames);
        // Once the delay line fills, Mix 0.5 is the dry signal plus half the
        // delayed copy.
        assert!((frames[100][0] - 1.5).abs() < 1e-6, "{:?}", frames[100]);
        assert!(frames.iter().all(|frame| frame[0] == frame[1]));
        let mut dry = Flanger::new(1000.0, 0.5, 0.0, 5.0);
        let mut frames = input;
        dry.process(&mut frames);
        assert!(frames.iter().all(|frame| frame[0] == 1.0));
    }
}
