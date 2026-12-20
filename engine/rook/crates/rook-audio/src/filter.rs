//! AudioFilter's frequency response curves: the gain in decibels at a
//! frequency for each `AudioFilterType` (`docs/behavior/audio/audio-api.md`).
//! `AudioFilter:GetGainAt` samples these rules, and a filter that plays
//! sound uses the same curves.
//!
//! The curves are the analog prototypes of the Audio EQ Cookbook's filter
//! forms, in `x = frequency / cutoff`:
//!
//! - Peak, LowShelf and HighShelf use `A = 10^(Gain / 40)`; the shelves
//!   ignore `Q` (creator-docs: Q applies only to Peak, Lowpass, Highpass,
//!   Bandpass and Notch), with the maximally flat slope `Q = 1/sqrt(2)`.
//! - Lowpass12dB, Highpass12dB, Bandpass and Notch are one biquad.
//!   Lowpass24dB, Lowpass48dB and their highpass forms cascade Butterworth
//!   sections whose Qs are scaled so `Q = 1/sqrt(2)` stays flat and -3 dB
//!   at the cutoff.
//! - Lowpass6dB is a one-pole filter and ignores `Q` and `Gain`.
//!
//! Studio's exact curves aren't measured, so the forms and the cascade
//! scaling are Inference/Approximation.

use std::f64::consts::SQRT_2;

use crate::effects::Frame;

/// An `AudioFilterType` item's curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Peak,
    LowShelf,
    HighShelf,
    Lowpass6,
    Lowpass12,
    Lowpass24,
    Lowpass48,
    Highpass12,
    Highpass24,
    Highpass48,
    Bandpass,
    Notch,
}

impl Curve {
    /// The curve of an `AudioFilterType` item, or `None` for another name.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Peak" => Self::Peak,
            "LowShelf" => Self::LowShelf,
            "HighShelf" => Self::HighShelf,
            "Lowpass6dB" => Self::Lowpass6,
            "Lowpass12dB" => Self::Lowpass12,
            "Lowpass24dB" => Self::Lowpass24,
            "Lowpass48dB" => Self::Lowpass48,
            "Highpass12dB" => Self::Highpass12,
            "Highpass24dB" => Self::Highpass24,
            "Highpass48dB" => Self::Highpass48,
            "Bandpass" => Self::Bandpass,
            "Notch" => Self::Notch,
            _ => return None,
        })
    }
}

/// The gain in decibels of `curve` at `frequency` Hz, for an AudioFilter
/// whose `FilterType`, `Frequency` (`cutoff` Hz), `Gain` (dB) and `Q` are
/// the given settings.
pub fn gain_db(curve: Curve, frequency: f64, cutoff: f64, gain: f64, q: f64) -> f64 {
    if !frequency.is_finite() || !cutoff.is_finite() || cutoff <= 0.0 {
        if frequency.is_infinite() && cutoff.is_finite() && cutoff > 0.0 {
            return at_infinity(curve, gain);
        }
        return f64::NAN;
    }
    let x = (frequency / cutoff).abs();
    // At frequencies far past the cutoff the asymptotic answer is exact
    // to within the precision of f64; the guard keeps x^4 finite.
    if x > 1e50 {
        return at_infinity(curve, gain);
    }
    let db = match curve {
        Curve::Peak => peak_db(x, gain, q),
        Curve::LowShelf => shelf_db(x, gain, false),
        Curve::HighShelf => shelf_db(x, gain, true),
        Curve::Lowpass6 => -10.0 * (1.0 + x * x).log10(),
        Curve::Lowpass12 => lowpass_db(x, q),
        Curve::Lowpass24 => lowpass_order_db(x, q, &Q4),
        Curve::Lowpass48 => lowpass_order_db(x, q, &Q8),
        Curve::Highpass12 => highpass_db(x, q),
        Curve::Highpass24 => highpass_order_db(x, q, &Q4),
        Curve::Highpass48 => highpass_order_db(x, q, &Q8),
        Curve::Bandpass => bandpass_db(x, q),
        Curve::Notch => notch_db(x, q),
    };
    if db == 0.0 { 0.0 } else { db }
}

/// What a curve's gain approaches as frequency goes to infinity.
fn at_infinity(curve: Curve, gain: f64) -> f64 {
    match curve {
        Curve::Peak
        | Curve::LowShelf
        | Curve::Highpass12
        | Curve::Highpass24
        | Curve::Highpass48
        | Curve::Notch => 0.0,
        Curve::HighShelf => gain,
        Curve::Lowpass6
        | Curve::Lowpass12
        | Curve::Lowpass24
        | Curve::Lowpass48
        | Curve::Bandpass => f64::NEG_INFINITY,
    }
}

