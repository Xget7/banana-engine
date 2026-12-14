//! Frame-time feedback for the web player. The target is 60 Hz. Only
//! reduce detail after sustained load on a geometry-heavy view. A pause,
//! asset stall or occasional dropped frame should not move a threshold.
#[derive(Default, Debug)]
pub(super) struct Governor {
    step: u8,
    frames: u32,
    seconds: f32,
    heavy: u32,
    recovered: u8,
}

impl Governor {
    pub(super) fn sample(&mut self, seconds: f32, triangles: u64) {
        if !(0.0..0.2).contains(&seconds) {
            *self = Self::default();
            return;
        }
        self.frames += 1;
        self.seconds += seconds;
        self.heavy += u32::from(triangles >= 250_000);
        if self.frames < 60 {
            return;
        }
        if self.seconds > 1.2 && self.heavy >= 45 {
            self.step = (self.step + 1).min(2);
            self.recovered = 0;
        } else if self.seconds < 1.06 || self.heavy < 15 {
            self.recovered += 1;
            if self.recovered == 3 {
                self.step = self.step.saturating_sub(1);
                self.recovered = 0;
            }
        } else {
            self.recovered = 0;
        }
        self.frames = 0;
        self.seconds = 0.;
        self.heavy = 0;
    }

    pub(super) fn distance_scale(&self) -> f32 {
        [1., 0.85, 0.7][self.step as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responds_to_sustained_heavy_frames_then_recovers_gradually() {
        let mut g = Governor::default();
        for _ in 0..180 {
            g.sample(0.025, 500);
        }
        assert_eq!(g.distance_scale(), 1.);
        for _ in 0..59 {
            g.sample(0.025, 500_000);
        }
        assert_eq!(g.distance_scale(), 1.);
        g.sample(0.025, 500_000);
        assert_eq!(g.distance_scale(), 0.85);
        for _ in 0..240 {
            g.sample(0.025, 500_000);
        }
        assert_eq!(g.distance_scale(), 0.7);
        for _ in 0..180 {
            g.sample(1. / 60., 500_000);
        }
        assert_eq!(g.distance_scale(), 0.85);
        g.sample(1., 500_000);
        assert_eq!(g.distance_scale(), 1.);
    }
}
