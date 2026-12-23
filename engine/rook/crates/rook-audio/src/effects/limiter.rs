use super::{Frame, db, rise};

#[derive(Debug, Clone)]
pub(super) struct Limiter {
    rate: f32,
    max_level: f32,
    release: f32,
    gain: f32,
}

impl Limiter {
    pub(super) fn new(rate: f32, max_level: f32, release: f32) -> Self {
        let mut l = Self {
            rate,
            max_level: 0.0,
            release: 0.01,
            gain: 1.0,
        };
        l.set(max_level, release);
        l
    }

    pub(super) fn set(&mut self, max_level: f32, release: f32) {
        self.max_level = max_level.clamp(-12.0, 0.0);
        self.release = release.clamp(0.001, 1.0);
    }

    pub(super) fn process(&mut self, frames: &mut [Frame]) {
        let threshold = db(self.max_level);
        let release = rise(0.9, self.release, self.rate);
        for frame in frames {
            let peak = frame[0].abs().max(frame[1].abs());
            let target = if peak > threshold {
                threshold / peak
            } else {
                1.0
            };
            if target < self.gain {
                self.gain = target;
            } else {
                self.gain += release * (target - self.gain);
            }
            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_above_max_level_and_releases() {
        let mut l = Limiter::new(1000.0, -6.0, 0.1);
        let threshold = db(-6.0);
        let mut loud = vec![[2.0, -2.0]; 4];
        l.process(&mut loud);
        assert!(loud.iter().all(|f| (f[0] - threshold).abs() < 1e-6));
        // A quieter signal recovers toward its own level over Release.
        let mut quiet = vec![[0.1, 0.1]; 200];
        l.process(&mut quiet);
        assert!(quiet[0][0] < quiet[199][0]);
        assert!((quiet[199][0] - 0.1).abs() < 0.02);
    }

    #[test]
    fn release_is_the_time_to_recover_nine_tenths() {
        let mut l = Limiter::new(1000.0, -12.0, 0.1);
        let held = db(-12.0);
        l.process(&mut [[1.0, 1.0]]);
        let mut quiet = vec![[0.1, 0.1]; 100];
        l.process(&mut quiet);
        let gain = quiet[99][0] / 0.1;
        assert!((gain - (1.0 - (1.0 - held) * 0.1)).abs() < 0.002, "{gain}");
    }

    #[test]
    fn leaves_signal_below_max_level_untouched() {
        let mut l = Limiter::new(1000.0, -6.0, 0.1);
        let mut frames = vec![[0.25, -0.5]; 8];
        l.process(&mut frames);
        assert!(frames.iter().all(|f| f[0] == 0.25 && f[1] == -0.5));
    }
}