/// Butterworth section Qs for a 4th-order (24 dB/octave) response.
const Q4: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_377];

/// Butterworth section Qs for an 8th-order (48 dB/octave) response.
const Q8: [f64; 4] = [
    0.509_795_579_104_159,
    0.601_344_886_935_045,
    0.899_976_223_136_416,
    2.562_915_447_741_506,
];

fn denominator(x: f64, q: f64) -> f64 {
    (1.0 - x * x).powi(2) + (x / q).powi(2)
}

fn lowpass_db(x: f64, q: f64) -> f64 {
    -10.0 * denominator(x, q).log10()
}

fn highpass_db(x: f64, q: f64) -> f64 {
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    40.0 * x.log10() - 10.0 * denominator(x, q).log10()
}

fn bandpass_db(x: f64, q: f64) -> f64 {
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    20.0 * (x / q).log10() - 10.0 * denominator(x, q).log10()
}

fn notch_db(x: f64, q: f64) -> f64 {
    let notch = 1.0 - x * x;
    if notch == 0.0 {
        return f64::NEG_INFINITY;
    }
    20.0 * notch.abs().log10() - 10.0 * denominator(x, q).log10()
}

/// The user Q scales every Butterworth section from its flat setting
/// (Q = 1/sqrt(2)), so that setting keeps -3 dB at the cutoff.
fn order_db(x: f64, q: f64, sections: &[f64], section: fn(f64, f64) -> f64) -> f64 {
    let scale = q * SQRT_2;
    sections
        .iter()
        .map(|&butterworth| section(x, butterworth * scale))
        .sum()
}

fn lowpass_order_db(x: f64, q: f64, sections: &[f64]) -> f64 {
    order_db(x, q, sections, lowpass_db)
}

fn highpass_order_db(x: f64, q: f64, sections: &[f64]) -> f64 {
    order_db(x, q, sections, highpass_db)
}

/// Peaking EQ: flat at DC and infinity, `gain` dB at the cutoff.
fn peak_db(x: f64, gain: f64, q: f64) -> f64 {
    let a = 10.0_f64.powf(gain / 40.0);
    let flat = 1.0 - x * x;
    let numerator = flat * flat + (a * x / q).powi(2);
    let denominator = flat * flat + (x / (a * q)).powi(2);
    10.0 * (numerator.log10() - denominator.log10())
}

/// Low or high shelf: the full `gain` dB at one end, flat at the other,
/// half the gain at the cutoff. `Q` is the fixed maximally flat slope.
fn shelf_db(x: f64, gain: f64, high: bool) -> f64 {
    let a = 10.0_f64.powf(gain / 40.0);
    let q = 1.0 / SQRT_2;
    let x2 = x * x;
    let slope = a * x2 / (q * q);
    let (num, den) = if high {
        ((1.0 - a * x2).powi(2) + slope, (a - x2).powi(2) + slope)
    } else {
        ((a - x2).powi(2) + slope, (1.0 - a * x2).powi(2) + slope)
    };
    20.0 * a.log10() + 10.0 * (num.log10() - den.log10())
}

/// A playing AudioFilter's stereo state: one to four biquad or one-pole
/// sections, each channel holding its own history. The analog prototypes
/// above are mapped to the sample rate by the bilinear transform with the
/// cutoff prewarped, so the digital response tracks `gain_db` at the
/// cutoff and bends away from the analog curve approaching Nyquist
/// (recorded in `docs/behavior/audio/audio-api.md`).
#[derive(Debug, Clone, Copy)]
pub struct Filter {
    rate: f64,
    curve: Curve,
    sections: [Biquad; 4],
    count: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    /// Per side: the last two delayed values, as transposed direct form
    /// II state.
    z: [[f64; 2]; 2],
}

impl Biquad {
    fn run(&mut self, channel: usize, x: f64) -> f64 {
        let z = &mut self.z[channel];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    fn copy_settings(&mut self, other: &Self) {
        self.b = other.b;
        self.a = other.a;
    }
}

impl Filter {
    pub fn new(rate: f32, curve: Curve, cutoff: f32, gain: f32, q: f32) -> Self {
        let mut filter = Self {
            rate: f64::from(rate).max(1.0),
            curve,
            sections: [Biquad::default(); 4],
            count: 0,
        };
        filter.design(cutoff, gain, q);
        filter
    }

    /// The curve it plays; changing it needs a new stage.
    pub fn curve(&self) -> Curve {
        self.curve
    }

