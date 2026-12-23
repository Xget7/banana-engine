use super::Frame;
use crate::fft::fft;
use std::f32::consts::{PI, TAU};

const SIZE: usize = 1024;
const OVERLAP: usize = 4;
const HOP: usize = SIZE / OVERLAP;
const HALF: usize = SIZE / 2;

#[derive(Debug, Clone)]
struct Channel {
    input: Vec<f32>,
    output: Vec<f32>,
    heard: Vec<f32>,
    synthesized: Vec<f32>,
}

impl Channel {
    fn new() -> Self {
        Self {
            input: vec![0.0; SIZE],
            output: vec![0.0; SIZE],
            heard: vec![0.0; HALF + 1],
            synthesized: vec![0.0; HALF + 1],
        }
    }

    fn shift(&mut self, ratio: f32, window: &[f32]) {
        let expected = TAU / OVERLAP as f32;
        let mut re: Vec<f32> = self.input.iter().zip(window).map(|(s, w)| s * w).collect();
        let mut im = vec![0.0; SIZE];
        fft(&mut re, &mut im);
        let mut magnitude = [0.0f32; HALF + 1];
        let mut frequency = [0.0f32; HALF + 1];
        for k in 0..=HALF {
            let phase = im[k].atan2(re[k]);
            let turned = phase - self.heard[k] - (k % OVERLAP) as f32 * expected;
            self.heard[k] = phase;
            let drift = (turned + PI).rem_euclid(TAU) - PI;
            let to = (k as f32 * ratio).round() as usize;
            if to <= HALF {
                magnitude[to] += re[k].hypot(im[k]);
                frequency[to] = (k as f32 + drift / expected) * ratio;
            }
        }
        re.fill(0.0);
        im.fill(0.0);
        for k in 0..=HALF {
            let advance = (frequency[k] * expected).rem_euclid(TAU);
            self.synthesized[k] = (self.synthesized[k] + advance).rem_euclid(TAU);
            let (sin, cos) = self.synthesized[k].sin_cos();
            re[k] = magnitude[k] * cos;
            im[k] = -magnitude[k] * sin;
        }
        fft(&mut re, &mut im);
        let scale = 2.0 / (SIZE as f32 * OVERLAP as f32 * 0.375);
        for ((out, s), w) in self.output.iter_mut().zip(&re).zip(window) {
            *out += s * w * scale;
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Shifter {
    ratio: f32,
    window: Vec<f32>,
    channels: [Channel; 2],
    at: usize,
}

impl Shifter {
    pub(super) fn new(octave: f32) -> Self {
        Self {
            ratio: octave.clamp(0.5, 2.0),
            window: (0..SIZE)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos())
                .collect(),
            channels: [Channel::new(), Channel::new()],
            at: 0,
        }
    }

    pub(super) fn set(&mut self, octave: f32) {
        self.ratio = octave.clamp(0.5, 2.0);
    }

    pub(super) fn latency(&self) -> usize {
        SIZE
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        if self.ratio == 1.0 {
            return;
        }
        for frame in frames {
            for (s, channel) in frame.iter_mut().zip(&mut self.channels) {
                channel.input[SIZE - HOP + self.at] = *s;
                *s = channel.output[self.at];
            }
            self.at += 1;
            if self.at == HOP {
                self.at = 0;
                for channel in &mut self.channels {
                    channel.output.copy_within(HOP.., 0);
                    channel.output[SIZE - HOP..].fill(0.0);
                    channel.shift(self.ratio, &self.window);
                    channel.input.copy_within(HOP.., 0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zero crossings per second of a shifted sine: its frequency, twice.
    fn crossings(octave: f32) -> f32 {
        let rate = crate::SAMPLE_RATE as f32;
        let mut p = Shifter::new(octave);
        let mut frames: Vec<Frame> = (0..crate::SAMPLE_RATE)
            .map(|i| [(std::f32::consts::TAU * 300.0 * i as f32 / rate).sin(); 2])
            .collect();
        p.process(&mut frames);
        let tail = &frames[4_800..];
        let n = tail
            .windows(2)
            .filter(|w| (w[0][0] < 0.0) != (w[1][0] < 0.0))
            .count();
        n as f32 / (tail.len() as f32 / rate) / 2.0
    }

    #[test]
    fn shifts_pitch() {
        assert!((crossings(2.0) - 600.0).abs() < 30.0, "{}", crossings(2.0));
        assert!((crossings(0.5) - 150.0).abs() < 15.0, "{}", crossings(0.5));
        assert!((crossings(1.0) - 300.0).abs() < 2.0);
    }

    fn level(octave: f32) -> f32 {
        let rate = crate::SAMPLE_RATE as f32;
        let mut p = Shifter::new(octave);
        let input: Vec<Frame> = (0..crate::SAMPLE_RATE)
            .map(|i| [0.5 * (std::f32::consts::TAU * 500.0 * i as f32 / rate).sin(); 2])
            .collect();
        let mut frames = input.clone();
        p.process(&mut frames);
        let power = |f: &[Frame]| f[9_600..].iter().map(|f| f[0] * f[0]).sum::<f32>();
        (power(&frames) / power(&input)).sqrt()
    }

    #[test]
    fn keeps_the_levels_of_a_1024_point_phase_vocoder() {
        for (octave, share) in [(0.5, 1.11), (2.0, 0.60)] {
            assert!((level(octave) - share).abs() < 0.02, "{}", level(octave));
        }
    }
}
