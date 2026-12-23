use super::{Frame, db, rise};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Settings {
    pub(super) threshold: f32,
    pub(super) ratio: f32,
    pub(super) attack: f32,
    pub(super) release: f32,
    pub(super) makeup: f32,
}

#[derive(Debug, Clone)]
pub(super) struct Compressor {
    rate: f32,
    settings: Settings,
    reduction: f32,
}

impl Compressor {
    pub(super) fn new(rate: f32, settings: Settings) -> Self {
        Self {
            rate,
            settings,
            reduction: 0.0,
        }
    }

    pub(super) fn set(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub(super) fn process(&mut self, frames: &mut [Frame], key: Option<&[Frame]>) {
        let s = self.settings;
        let attack = rise(0.95, s.attack.clamp(0.0001, 0.5), self.rate);
        let release = rise(0.95, s.release.clamp(0.01, 5.0), self.rate);
        let threshold = s.threshold.clamp(-60.0, 0.0);
        let slope = 1.0 - 1.0 / s.ratio.clamp(1.0, 50.0);
        let makeup = s.makeup.clamp(-30.0, 30.0);
        for (i, frame) in frames.iter_mut().enumerate() {
            let k = key.map_or(*frame, |k| k.get(i).copied().unwrap_or([0.0; 2]));
            let square = k[0] * k[0] + k[1] * k[1];
            let over = 10.0 * square.max(1e-18).log10() - threshold;
            let target = over.max(0.0) * slope;
            let step = if target > self.reduction {
                attack
            } else {
                release
            };
            self.reduction += step * (target - self.reduction);
            let gain = db(makeup - self.reduction);
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_loud_sound_down() {
        let settings = Settings {
            threshold: -20.0,
            ratio: 4.0,
            attack: 0.0001,
            release: 0.1,
            makeup: 0.0,
        };
        let mut c = Compressor::new(1000.0, settings);
        let mut frames = vec![[1.0, 1.0]; 1000];
        c.process(&mut frames, None);
        // Both sides at full scale read +3 dB: 23 dB over the threshold,
        // at 4:1, comes out 5.75 dB over it.
        let out = 20.0 * frames[999][0].log10();
        assert!((out + 17.26).abs() < 0.1, "{out}");
        let slow = Settings {
            attack: 0.5,
            ..settings
        };
        let mut ramp = Compressor::new(1000.0, slow);
        let mut step = vec![[1.0, 1.0]; 500];
        ramp.process(&mut step, None);
        let reduction = -20.0 * step[499][0].log10();
        assert!((reduction - 0.95 * 17.26).abs() < 0.1, "{reduction}");
        let mut quiet = vec![[0.01, 0.01]; 10];
        c.process(&mut quiet, Some(&[[0.0; 2]; 10]));
        assert!(quiet[9][0] < 0.01);
    }
}