    /// Take new settings of the same curve, keeping the channels' history
    /// so a moved cutoff or gain doesn't restart the signal.
    pub fn set(&mut self, curve: Curve, cutoff: f32, gain: f32, q: f32) -> bool {
        if curve != self.curve {
            return false;
        }
        self.design(cutoff, gain, q);
        true
    }

    fn design(&mut self, cutoff: f32, gain: f32, q: f32) {
        let rate = self.rate;
        let cutoff = if cutoff.is_finite() {
            f64::from(cutoff)
        } else {
            2000.0
        };
        // AudioFilter.Frequency is 20 to 22,000 Hz (creator-docs); a rate
        // whose Nyquist is lower keeps the cutoff below it so the transform
        // stays finite and stable.
        let ceiling = 22_000.0_f64.min(0.49 * rate);
        let floor = 20.0_f64.min(ceiling);
        let cutoff = cutoff.clamp(floor, ceiling);
        let gain = if gain.is_finite() {
            f64::from(gain).clamp(-30.0, 30.0)
        } else {
            0.0
        };
        let q = if q.is_finite() {
            f64::from(q).clamp(0.1, 10.0)
        } else {
            FRAC_1_SQRT_2
        };
        let c = 1.0 / (std::f64::consts::PI * cutoff / rate).tan();
        let fresh = sections(self.curve, gain, q, c);
        for (old, new) in self.sections.iter_mut().zip(&fresh.sections) {
            old.copy_settings(new);
        }
        for section in &mut self.sections[fresh.count..] {
            *section = Biquad::default();
        }
        self.count = fresh.count;
    }

