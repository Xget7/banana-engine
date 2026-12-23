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
            let lfo = 0.5 - 0.5 * (std::f32::consts::TAU * self.phase).cos();
            let delay = 1.0 + swing * lfo;
            for (c, s) in frame.iter_mut().enumerate() {
                let wet = self.line.read(delay, c);
                *s += (wet - *s) * self.mix;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossfades_to_a_swept_delayed_copy() {
        let mut f = Flanger::new(1000.0, 0.5, 0.5, 5.0);
        let input: Vec<Frame> = vec![[1.0, 1.0]; 256];
        let mut frames = input.clone();
        f.process(&mut frames);
        assert!((frames[100][0] - 1.0).abs() < 1e-6, "{:?}", frames[100]);
        assert!(frames.iter().all(|frame| frame[0] == frame[1]));
        let mut wet = Flanger::new(1000.0, 0.5, 1.0, 5.0);
        let mut impulse = vec![[0.0; 2]; 128];
        impulse[100] = [1.0, 1.0];
        wet.process(&mut impulse);
        assert_eq!(impulse[100], [0.0; 2]);
        assert!(impulse[105][0] > 0.95, "{:?}", &impulse[100..112]);
        let mut dry = Flanger::new(1000.0, 0.5, 0.0, 5.0);
        let mut frames = input;
        dry.process(&mut frames);
        assert!(frames.iter().all(|frame| frame[0] == 1.0));
    }

    #[test]
    fn a_still_sweep_rests_on_the_dry_sound() {
        let mut f = Flanger::new(1000.0, 1.0, 0.5, 0.0);
        let input: Vec<Frame> = (0..64).map(|i| [(i as f32 * 0.7).sin(); 2]).collect();
        let mut frames = input.clone();
        f.process(&mut frames);
        for (a, b) in frames.iter().zip(&input) {
            assert!((a[0] - b[0]).abs() < 1e-6, "{a:?} {b:?}");
        }
    }
}
