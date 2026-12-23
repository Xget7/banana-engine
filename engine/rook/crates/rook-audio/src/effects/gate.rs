use super::{DETECTOR_SECONDS, Frame, follow};

#[derive(Debug, Clone)]
pub(super) struct Gate {
    rate: f32,
    low: f32,
    high: f32,
    attack: f32,
    release: f32,
    open: bool,
    gain: f32,
    square: f32,
}

impl Gate {
    pub(super) fn new(rate: f32, threshold: [f32; 2], attack: f32, release: f32) -> Self {
        let mut g = Self {
            rate,
            low: -36.0,
            high: -24.0,
            attack: 0.01,
            release: 0.1,
            open: false,
            gain: 0.0,
            square: 0.0,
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
        let attack_step = 1.0 / (self.attack * self.rate);
        let release_step = 1.0 / (self.release * self.rate);
        let window = follow(DETECTOR_SECONDS, self.rate);
        for frame in frames {
            let square = (frame[0] * frame[0] + frame[1] * frame[1]) * 0.5;
            self.square += window * (square - self.square);
            let decibels = 10.0 * self.square.max(1e-18).log10();
            if self.open {
                if decibels < self.low {
                    self.open = false;
                }
            } else if decibels > self.high {
                self.open = true;
            }
            if self.open {
                self.gain = (self.gain + attack_step).min(1.0);
            } else {
                self.gain = (self.gain - release_step).max(0.0);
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
    fn starts_muted_opens_and_closes_with_hysteresis() {
        let mut g = Gate::new(1000.0, [-36.0, -24.0], 0.01, 0.1);
        let mut silent = vec![[0.5, 0.5]; 20];
        // A quiet signal below the low threshold never opens the gate.
        let mut quiet = vec![[0.01, 0.01]; 20];
        g.process(&mut quiet);
        assert!(quiet.iter().all(|f| f[0] == 0.0));
        // Loud (-6 dB) opens over 10 ms and lets the signal through.
        g.process(&mut silent);
        assert!((silent[9][0] - 0.5).abs() < 1e-5, "{:?}", silent[9]);
        // Level between the thresholds (-30 dB) keeps it open.
        let mut middle = vec![[0.0316, 0.0316]; 20];
        g.process(&mut middle);
        assert!(middle[19][0] > 0.03);
        // Dropping below the low threshold closes over Release.
        let mut quiet = vec![[0.01, 0.01]; 400];
        g.process(&mut quiet);
        assert!(quiet[399][0] < 1e-5, "{:?}", quiet[399]);
    }

    #[test]
    fn measures_rms_and_opens_over_attack() {
        let mut g = Gate::new(1000.0, [-20.0, -12.0], 0.069, 0.1);
        let mut spike = vec![[0.0, 0.0]; 100];
        spike[0] = [0.5, 0.5];
        spike[1] = [0.5, 0.5];
        g.process(&mut spike);
        assert!(spike.iter().all(|f| f[0] < 0.01), "{:?}", &spike[..4]);
        let mut loud = vec![[0.5, 0.5]; 100];
        g.process(&mut loud);
        assert!((loud[99][0] - 0.5).abs() < 1e-5, "{:?}", loud[99]);
    }

    #[test]
    fn closed_gate_stays_closed_between_thresholds() {
        let mut g = Gate::new(1000.0, [-36.0, -24.0], 0.01, 0.1);
        let mut middle = vec![[0.0316, 0.0316]; 100];
        g.process(&mut middle);
        assert!(middle.iter().all(|f| f[0] == 0.0));
    }
}