    pub fn process(&mut self, frames: &mut [Frame]) {
        for frame in frames {
            for (channel, sample) in frame.iter_mut().enumerate() {
                let mut x = f64::from(*sample);
                for section in &mut self.sections[..self.count] {
                    x = section.run(channel, x);
                }
                *sample = x as f32;
            }
        }
    }
}

const FRAC_1_SQRT_2: f64 = SQRT_2 / 2.0;

struct Sections {
    sections: [Biquad; 4],
    count: usize,
}

fn sections(curve: Curve, gain: f64, q: f64, c: f64) -> Sections {
    let mut out = Sections {
        sections: [Biquad::default(); 4],
        count: 0,
    };
    let mut push = |b: Biquad| {
        out.sections[out.count] = b;
        out.count += 1;
    };
    match curve {
        Curve::Peak => {
            let a = 10.0_f64.powf(gain / 40.0);
            push(biquad([1.0, a / q, 1.0], [1.0, 1.0 / (a * q), 1.0], c));
        }
        Curve::LowShelf => {
            let a = 10.0_f64.powf(gain / 40.0);
            let root = a.sqrt();
            push(biquad(
                [a * a, a * root / FRAC_1_SQRT_2, a],
                [1.0, root / FRAC_1_SQRT_2, a],
                c,
            ));
        }
        Curve::HighShelf => {
            let a = 10.0_f64.powf(gain / 40.0);
            let root = a.sqrt();
            push(biquad(
                [a, a * root / FRAC_1_SQRT_2, a * a],
                [a, root / FRAC_1_SQRT_2, 1.0],
                c,
            ));
        }
        Curve::Lowpass6 => push(one_pole(c)),
        Curve::Lowpass12 => push(biquad([1.0, 0.0, 0.0], [1.0, 1.0 / q, 1.0], c)),
        Curve::Highpass12 => push(biquad([0.0, 0.0, 1.0], [1.0, 1.0 / q, 1.0], c)),
        Curve::Bandpass => push(biquad([0.0, 1.0 / q, 0.0], [1.0, 1.0 / q, 1.0], c)),
        Curve::Notch => push(biquad([1.0, 0.0, 1.0], [1.0, 1.0 / q, 1.0], c)),
        Curve::Lowpass24 => {
            for &section in &Q4 {
                let q_section = section * q * SQRT_2;
                push(biquad([1.0, 0.0, 0.0], [1.0, 1.0 / q_section, 1.0], c));
            }
        }
        Curve::Lowpass48 => {
            for &section in &Q8 {
                let q_section = section * q * SQRT_2;
                push(biquad([1.0, 0.0, 0.0], [1.0, 1.0 / q_section, 1.0], c));
            }
        }
        Curve::Highpass24 => {
            for &section in &Q4 {
                let q_section = section * q * SQRT_2;
                push(biquad([0.0, 0.0, 1.0], [1.0, 1.0 / q_section, 1.0], c));
            }
        }
        Curve::Highpass48 => {
            for &section in &Q8 {
                let q_section = section * q * SQRT_2;
                push(biquad([0.0, 0.0, 1.0], [1.0, 1.0 / q_section, 1.0], c));
            }
        }
    }
    out
}

/// Bilinear transform of one analog biquad `nb`/`db` (ascending powers of
/// the normalized prototype `s`), with `c = 1 / tan(pi * cutoff / rate)`
/// so the digital cutoff maps to `s = j` exactly.
fn biquad(nb: [f64; 3], db: [f64; 3], c: f64) -> Biquad {
    let c2 = c * c;
    let num0 = nb[0] + nb[1] * c + nb[2] * c2;
    let num1 = 2.0 * nb[0] - 2.0 * nb[2] * c2;
    let num2 = nb[0] - nb[1] * c + nb[2] * c2;
    let den0 = db[0] + db[1] * c + db[2] * c2;
    let den1 = 2.0 * db[0] - 2.0 * db[2] * c2;
    let den2 = db[0] - db[1] * c + db[2] * c2;
    Biquad {
        b: [num0 / den0, num1 / den0, num2 / den0],
        a: [den1 / den0, den2 / den0],
        z: [[0.0; 2]; 2],
    }
}

/// The one-pole Lowpass6dB prototype `1 / (s + 1)`.
fn one_pole(c: f64) -> Biquad {
    let d = 1.0 + c;
    Biquad {
        b: [1.0 / d, 1.0 / d, 0.0],
        a: [(1.0 - c) / d, 0.0],
        z: [[0.0; 2]; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{actual} != {expected} within {tolerance}"
        );
    }

    const FLAT: f64 = SQRT_2 / 2.0;

    #[test]
    fn peak_is_flat_at_zero_gain_and_reaches_gain_at_cutoff() {
        for hertz in [20.0, 1000.0, 20000.0] {
            close(gain_db(Curve::Peak, hertz, 1000.0, 0.0, 1.0), 0.0, 1e-12);
        }
        for gain in [-12.0, 6.0, 18.0] {
            close(gain_db(Curve::Peak, 1000.0, 1000.0, gain, 2.0), gain, 1e-9);
            close(gain_db(Curve::Peak, 10.0, 1000.0, gain, 2.0), 0.0, 0.02);
            close(
                gain_db(Curve::Peak, 100_000.0, 1000.0, gain, 2.0),
                0.0,
                0.02,
            );
        }
        // A higher Q narrows the peak around the cutoff.
        let wide = gain_db(Curve::Peak, 2000.0, 1000.0, 12.0, 0.5);
        let narrow = gain_db(Curve::Peak, 2000.0, 1000.0, 12.0, 10.0);
        assert!(narrow < wide);
    }

    #[test]
    fn lowpass_and_highpass_hit_minus_three_and_turn_over() {
        for curve in [
            Curve::Lowpass12,
            Curve::Lowpass24,
            Curve::Lowpass48,
            Curve::Highpass12,
            Curve::Highpass24,
            Curve::Highpass48,
        ] {
            close(
                gain_db(curve, 1000.0, 1000.0, 0.0, FLAT),
                -3.010_299_956_639_812,
                1e-9,
            );
        }
        // Opposite sides of the cutoff are mirror images.
        for (low, high) in [
            (Curve::Lowpass12, Curve::Highpass12),
            (Curve::Lowpass24, Curve::Highpass24),
            (Curve::Lowpass48, Curve::Highpass48),
        ] {
            close(
                gain_db(high, 2000.0, 1000.0, 0.0, FLAT),
                gain_db(low, 500.0, 1000.0, 0.0, FLAT),
                1e-9,
            );
            close(gain_db(low, 100.0, 1000.0, 0.0, FLAT), 0.0, 0.01);
            close(gain_db(high, 10_000.0, 1000.0, 0.0, FLAT), 0.0, 0.01);
        }
        assert!(gain_db(Curve::Lowpass12, 0.0, 1000.0, 0.0, FLAT) == 0.0);
        assert!(gain_db(Curve::Highpass12, 0.90, 1000.0, 0.0, FLAT) < -10.0);
        assert_eq!(
            gain_db(Curve::Highpass12, 0.0, 1000.0, 0.0, FLAT),
            f64::NEG_INFINITY
        );
    }

    #[test]
    fn lowpass_slopes_are_six_twelve_twentyfour_and_fortyeight() {
        // Two octaves well into the stop band: one octave's drop is the
        // curve's slope (in dB, 20 log10 2 per six dB/octave).
        let octave = 20.0 * 2.0_f64.log10();
        for (curve, slope) in [
            (Curve::Lowpass6, 1.0),
            (Curve::Lowpass12, 2.0),
            (Curve::Lowpass24, 4.0),
            (Curve::Lowpass48, 8.0),
        ] {
            let at_1000 = gain_db(curve, 1000.0, 1.0, 0.0, FLAT);
            let at_2000 = gain_db(curve, 2000.0, 1.0, 0.0, FLAT);
            close(at_1000 - at_2000, octave * slope, 1e-4);
        }
        close(
            gain_db(Curve::Lowpass6, 1000.0, 1000.0, 0.0, 10.0),
            -3.010_299_956_639_812,
            1e-9,
        );
        close(
            gain_db(Curve::Lowpass6, 1000.0, 1000.0, 20.0, 0.1),
            -3.010_299_956_639_812,
            1e-9,
        );
        // Q still affects the resonant 12 dB forms.
        close(
            gain_db(Curve::Lowpass12, 1000.0, 1000.0, 0.0, 2.0),
            6.020_599_913_279_624,
            1e-9,
        );
        assert!(gain_db(Curve::Lowpass24, 1000.0, 1000.0, 0.0, 2.0) > 0.0);
        assert!(gain_db(Curve::Lowpass48, 1000.0, 1000.0, 0.0, 2.0) > 0.0);
    }

    #[test]
    fn bandpass_and_notch_peak_and_cut_at_the_cutoff() {
        for q in [0.1, FLAT, 2.0, 10.0] {
            close(gain_db(Curve::Bandpass, 1000.0, 1000.0, 0.0, q), 0.0, 1e-9);
            assert!(gain_db(Curve::Bandpass, 100.0, 1000.0, 0.0, q) < 0.0);
            assert!(gain_db(Curve::Bandpass, 10_000.0, 1000.0, 0.0, q) < 0.0);
            assert_eq!(
                gain_db(Curve::Notch, 1000.0, 1000.0, 0.0, q),
                f64::NEG_INFINITY
            );
            close(gain_db(Curve::Notch, 0.0, 1000.0, 0.0, q), 0.0, 0.0);
            assert!(gain_db(Curve::Notch, 100.0, 1000.0, 0.0, q) < 0.0);
            assert!(gain_db(Curve::Notch, 10_000.0, 1000.0, 0.0, q) < 0.0);
        }
        close(
            gain_db(Curve::Notch, 100_000.0, 1000.0, 0.0, FLAT),
            0.0,
            0.01,
        );
        // A higher Q narrows both the pass band and the notch.
        assert!(
            gain_db(Curve::Bandpass, 2000.0, 1000.0, 0.0, 5.0)
                < gain_db(Curve::Bandpass, 2000.0, 1000.0, 0.0, 0.5)
        );
        assert!(
            gain_db(Curve::Notch, 1100.0, 1000.0, 0.0, 5.0)
                > gain_db(Curve::Notch, 1100.0, 1000.0, 0.0, 0.5)
        );
        // Gain doesn't apply to these curves.
        for curve in [Curve::Bandpass, Curve::Notch] {
            assert_eq!(
                gain_db(curve, 1500.0, 1000.0, 0.0, 1.0),
                gain_db(curve, 1500.0, 1000.0, 12.0, 1.0)
            );
        }
    }

    #[test]
    fn shelves_boost_or_cut_one_end_and_meet_half_gain_at_cutoff() {
        for gain in [-12.0, 6.0] {
            close(gain_db(Curve::LowShelf, 1.0, 1000.0, gain, 0.1), gain, 1e-6);
            close(
                gain_db(Curve::LowShelf, 100_000.0, 1000.0, gain, 10.0),
                0.0,
                1e-4,
            );
            close(
                gain_db(Curve::LowShelf, 1000.0, 1000.0, gain, 3.0),
                gain / 2.0,
                1e-9,
            );
            close(
                gain_db(Curve::HighShelf, 100_000.0, 1000.0, gain, 0.1),
                gain,
                1e-6,
            );
            close(
                gain_db(Curve::HighShelf, 1.0, 1000.0, gain, 10.0),
                0.0,
                1e-6,
            );
            close(
                gain_db(Curve::HighShelf, 1000.0, 1000.0, gain, 3.0),
                gain / 2.0,
                1e-9,
            );
        }
        // Q doesn't apply to shelves.
        for curve in [Curve::LowShelf, Curve::HighShelf] {
            assert_eq!(
                gain_db(curve, 500.0, 1000.0, 6.0, 0.1),
                gain_db(curve, 500.0, 1000.0, 6.0, 10.0)
            );
        }
    }

    #[test]
    fn known_points_and_edges() {
        // A synthetic response table: a -12 dB/octave Butterworth lowpass
        // at 1 kHz, one and two octaves above the cutoff.
        let lp = |f| gain_db(Curve::Lowpass12, f, 1000.0, 0.0, FLAT);
        close(lp(2000.0), -10.0 * 17.0_f64.log10(), 1e-9);
        close(lp(4000.0), -10.0 * 257.0_f64.log10(), 1e-9);
        close(lp(500.0), -10.0 * 1.0625_f64.log10(), 1e-9);
        // Symmetric highpass points.
        let hp = |f| gain_db(Curve::Highpass12, f, 1000.0, 0.0, FLAT);
        close(
            hp(2000.0),
            10.0 * 16.0_f64.log10() - 10.0 * 17.0_f64.log10(),
            1e-9,
        );
        // Negative frequencies mirror positive ones.
        close(lp(-2000.0), lp(2000.0), 0.0);
        // Infinite frequency takes each curve's limit.
        close(
            gain_db(Curve::Peak, f64::INFINITY, 1000.0, 6.0, 1.0),
            0.0,
            0.0,
        );
        close(
            gain_db(Curve::HighShelf, f64::INFINITY, 1000.0, 6.0, 1.0),
            6.0,
            0.0,
        );
        assert_eq!(
            gain_db(Curve::Lowpass12, f64::INFINITY, 1000.0, 0.0, FLAT),
            f64::NEG_INFINITY
        );
        assert!(gain_db(Curve::Peak, f64::NAN, 1000.0, 6.0, 1.0).is_nan());
    }

    #[test]
    fn names_match_the_enum_items() {
        for (name, curve) in [
            ("Peak", Curve::Peak),
            ("LowShelf", Curve::LowShelf),
            ("HighShelf", Curve::HighShelf),
            ("Lowpass6dB", Curve::Lowpass6),
            ("Lowpass12dB", Curve::Lowpass12),
            ("Lowpass24dB", Curve::Lowpass24),
            ("Lowpass48dB", Curve::Lowpass48),
            ("Highpass12dB", Curve::Highpass12),
            ("Highpass24dB", Curve::Highpass24),
            ("Highpass48dB", Curve::Highpass48),
            ("Bandpass", Curve::Bandpass),
            ("Notch", Curve::Notch),
        ] {
            assert_eq!(Curve::from_name(name), Some(curve));
        }
        assert_eq!(Curve::from_name("Other"), None);
    }

    fn settled_gain_db(
        curve: Curve,
        cutoff: f64,
        gain: f64,
        q: f64,
        frequency: f64,
        rate: u32,
    ) -> f64 {
        let mut filter = Filter::new(rate as f32, curve, cutoff as f32, gain as f32, q as f32);
        let frames = rate as usize;
        let amplitude = 0.25f64;
        let mut out: Vec<Frame> = (0..frames)
            .map(|i| {
                let s = (amplitude
                    * (std::f64::consts::TAU * frequency * i as f64 / f64::from(rate)).sin())
                    as f32;
                [s, s]
            })
            .collect();
        let input: Vec<f32> = out.iter().map(|f| f[0]).collect();
        filter.process(&mut out);
        let start = frames * 3 / 4;
        let rms = |values: &[f32]| {
            let sum: f64 = values.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
            (sum / values.len() as f64).sqrt()
        };
        let tail: Vec<f32> = out[start..].iter().map(|f| f[0]).collect();
        let (in_rms, out_rms) = (rms(&input[start..]), rms(&tail));
        20.0 * (out_rms / in_rms).log10()
    }

    fn curve_cases() -> [(Curve, f64, f64); 12] {
        [
            (Curve::Peak, 6.0, 2.0),
            (Curve::LowShelf, 6.0, FRAC_1_SQRT_2),
            (Curve::HighShelf, 6.0, FRAC_1_SQRT_2),
            (Curve::Lowpass6, 0.0, FRAC_1_SQRT_2),
            (Curve::Lowpass12, 0.0, FRAC_1_SQRT_2),
            (Curve::Lowpass24, 0.0, FRAC_1_SQRT_2),
            (Curve::Lowpass48, 0.0, FLAT),
            (Curve::Highpass12, 0.0, FRAC_1_SQRT_2),
            (Curve::Highpass24, 0.0, FRAC_1_SQRT_2),
            (Curve::Highpass48, 0.0, FRAC_1_SQRT_2),
            (Curve::Bandpass, 0.0, 2.0),
            (Curve::Notch, 0.0, 2.0),
        ]
    }

    /// A settled 48 kHz sine through every curve matches `gain_db` from
    /// half the cutoff to four times it; the cast to f32 adds at most
    /// these tolerances near Nyquist, because the bilinear transform warps
    /// frequency there (see the next test and the audio guide).
    #[test]
    fn settled_response_matches_curve_below_nyquist() {
        let rate = 48_000u32;
        let cutoff = 1000.0;
        let tolerances = [
            0.02, 0.02, 0.02, 0.2, 0.4, 0.8, 1.6, 0.05, 0.06, 0.1, 0.25, 0.02,
        ];
        for ((curve, gain, q), tolerance) in curve_cases().into_iter().zip(tolerances) {
            for frequency in [500.0, 1000.0, 2000.0, 4000.0] {
                let expected = gain_db(curve, frequency, cutoff, gain, q);
                let measured = settled_gain_db(curve, cutoff, gain, q, frequency, rate);
                if expected == f64::NEG_INFINITY {
                    assert!(measured < -120.0, "{curve:?} at {frequency}: {measured} dB");
                } else {
                    assert!(
                        (measured - expected).abs() <= tolerance,
                        "{curve:?} at {frequency}: measured {measured:.3}, expected {expected:.3}"
                    );
                }
            }
        }
    }

    /// Up to near Nyquist the filter is the analog prototype evaluated at
    /// the bilinear-warped frequency `cutoff * tan(pi f / fs) / tan(pi fc /
    /// fs)`, to within the test's measurement resolution; the remaining
    /// difference from `gain_db`'s unwarped frequency is the digital limit.
    #[test]
    fn settled_response_tracks_warped_prototype_near_nyquist() {
        let rate = 48_000u32;
        let cutoff = 1000.0;
        for (curve, gain, q) in curve_cases() {
            for frequency in [
                100.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12_000.0, 16_000.0, 20_000.0,
            ] {
                let warped_x = (std::f64::consts::PI * frequency / f64::from(rate)).tan()
                    / (std::f64::consts::PI * cutoff / f64::from(rate)).tan();
                let expected = gain_db(curve, warped_x * cutoff, cutoff, gain, q);
                let measured = settled_gain_db(curve, cutoff, gain, q, frequency, rate);
                if !expected.is_finite() || expected < -110.0 {
                    assert!(
                        measured < -100.0,
                        "{curve:?} at {frequency}: measured {measured:.3}, expected {expected:.3}"
                    );
                } else {
                    assert!(
                        (measured - expected).abs() <= 0.06,
                        "{curve:?} at {frequency}: measured {measured:.3}, expected {expected:.3}"
                    );
                }
            }
        }
    }

    /// The recorded numeric limits: deep stopbands fall to the f32 output
    /// floor and the analog curve is not matched near Nyquist, where the
    /// bilinear transform warps frequency.
    #[test]
    fn stopband_floor_and_nyquist_warping_are_bounded() {
        let rate = 48_000u32;
        let lp48 = settled_gain_db(Curve::Lowpass48, 1000.0, 0.0, FLAT, 20_000.0, rate);
        assert!(lp48.is_finite() && lp48 < -120.0, "{lp48}");
        let hp48 = settled_gain_db(Curve::Highpass48, 1000.0, 0.0, FLAT, 100.0, rate);
        assert!(hp48.is_finite() && hp48 < -120.0, "{hp48}");
        let analog = gain_db(Curve::Lowpass12, 20_000.0, 1000.0, 0.0, FRAC_1_SQRT_2);
        let measured =
            settled_gain_db(Curve::Lowpass12, 1000.0, 0.0, FRAC_1_SQRT_2, 20_000.0, rate);
        assert!(measured < analog - 10.0, "{measured} vs {analog}");
    }

    /// Render the same sine whole and in small blocks: history is per
    /// channel and survives blocks, so the samples are identical.
    #[test]
    fn state_continues_across_buffers() {
        let rate = 48_000u32;
        let input: Vec<Frame> = (0..9600)
            .map(|i| {
                let s =
                    (0.25 * (std::f64::consts::TAU * 2000.0 * i as f64 / 48_000.0).sin()) as f32;
                [s, s]
            })
            .collect();
        let settings = (Curve::Lowpass12, 1000.0, 0.0, FLAT);
        let mut whole = input.clone();
        Filter::new(
            rate as f32,
            settings.0,
            settings.1 as f32,
            settings.2 as f32,
            settings.3 as f32,
        )
        .process(&mut whole);
        for chunk in [1usize, 7, 64, 333] {
            let mut filter = Filter::new(
                rate as f32,
                settings.0,
                settings.1 as f32,
                settings.2 as f32,
                settings.3 as f32,
            );
            let mut out = input.clone();
            for block in out.chunks_mut(chunk) {
                filter.process(block);
            }
            for (a, b) in out.iter().zip(&whole) {
                assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
            }
        }
    }

    /// The two sides of one frame keep separate histories: a 500 Hz left
    /// and 4 kHz right sine come out at their own curve gains, and a signal
    /// on one side leaves the other silent.
    #[test]
    fn channels_are_isolated() {
        let rate = 48_000u32;
        let frames = rate as usize;
        let input: Vec<Frame> = (0..frames)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let l = 0.25 * (std::f64::consts::TAU * 500.0 * t).sin();
                let r = 0.25 * (std::f64::consts::TAU * 4000.0 * t).sin();
                [l as f32, r as f32]
            })
            .collect();
        let mut out = input.clone();
        Filter::new(
            rate as f32,
            Curve::Lowpass12,
            1000.0,
            0.0,
            FRAC_1_SQRT_2 as f32,
        )
        .process(&mut out);
        let start = frames * 3 / 4;
        let rms = |side: usize| {
            let source: Vec<f32> = input[start..].iter().map(|f| f[side]).collect();
            let result: Vec<f32> = out[start..].iter().map(|f| f[side]).collect();
            let level = |v: &[f32]| {
                (v.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
            };
            20.0 * (level(&result) / level(&source)).log10()
        };
        let left = rms(0);
        let right = rms(1);
        let expected_left = gain_db(Curve::Lowpass12, 500.0, 1000.0, 0.0, FRAC_1_SQRT_2);
        let expected_right = gain_db(Curve::Lowpass12, 4000.0, 1000.0, 0.0, FRAC_1_SQRT_2);
        assert!(
            (left - expected_left).abs() < 0.05,
            "{left} vs {expected_left}"
        );
        assert!(
            (right - expected_right).abs() < 0.5,
            "{right} vs {expected_right}"
        );
        let mut only_left = vec![[0.5f32, 0.0]; 512];
        Filter::new(
            rate as f32,
            Curve::Lowpass12,
            1000.0,
            0.0,
            FRAC_1_SQRT_2 as f32,
        )
        .process(&mut only_left);
        assert!(only_left.iter().all(|f| f[1] == 0.0));
    }

