//! AudioTremolo: an LFO lowering the sound's gain by up to `Depth`
//! between 0 and 1, at `Frequency` Hz (creator-docs). `Shape` blends the
//! LFO from triangle (0) to sine (1), `Duty` warps the fraction of a cycle
//! between its halves, `Skew` shifts the cycle forwards/backwards, and
//! `Square` flattens the peak. The LFO shape beyond the two endpoints is an
//! approximation; Studio's exact waveform isn't measured.

use super::Frame;

#[derive(Debug, Clone)]
pub(super) struct Tremolo {
    rate: f32,
    depth: f32,
    duty: f32,
    speed: f32,
    shape: f32,
    skew: f32,
    square: f32,
    phase: f32,
}

impl Tremolo {
    pub(super) fn new(
        rate: f32,
        depth: f32,
        duty: f32,
        speed: f32,
        shape: f32,
        skew: f32,
        square: f32,
    ) -> Self {
        let mut t = Self {
            rate,
            depth: 0.0,
            duty: 0.5,
            speed: 5.0,
            shape: 0.0,
            skew: 0.0,
            square: 0.0,
            phase: 0.0,
        };
        t.set(depth, duty, speed, shape, skew, square);
        t
    }

    pub(super) fn set(
        &mut self,
        depth: f32,
        duty: f32,
        speed: f32,
        shape: f32,
        skew: f32,
        square: f32,
    ) {
        self.depth = depth.clamp(0.0, 1.0);
        self.duty = duty.clamp(0.0, 1.0);
        self.speed = speed.clamp(0.0, 20.0);
        self.shape = shape.clamp(0.0, 1.0);
        self.skew = skew.clamp(-1.0, 1.0);
        self.square = square.clamp(0.0, 1.0);
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        let step = self.speed / self.rate;
        let drive = 1.0 + 31.0 * self.square;
        let flat = drive.tanh();
        for frame in frames {
            let mut p = self.phase;
            if self.duty <= 0.0 || self.duty >= 1.0 {
                p = 0.5;
            } else if p < self.duty {
                p = 0.5 * p / self.duty;
            } else {
                p = 0.5 + 0.5 * (p - self.duty) / (1.0 - self.duty);
            }
            if self.skew != 0.0 {
                p = (p - self.skew / std::f32::consts::TAU * (std::f32::consts::TAU * p).sin())
                    .clamp(0.0, 1.0);
            }
            let triangle = 1.0 - 4.0 * (p - 0.5).abs();
            let sine = (std::f32::consts::TAU * p).sin();
            let wave = triangle + (sine - triangle) * self.shape;
            let wave = if self.square > 0.0 {
                (drive * wave).tanh() / flat
            } else {
                wave
            };
            let gain = 1.0 - self.depth * (0.5 + 0.5 * wave);
            let gain = gain.clamp(0.0, 1.0);
            frame[0] *= gain;
            frame[1] *= gain;
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oscillates_between_silence_and_full_scale() {
        let mut t = Tremolo::new(1000.0, 1.0, 0.5, 5.0, 0.0, 0.0, 0.0);
        let mut frames = vec![[1.0, 1.0]; 1000];
        t.process(&mut frames);
        let min = frames.iter().map(|f| f[0]).fold(f32::INFINITY, f32::min);
        let max = frames
            .iter()
            .map(|f| f[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(min < 0.001 && max > 0.999, "{min} {max}");
        assert!((frames[0][0] - 1.0).abs() < 1e-6, "starts at full volume");
        let mut off = Tremolo::new(1000.0, 0.0, 0.5, 5.0, 1.0, 0.7, 1.0);
        let mut frames = vec![[0.25, -0.5]; 100];
        off.process(&mut frames);
        assert!(
            frames.iter().all(|f| f[0] == 0.25 && f[1] == -0.5),
            "{:?}",
            frames[0]
        );
    }

    #[test]
    fn duty_skew_and_square_change_the_cycle() {
        let run = |duty, skew, square| {
            let mut t = Tremolo::new(1000.0, 1.0, duty, 5.0, 1.0, skew, square);
            let mut frames = vec![[1.0, 1.0]; 200];
            t.process(&mut frames);
            frames
        };
        let a = run(0.25, 0.0, 0.0);
        let b = run(0.75, 0.0, 0.0);
        assert!(a.iter().zip(&b).any(|(x, y)| x[0] != y[0]));
        let c = run(0.5, 0.8, 0.0);
        let d = run(0.5, 0.0, 0.0);
        assert!(c.iter().zip(&d).any(|(x, y)| x[0] != y[0]));
        let flat = run(0.5, 0.0, 1.0);
        let near_ends = flat.iter().filter(|f| f[0] > 0.9 || f[0] < 0.1).count();
        let round = d.iter().filter(|f| f[0] > 0.9 || f[0] < 0.1).count();
        assert!(near_ends > round);
    }
}
