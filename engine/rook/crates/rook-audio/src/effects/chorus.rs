use super::Frame;
use super::line::Line;

const BASE_SECONDS: f32 = 0.0111;
const SWING_SECONDS: f32 = 0.0042;
const TAPS: [f32; 2] = [0.0, 0.5];
const GAIN: f32 = 4.0 / 3.0;

#[derive(Debug, Clone)]
pub(super) struct Chorus {
    rate: f32,
    depth: f32,
    mix: f32,
    speed: f32,
    phase: f32,
    line: Line,
}

impl Chorus {
    pub(super) fn new(rate: f32, depth: f32, mix: f32, speed: f32) -> Self {
        let mut c = Self {
            rate,
            depth: 0.0,
            mix: 0.0,
            speed: 0.0,
            phase: 0.0,
            line: Line::new((rate * (BASE_SECONDS + SWING_SECONDS)) as usize + 2),
        };
        c.set(depth, mix, speed);
        c
    }

    pub(super) fn set(&mut self, depth: f32, mix: f32, speed: f32) {
        self.depth = depth.clamp(0.0, 1.0);
        self.mix = mix.clamp(0.0, 1.0);
        self.speed = speed.clamp(0.0, 20.0);
    }

    pub(super) fn latency(&self) -> usize {
        self.line.len()
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        let base = BASE_SECONDS * self.rate;
        let swing = SWING_SECONDS * self.rate * self.depth;
        let step = self.speed / self.rate;
        let dry = (1.0 - self.mix * self.mix).sqrt();
        let wet = self.mix * (2.0 - self.mix) * GAIN / TAPS.len() as f32;
        for frame in frames {
            self.line.push(*frame);
            let delays = TAPS.map(|tap| {
                let p = (self.phase + tap + 0.25).rem_euclid(1.0);
                1.0 + base + swing * (1.0 - 4.0 * (p - 0.5).abs())
            });
            for (c, s) in frame.iter_mut().enumerate() {
                let taps: f32 = delays.iter().map(|&d| self.line.read(d, c)).sum();
                *s = *s * dry + taps * wet;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impulse(mix: f32) -> Vec<Frame> {
        let mut c = Chorus::new(10_000.0, 0.0, mix, 0.0);
        let mut frames = vec![[0.0; 2]; 200];
        frames[0] = [1.0, 1.0];
        c.process(&mut frames);
        frames
    }

    #[test]
    fn mix_fades_the_dry_sound_into_still_taps() {
        let dry = impulse(0.0);
        assert_eq!(dry[0], [1.0, 1.0]);
        assert!(dry[1..].iter().all(|f| f == &[0.0, 0.0]));
        for (mix, kept, taps) in [
            (0.25, 0.968_246, 0.583_333),
            (0.5, 0.866_025, 1.0),
            (0.75, 0.661_438, 1.25),
            (1.0, 0.0, 4.0 / 3.0),
        ] {
            let out = impulse(mix);
            assert!((out[0][0] - kept).abs() < 1e-4, "{mix}: {:?}", out[0]);
            assert!((out[111][0] - taps).abs() < 1e-3, "{mix}: {:?}", out[111]);
            assert_eq!(out[111][0], out[111][1]);
        }
    }
}