    /// New settings of the same curve keep the channels' ringing history;
    /// a new curve or a fresh filter starts from silence.
    #[test]
    fn settings_keep_state_and_curve_change_needs_rebuild() {
        let rate = 48_000.0;
        let mut kept = Filter::new(rate, Curve::Lowpass12, 1000.0, 0.0, FRAC_1_SQRT_2 as f32);
        let mut frames = vec![[0.5f32; 2]; 2048];
        kept.process(&mut frames);
        assert!(kept.set(Curve::Lowpass12, 2000.0, 0.0, FRAC_1_SQRT_2 as f32));
        let mut tail = vec![[0.0f32; 2]; 8];
        kept.process(&mut tail);
        assert!(tail.iter().any(|f| f[0].abs() > 1e-4), "state kept");
        let mut fresh = Filter::new(rate, Curve::Lowpass12, 2000.0, 0.0, FRAC_1_SQRT_2 as f32);
        let mut silence = vec![[0.0f32; 2]; 8];
        fresh.process(&mut silence);
        assert!(silence.iter().all(|f| f[0] == 0.0 && f[1] == 0.0));
        assert!(!kept.set(Curve::HighShelf, 2000.0, 0.0, FRAC_1_SQRT_2 as f32));
    }

    /// Settings outside the property ranges are clamped, including a
    /// cutoff above a lower rate's Nyquist, and the filter stays finite.
    #[test]
    fn settings_clamp_and_stay_stable() {
        let mut filter = Filter::new(8000.0, Curve::Lowpass12, 22_000.0, 99.0, 0.0);
        let mut frames = vec![[0.5f32; 2]; 8000];
        filter.process(&mut frames);
        assert!(frames.iter().flatten().all(|s| s.is_finite()));
        assert!((frames[7999][0] - 0.5).abs() < 0.05);
        let mut quiet = Filter::new(8000.0, Curve::Notch, -10.0, 0.0, f32::NAN);
        let mut frames = vec![[0.25f32; 2]; 8000];
        quiet.process(&mut frames);
        assert!(frames.iter().flatten().all(|s| s.is_finite()));
    }
}
