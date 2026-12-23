use super::{Frame, db, follow};

const ENVELOPE_ATTACK: f32 = 0.5;
const ENVELOPE_RELEASE: f32 = 0.6;
const GAIN_ATTACK: f32 = 0.15;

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
    power: f32,
    reduction: f32,
}

impl Compressor {
    pub(super) fn new(rate: f32, settings: Settings) -> Self {
        Self {
            rate,
            settings,
            power: 0.0,
            reduction: 0.0,
        }
    }

    pub(super) fn set(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub(super) fn process(&mut self, frames: &mut [Frame], key: Option<&[Frame]>) {
        let s = self.settings;
        let attack = s.attack.clamp(0.0001, 0.5);
        let release = s.release.clamp(0.01, 5.0);
        let rising = follow(ENVELOPE_ATTACK * attack, self.rate);
        let falling = follow(ENVELOPE_RELEASE * release, self.rate);
        let easing = follow(GAIN_ATTACK * attack, self.rate);
        let threshold = s.threshold.clamp(-60.0, 0.0);
        let slope = 1.0 - 1.0 / s.ratio.clamp(1.0, 50.0);
        let makeup = s.makeup.clamp(-30.0, 30.0);
        for (i, frame) in frames.iter_mut().enumerate() {
            let k = key.map_or(*frame, |k| k.get(i).copied().unwrap_or([0.0; 2]));
            let square = k[0] * k[0] + k[1] * k[1];
            let step = if square > self.power { rising } else { falling };
            self.power += step * (square - self.power);
            let over = 10.0 * self.power.max(1e-18).log10() - threshold;
            let target = over.max(0.0) * slope;
            self.reduction = if target > self.reduction {
                self.reduction + easing * (target - self.reduction)
            } else {
                target
            };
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
        let mut quiet = vec![[0.01, 0.01]; 10];
        c.process(&mut quiet, Some(&[[0.0; 2]; 10]));
        assert!(quiet[9][0] < 0.01);
    }

    fn reductions(attack: f32, release: f32, input: impl Fn(usize) -> f32) -> Vec<f32> {
        let settings = Settings {
            threshold: -20.0,
            ratio: 4.0,
            attack,
            release,
            makeup: 0.0,
        };
        let mut c = Compressor::new(1000.0, settings);
        (0..2000)
            .map(|i| {
                let mut frame = [[input(i); 2]];
                c.process(&mut frame, None);
                let mut probe = [[1.0, 1.0]];
                c.clone().process(&mut probe, Some(&[[input(i); 2]]));
                -20.0 * probe[0][0].log10()
            })
            .collect()
    }

    #[test]
    fn attack_fills_the_power_envelope_and_then_eases_the_gain() {
        let held = reductions(0.4, 1.0, |_| 0.5);
        let full = 0.75 * (20.0 + 10.0 * 0.5f32.log10());
        assert!((held[1999] - full).abs() < 0.05, "{}", held[1999]);
        let (mut env, mut gain) = (0.0f32, 0.0f32);
        for i in 0..202 {
            env += (1.0 - (-1.0f32 / 200.0).exp()) * (0.5 - env);
            let target = (10.0 * env.log10() + 20.0).max(0.0) * 0.75;
            gain += (1.0 - (-1.0f32 / 60.0).exp()) * (target - gain);
            assert!(
                i < 2 || (held[i - 1] - gain).abs() < 0.3,
                "{i}: {} {gain}",
                held[i - 1]
            );
        }
    }

    #[test]
    fn release_lets_the_power_envelope_fall() {
        let out = reductions(0.001, 1.0, |i| if i < 1000 { 0.5 } else { 0.0 });
        let fallen = out[999] - out[1599];
        let decay = 0.75 * 10.0 * std::f32::consts::E.log10();
        assert!((fallen - decay).abs() < 0.1, "{fallen} {decay}");
    }
}
