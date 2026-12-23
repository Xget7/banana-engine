use super::{Frame, follow};

const DETECTOR_SECONDS: f32 = 0.0001;

#[derive(Debug, Clone)]
pub(super) struct Gate {
    rate: f32,
    low: f32,
    high: f32,
    attack: f32,
    release: f32,
    level: f32,
    open: bool,
    gain: f32,
}

impl Gate {
    pub(super) fn new(rate: f32, threshold: [f32; 2], attack: f32, release: f32) -> Self {
        let mut g = Self {
            rate,
            low: -36.0,
            high: -24.0,
            attack: 0.01,
            release: 0.1,
            level: 0.0,
            open: false,
            gain: 0.0,
        };
        g.set(threshold, attack, release);
        g
    }

    pub(super) fn set(&mut self, threshold: [f32; 2], attack: f32, release: f32) {
        let (a, b) = (
            threshold[0].clamp(-80.0, 30.0),
            threshold[1].clamp(-80.0, 30.0),
        );
        self.low = a.min(b);
        self.high = a.max(b);
        self.attack = attack.clamp(0.001, 5.0);
        self.release = release.clamp(0.001, 5.0);
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        let attack = follow(self.attack, self.rate);
        let release = follow(self.release, self.rate);
        let fall = follow(DETECTOR_SECONDS, self.rate);
        for frame in frames {
            let peak = frame[0].abs().max(frame[1].abs());
            self.level = peak.max(self.level * (1.0 - fall));
            let decibels = 20.0 * self.level.max(1e-9).log10();
            if self.open {
                if decibels < self.low {
                    self.open = false;
                }
            } else if decibels > self.high {
                self.open = true;
            }
            let (target, step) = if self.open {
                (1.0, attack)
            } else {
                (0.0, release)
            };
            self.gain += step * (target - self.gain);
            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_along_the_exponential_studio_gave() {
        let mut g = Gate::new(1000.0, [-80.0, -79.0], 1.0, 1.0);
        let mut frames = vec![[0.5, 0.5]; 2000];
        g.process(&mut frames);
        for (seconds, share) in [(0.1, 0.10), (0.5, 0.39), (0.9, 0.60), (1.9, 0.85)] {
            let gain = frames[(seconds * 1000.0) as usize][0] / 0.5;
            assert!((gain - share).abs() < 0.007, "{seconds}: {gain}");
        }
    }

    #[test]
    fn follows_each_sample_and_keeps_state_between_thresholds() {
        let mut g = Gate::new(1000.0, [-36.0, -24.0], 0.001, 0.1);
        let mut middle = vec![[0.0316, 0.0316]; 20];
        g.process(&mut middle);
        assert!(middle.iter().all(|f| f[0] == 0.0));
        let mut spike = vec![[0.1, 0.0]];
        g.process(&mut spike);
        assert!(
            (spike[0][0] - 0.1 * (1.0 - (-1.0f32).exp())).abs() < 1e-5,
            "{spike:?}"
        );
        let mut middle = vec![[0.0316, 0.0316]; 100];
        g.process(&mut middle);
        assert!((middle[99][0] - 0.0316).abs() < 1e-5, "{:?}", middle[99]);
        let mut quiet = vec![[0.01, 0.01]; 101];
        g.process(&mut quiet);
        let left = quiet[99][0] / 0.01;
        assert!((left - (-1.0f32).exp()).abs() < 0.005, "{left}");
    }

    #[test]
    fn stays_open_across_a_zero_crossing() {
        let mut g = Gate::new(48_000.0, [-80.0, -79.0], 0.001, 0.001);
        let mut frames = vec![[0.5, 0.5]; 4_800];
        g.process(&mut frames);
        let mut crossing = vec![[0.5, 0.5], [0.0, 0.0], [0.5, 0.5]];
        g.process(&mut crossing);
        assert!((crossing[2][0] - 0.5).abs() < 1e-4, "{crossing:?}");
    }
}
