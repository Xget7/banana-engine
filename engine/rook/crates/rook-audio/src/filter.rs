//! AudioFilter's frequency response curves: the gain in decibels at a
//! frequency for each `AudioFilterType` (`docs/behavior/audio/audio-api.md`).
//! `AudioFilter:GetGainAt` samples Studio's 48 kHz single-precision response;
//! a playing filter uses the same analog prototypes at its own rate.
//!
//! The curves are the Audio EQ Cookbook's forms at 48 kHz (`SAMPLE_RATE`)
//! with frequency clamped between 0.0001 and 0.9999 of Nyquist and the
//! coefficient angle `frequency / 24000 * pi` in f32. Studio designs
//! normalized coefficients in f32, multiplies by `1 / a0`, and evaluates
//! `b0 + z^-1 * (b1 + b2 * z^-1)` over the matching denominator with f32
//! complex arithmetic; the gain is `20 log10` of the magnitude's f32 square
//! root. That cancellation at the high edge, low edge and
//! notch centers differs from the exact f64 prototype by up to 2 dB;
//! `data/studio-filter-observations.tsv` pins the archived rows to the
//! millibel, and an exactly zero response reports [`SILENCE_DB`].

use std::f64::consts::{PI, SQRT_2};

use crate::SAMPLE_RATE;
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
    if frequency.is_nan() || !cutoff.is_finite() || cutoff <= 0.0 {
        return f64::NAN;
    }
    let rate = f64::from(SAMPLE_RATE);
    let nyquist = 0.5 * rate;
    let frequency =
        frequency.clamp(FREQUENCY_EDGE * nyquist, (1.0 - FREQUENCY_EDGE) * nyquist) as f32;
    let cutoff = cutoff.min(0.499 * rate);
    let gain = gain as f32;
    let q = q as f32;
    let cutoff_angle = cutoff as f32;
    match curve {
        Curve::Lowpass6 => f64::from(one_pole_db(frequency, cutoff)),
        Curve::Lowpass24 => {
            2.0 * f64::from(section_db(
                Curve::Lowpass12,
                frequency,
                cutoff_angle,
                gain,
                q.powf(0.5),
            ))
        }
        Curve::Lowpass48 => {
            4.0 * f64::from(section_db(
                Curve::Lowpass12,
                frequency,
                cutoff_angle,
                gain,
                q.powf(0.25),
            ))
        }
        Curve::Highpass24 => {
            2.0 * f64::from(section_db(
                Curve::Highpass12,
                frequency,
                cutoff_angle,
                gain,
                q.powf(0.5),
            ))
        }
        Curve::Highpass48 => {
            4.0 * f64::from(section_db(
                Curve::Highpass12,
                frequency,
                cutoff_angle,
                gain,
                q.powf(0.25),
            ))
        }
        _ => f64::from(section_db(curve, frequency, cutoff_angle, gain, q)),
    }
}

/// The audio API's silence: gains run down to -80 dB
/// (EqualizerSoundEffect, EchoSoundEffect), and Studio's `GetGainAt`
/// reports -80.000 at a notch center whose single-precision numerator
/// cancels to zero.
pub const SILENCE_DB: f64 = -80.0;

/// The measured edge of Studio's frequency argument, as a fraction of
/// Nyquist.
const FREQUENCY_EDGE: f64 = 1e-4;

fn angle(frequency: f32) -> f32 {
    (frequency / (f64::from(SAMPLE_RATE) / 2.0) as f32) * std::f32::consts::PI
}

fn sin_cos(angle: f32) -> (f32, f32) {
    let (sin, cos) = f64::from(angle).sin_cos();
    (sin as f32, cos as f32)
}

fn normalized(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> [f32; 5] {
    let inv = 1.0f32 / a0;
    [b0 * inv, b1 * inv, b2 * inv, a1 * inv, a2 * inv]
}

fn coefficients(curve: Curve, cutoff: f32, gain: f32, q: f32) -> [f32; 5] {
    let (s, c) = sin_cos(angle(cutoff));
    match curve {
        Curve::Lowpass12
        | Curve::Lowpass24
        | Curve::Lowpass48
        | Curve::Highpass12
        | Curve::Highpass24
        | Curve::Highpass48
        | Curve::Bandpass
        | Curve::Notch => {
            let alpha = s / (2.0f32 * q);
            let a0 = 1.0f32 + alpha;
            let a1 = -2.0f32 * c;
            let a2 = 1.0f32 - alpha;
            let (b0, b1, b2) = match curve {
                Curve::Lowpass12 | Curve::Lowpass24 | Curve::Lowpass48 => {
                    let one_minus = 1.0f32 - c;
                    let b0 = one_minus / 2.0f32;
                    (b0, one_minus, b0)
                }
                Curve::Highpass12 | Curve::Highpass24 | Curve::Highpass48 => {
                    let one_plus = 1.0f32 + c;
                    let b0 = one_plus / 2.0f32;
                    (b0, -one_plus, b0)
                }
                Curve::Bandpass => (alpha, 0.0f32, -alpha),
                Curve::Notch => (1.0f32, -2.0f32 * c, 1.0f32),
                _ => unreachable!(),
            };
            normalized(b0, b1, b2, a0, a1, a2)
        }
        Curve::Peak => {
            let a = 10.0f64.powf(f64::from(gain) / 40.0) as f32;
            let alpha = s / (2.0f32 * q);
            let a0 = 1.0f32 + alpha / a;
            let a1 = -2.0f32 * c;
            let a2 = 1.0f32 - alpha / a;
            let b0 = 1.0f32 + alpha * a;
            let b1 = -2.0f32 * c;
            let b2 = 1.0f32 - alpha * a;
            normalized(b0, b1, b2, a0, a1, a2)
        }
        Curve::LowShelf | Curve::HighShelf => {
            let a = 10.0f64.powf(f64::from(gain) / 40.0) as f32;
            let root = f64::from(a).sqrt() as f32;
            let alpha = (s / 2.0f32) * std::f32::consts::SQRT_2;
            let two_root_alpha = (2.0f32 * root) * alpha;
            let ap1 = a + 1.0f32;
            let am1 = a - 1.0f32;
            let (b0, b1, b2, a0, a1, a2) = if curve == Curve::LowShelf {
                let minus = ap1 - am1 * c;
                let plus = ap1 + am1 * c;
                (
                    a * (minus + two_root_alpha),
                    (2.0f32 * a) * (am1 - ap1 * c),
                    a * (minus - two_root_alpha),
                    plus + two_root_alpha,
                    -2.0f32 * (am1 + ap1 * c),
                    plus - two_root_alpha,
                )
            } else {
                let plus = ap1 + am1 * c;
                let minus = ap1 - am1 * c;
                (
                    a * (plus + two_root_alpha),
                    (-2.0f32 * a) * (am1 + ap1 * c),
                    a * (plus - two_root_alpha),
                    minus + two_root_alpha,
                    2.0f32 * (am1 - ap1 * c),
                    minus - two_root_alpha,
                )
            };
            normalized(b0, b1, b2, a0, a1, a2)
        }
        Curve::Lowpass6 => unreachable!(),
    }
}

fn response_power(frequency: f32, coeffs: &[f32; 5]) -> f32 {
    let (s, c) = sin_cos(angle(frequency));
    let zr = c;
    let zi = -s;
    let [b0, b1, b2, a1, a2] = *coeffs;
    let tr = b1 + b2 * zr;
    let ti = b2 * zi;
    let nr = b0 + (tr * zr - ti * zi);
    let ni = tr * zi + ti * zr;
    let tr = a1 + a2 * zr;
    let ti = a2 * zi;
    let dr = 1.0f32 + (tr * zr - ti * zi);
    let di = tr * zi + ti * zr;
    (nr * nr + ni * ni) / (dr * dr + di * di)
}

fn section_db(curve: Curve, frequency: f32, cutoff: f32, gain: f32, q: f32) -> f32 {
    decibels(response_power(
        frequency,
        &coefficients(curve, cutoff, gain, q),
    ))
}

fn decibels(power: f32) -> f32 {
    if power > 0.0 {
        20.0f32 * power.sqrt().log10()
    } else {
        SILENCE_DB as f32
    }
}

fn one_pole_db(frequency: f32, cutoff: f64) -> f32 {
    let p = (-2.0 * PI * cutoff / f64::from(SAMPLE_RATE)).exp() as f32;
    let coeffs = [1.0f32 - p, 0.0, 0.0, -p, 0.0];
    decibels(response_power(frequency, &coeffs))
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

/// A playing AudioFilter's stereo state: one to four biquad or one-pole
/// sections, each channel holding its own history. The analog prototypes
/// above are mapped to the sample rate by the bilinear transform with the
/// cutoff prewarped, so the digital response is the prototype at the
/// warped frequency and bends away from the analog curve approaching
/// Nyquist. `GetGainAt` reports the measured 48 kHz response, which shares
/// this mapping for 12 dB filters but repeats the section with `Q` split
/// across the 24/48 dB orders and is a matched one-pole for Lowpass6dB, so playback
/// keeps its own stages (`docs/behavior/audio/audio-api.md`).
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
            close(gain_db(Curve::Peak, hertz, 1000.0, 0.0, 1.0), 0.0, 1e-6);
        }
        for gain in [-12.0, 6.0, 18.0] {
            close(gain_db(Curve::Peak, 1000.0, 1000.0, gain, 2.0), gain, 1e-3);
            close(gain_db(Curve::Peak, 10.0, 1000.0, gain, 2.0), 0.0, 0.01);
            close(gain_db(Curve::Peak, 23_000.0, 1000.0, gain, 2.0), 0.0, 0.01);
        }
        // A higher Q narrows the peak around the cutoff.
        let wide = gain_db(Curve::Peak, 2000.0, 1000.0, 12.0, 0.5);
        let narrow = gain_db(Curve::Peak, 2000.0, 1000.0, 12.0, 10.0);
        assert!(narrow < wide);
    }

    #[test]
    fn lowpass_and_highpass_meet_at_the_cutoff_and_turn_over() {
        // At the cutoff a cascade reads the 12 dB value whatever its order,
        // because the stage Qs are Q^(1/n).
        for (low, high) in [
            (Curve::Lowpass12, Curve::Highpass12),
            (Curve::Lowpass24, Curve::Highpass24),
            (Curve::Lowpass48, Curve::Highpass48),
        ] {
            close(gain_db(low, 1000.0, 1000.0, 0.0, 1.0), 0.0, 1e-3);
            close(gain_db(high, 1000.0, 1000.0, 0.0, 1.0), 0.0, 1e-3);
            close(
                gain_db(low, 1000.0, 1000.0, 0.0, FLAT),
                -3.010_299_956_639_812,
                1e-3,
            );
            close(
                gain_db(high, 1000.0, 1000.0, 0.0, FLAT),
                -3.010_299_956_639_812,
                1e-3,
            );
            assert!(gain_db(low, 100.0, 1000.0, 0.0, FLAT) > -0.1);
            assert!(gain_db(high, 100.0, 1000.0, 0.0, FLAT) < -30.0);
            assert!(gain_db(low, 10_000.0, 1000.0, 0.0, FLAT) < -30.0);
            assert!(gain_db(high, 10_000.0, 1000.0, 0.0, FLAT) > -0.1);
        }
        // Zero frequency is the low edge of the clamp, not the DC limit.
        close(gain_db(Curve::Lowpass12, 0.0, 1000.0, 0.0, FLAT), 0.0, 1e-3);
        assert!(gain_db(Curve::Highpass12, 0.0, 1000.0, 0.0, FLAT) < -100.0);
    }

    #[test]
    fn lowpass_slopes_are_six_twelve_twentyfour_and_fortyeight() {
        // A low cutoff keeps warping small, so one octave's drop tracks the
        // curve's slope up to the f32 response near the stop-band floor.
        let octave = 20.0 * 2.0_f64.log10();
        for (curve, slack) in [
            (Curve::Lowpass6, 0.06),
            (Curve::Lowpass12, 0.12),
            (Curve::Lowpass24, 0.25),
            (Curve::Lowpass48, 0.5),
        ] {
            let at_1 = gain_db(curve, 1000.0, 20.0, 0.0, FLAT);
            let at_2 = gain_db(curve, 2000.0, 20.0, 0.0, FLAT);
            let measured = at_1 - at_2;
            let slope = match curve {
                Curve::Lowpass6 => 1.0,
                Curve::Lowpass12 => 2.0,
                Curve::Lowpass24 => 4.0,
                _ => 8.0,
            };
            close(measured, octave * slope, slack);
        }
        // The matched one-pole is just past -3 dB at the cutoff and ignores
        // Q and Gain.
        let lp6 = gain_db(Curve::Lowpass6, 1000.0, 1000.0, 0.0, FLAT);
        assert!(lp6 < -3.0 && lp6 > -3.1, "{lp6}");
        assert_eq!(gain_db(Curve::Lowpass6, 1000.0, 1000.0, 20.0, 0.1), lp6);
        // Q still affects the resonant 12 dB forms.
        close(
            gain_db(Curve::Lowpass12, 1000.0, 1000.0, 0.0, 2.0),
            6.020_599_913_279_624,
            1e-3,
        );
        assert!(gain_db(Curve::Lowpass24, 1000.0, 1000.0, 0.0, 2.0) > 0.0);
        assert!(gain_db(Curve::Lowpass48, 1000.0, 1000.0, 0.0, 2.0) > 0.0);
    }

    #[test]
    fn bandpass_and_notch_peak_and_cut_at_the_cutoff() {
        for q in [0.1, FLAT, 2.0, 10.0] {
            close(gain_db(Curve::Bandpass, 1000.0, 1000.0, 0.0, q), 0.0, 1e-3);
            assert!(gain_db(Curve::Bandpass, 100.0, 1000.0, 0.0, q) < 0.0);
            assert!(gain_db(Curve::Bandpass, 10_000.0, 1000.0, 0.0, q) < 0.0);
            assert!(gain_db(Curve::Notch, 1000.0, 1000.0, 0.0, q) <= SILENCE_DB);
            close(gain_db(Curve::Notch, 0.0, 1000.0, 0.0, q), 0.0, 0.01);
            assert!(gain_db(Curve::Notch, 100.0, 1000.0, 0.0, q) < 0.0);
            assert!(gain_db(Curve::Notch, 10_000.0, 1000.0, 0.0, q) < 0.0);
        }
        close(
            gain_db(Curve::Notch, 20_000.0, 1000.0, 0.0, FLAT),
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

    /// A notch center reports -80 dB only when Studio's single-precision
    /// evaluation cancels to zero; other centers keep their finite residual,
    /// and deep finite gains are not clamped to the floor.
    #[test]
    fn a_zero_reports_silence_but_deep_finite_gains_are_kept() {
        for (cutoff, q) in [(30.0, 1.0), (100.0, 4.0), (1000.0, 4.0), (3200.0, 0.5)] {
            assert_eq!(
                gain_db(Curve::Notch, cutoff, cutoff, 0.0, q),
                SILENCE_DB,
                "notch {cutoff} Hz Q {q}"
            );
        }
        close(
            gain_db(Curve::Notch, 1000.0, 1000.0, 0.0, 1.0),
            -126.635,
            1e-3,
        );
        close(
            gain_db(Curve::Notch, 8000.0, 8000.0, 0.0, 0.5),
            -154.639,
            1e-3,
        );
        let near = gain_db(Curve::Notch, 1000.01, 1000.0, 0.0, 1.0);
        assert!(near.is_finite() && near < SILENCE_DB, "{near}");
        // A non-finite argument is still NaN, not silence.
        assert!(gain_db(Curve::Notch, f64::NAN, 1000.0, 0.0, 1.0).is_nan());
        // A gain above the floor is untouched.
        assert!(gain_db(Curve::Notch, 500.0, 1000.0, 0.0, FLAT) > SILENCE_DB);
    }

    /// Studio keeps the frequency argument between 0.0001 and 0.9999 of
    /// Nyquist (48 kHz: 2.4 and 23,997.6 Hz), measured on its bandpass and
    /// on both passes' ends: 0 Hz, 1 Hz and 2.4 Hz read alike, 2.5 Hz does
    /// not, and 24 kHz, 50 kHz and infinity read alike.
    #[test]
    fn frequency_is_clamped_to_the_measured_edges() {
        let nyquist = f64::from(SAMPLE_RATE) / 2.0;
        let low = FREQUENCY_EDGE * nyquist;
        let high = (1.0 - FREQUENCY_EDGE) * nyquist;
        for (curve, gain, q) in curve_cases() {
            let edge = |frequency| gain_db(curve, frequency, 1000.0, gain, q);
            assert_eq!(edge(0.0), edge(low), "{curve:?} at zero");
            assert_eq!(edge(1.0), edge(low), "{curve:?} at one hertz");
            assert_eq!(edge(-2000.0), edge(low), "{curve:?} below zero");
            assert_eq!(edge(24_000.0), edge(high), "{curve:?} at Nyquist");
            assert_eq!(edge(f64::INFINITY), edge(high), "{curve:?} at infinity");
        }
        assert_ne!(
            gain_db(Curve::Bandpass, 2.5, 1000.0, 0.0, 1.0),
            gain_db(Curve::Bandpass, 2.4, 1000.0, 0.0, 1.0)
        );
    }

    #[test]
    fn a_small_gain_is_taken_from_the_single_precision_magnitude() {
        assert_eq!(
            gain_db(Curve::Peak, 1.0, 1000.0, 6.0, 2.0),
            0.000_099_401_549_960_020_93
        );
    }

    #[test]
    fn shelves_boost_or_cut_one_end_and_meet_half_gain_at_cutoff() {
        for gain in [-12.0, 6.0] {
            close(gain_db(Curve::LowShelf, 1.0, 1000.0, gain, 0.1), gain, 1e-3);
            close(
                gain_db(Curve::LowShelf, 23_000.0, 1000.0, gain, 10.0),
                0.0,
                1e-3,
            );
            close(
                gain_db(Curve::LowShelf, 1000.0, 1000.0, gain, 3.0),
                gain / 2.0,
                1e-3,
            );
            close(
                gain_db(Curve::HighShelf, 23_000.0, 1000.0, gain, 0.1),
                gain,
                1e-3,
            );
            close(
                gain_db(Curve::HighShelf, 1.0, 1000.0, gain, 10.0),
                0.0,
                1e-3,
            );
            close(
                gain_db(Curve::HighShelf, 1000.0, 1000.0, gain, 3.0),
                gain / 2.0,
                1e-3,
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
    fn orders_repeat_the_twelve_db_section() {
        for (one, two, four) in [
            (Curve::Lowpass12, Curve::Lowpass24, Curve::Lowpass48),
            (Curve::Highpass12, Curve::Highpass24, Curve::Highpass48),
        ] {
            for frequency in [100.0, 1000.0, 3000.0, 12_000.0] {
                let single = gain_db(one, frequency, 1000.0, 0.0, 1.0);
                close(
                    gain_db(two, frequency, 1000.0, 0.0, 1.0),
                    2.0 * single,
                    1e-9,
                );
                close(
                    gain_db(four, frequency, 1000.0, 0.0, 1.0),
                    4.0 * single,
                    1e-9,
                );
            }
        }
    }

    /// `Q = 1` hides the split, so pin it at non-unit Q: the 24 dB form is
    /// two 12 dB sections at `sqrt(Q)` and the 48 dB form four at `Q^(1/4)`,
    /// which is a different curve from repeating the same `Q`.
    #[test]
    fn cascaded_orders_split_q_across_their_stages() {
        for q in [0.35, 0.7, 2.0, 5.0] {
            for frequency in [120.0, 800.0, 2500.0, 9000.0, 18_000.0] {
                let low = gain_db(Curve::Lowpass12, frequency, 1000.0, 0.0, q);
                let high = gain_db(Curve::Highpass12, frequency, 1000.0, 0.0, q);
                close(
                    gain_db(Curve::Lowpass24, frequency, 1000.0, 0.0, q),
                    2.0 * gain_db(Curve::Lowpass12, frequency, 1000.0, 0.0, q.sqrt()),
                    1e-4,
                );
                close(
                    gain_db(Curve::Lowpass48, frequency, 1000.0, 0.0, q),
                    4.0 * gain_db(Curve::Lowpass12, frequency, 1000.0, 0.0, q.powf(0.25)),
                    1e-4,
                );
                close(
                    gain_db(Curve::Highpass24, frequency, 1000.0, 0.0, q),
                    2.0 * gain_db(Curve::Highpass12, frequency, 1000.0, 0.0, q.sqrt()),
                    1e-4,
                );
                close(
                    gain_db(Curve::Highpass48, frequency, 1000.0, 0.0, q),
                    4.0 * gain_db(Curve::Highpass12, frequency, 1000.0, 0.0, q.powf(0.25)),
                    1e-4,
                );
                assert!(
                    (gain_db(Curve::Lowpass24, frequency, 1000.0, 0.0, q) - 2.0 * low).abs() > 1e-6
                );
                assert!(
                    (gain_db(Curve::Highpass48, frequency, 1000.0, 0.0, q) - 4.0 * high).abs()
                        > 1e-6
                );
            }
            close(
                gain_db(Curve::Lowpass48, 1000.0, 1000.0, 0.0, q),
                gain_db(Curve::Lowpass12, 1000.0, 1000.0, 0.0, q),
                1e-4,
            );
            close(
                gain_db(Curve::Highpass24, 1000.0, 1000.0, 0.0, q),
                gain_db(Curve::Highpass12, 1000.0, 1000.0, 0.0, q),
                1e-4,
            );
        }
    }

    #[test]
    fn one_pole_is_the_matched_lowpass() {
        let rate = f64::from(SAMPLE_RATE);
        let cutoff = 1000.0;
        let p = (-2.0 * PI * cutoff / rate).exp() as f32;
        let p64 = f64::from(p);
        // Zero frequency is clamped to the low edge, so it reads as 2.4 Hz.
        assert_eq!(
            gain_db(Curve::Lowpass6, 0.0, cutoff, 0.0, FLAT),
            gain_db(Curve::Lowpass6, 2.4, cutoff, 0.0, FLAT)
        );
        for frequency in [2.4, 100.0, 1000.0, 5000.0, 20_000.0] {
            let w = 2.0 * PI * frequency / rate;
            let expected = -10.0
                * ((1.0 - 2.0 * p64 * w.cos() + p64 * p64) / ((1.0 - p64) * (1.0 - p64))).log10();
            close(
                gain_db(Curve::Lowpass6, frequency, cutoff, 0.0, FLAT),
                expected,
                0.002,
            );
        }
        assert_eq!(
            gain_db(Curve::Lowpass6, 5000.0, cutoff, 0.0, FLAT),
            gain_db(Curve::Lowpass6, 5000.0, cutoff, 20.0, 10.0)
        );
        // Unlike the bilinear one-pole, it has no zero at Nyquist.
        assert!(gain_db(Curve::Lowpass6, rate / 2.0, cutoff, 0.0, FLAT).is_finite());
    }

    #[test]
    fn known_points_and_edges() {
        let rate = f64::from(SAMPLE_RATE);
        // At the prewarped cutoff the peak reaches its gain and a shelf
        // half of it.
        close(gain_db(Curve::Peak, 1000.0, 1000.0, 6.0, 2.0), 6.0, 1e-3);
        close(
            gain_db(Curve::LowShelf, 1000.0, 1000.0, 6.0, 2.0),
            3.0,
            1e-3,
        );
        // A 12 dB lowpass is -3.01 dB at the cutoff for the flat Q.
        close(
            gain_db(Curve::Lowpass12, 1000.0, 1000.0, 0.0, FLAT),
            -3.010_299_956_639_812,
            1e-3,
        );
        // The measured single-precision response at 4 kHz.
        close(
            gain_db(Curve::Lowpass12, 4000.0, 1000.0, 0.0, FLAT),
            -24.476,
            1e-3,
        );
        assert_ne!(
            gain_db(Curve::Lowpass12, -2000.0, 1000.0, 0.0, FLAT),
            gain_db(Curve::Lowpass12, 2000.0, 1000.0, 0.0, FLAT)
        );
        // Infinite frequency is clamped to the high edge, so it reads as
        // 23,997.6 Hz rather than the asymptote.
        let high = (1.0 - FREQUENCY_EDGE) * rate / 2.0;
        assert_eq!(
            gain_db(Curve::Peak, f64::INFINITY, 1000.0, 6.0, 1.0),
            gain_db(Curve::Peak, high, 1000.0, 6.0, 1.0)
        );
        assert_eq!(
            gain_db(Curve::HighShelf, f64::INFINITY, 1000.0, 6.0, 1.0),
            gain_db(Curve::HighShelf, high, 1000.0, 6.0, 1.0)
        );
        assert_eq!(
            gain_db(Curve::Lowpass12, f64::INFINITY, 1000.0, 0.0, FLAT),
            gain_db(Curve::Lowpass12, high, 1000.0, 0.0, FLAT)
        );
        assert!(gain_db(Curve::Peak, f64::NAN, 1000.0, 6.0, 1.0).is_nan());
        assert!(gain_db(Curve::Peak, 1000.0, f64::NAN, 6.0, 1.0).is_nan());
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

    /// The gain of the sections `Filter` actually plays, from their
    /// coefficients, so a playback test doesn't depend on `gain_db`.
    fn section_gain_db(
        curve: Curve,
        cutoff: f64,
        gain: f64,
        q: f64,
        frequency: f64,
        rate: f64,
    ) -> f64 {
        let c = 1.0 / (PI * cutoff / rate).tan();
        let design = sections(curve, gain, q, c);
        let w = 2.0 * PI * frequency / rate;
        let (sin1, cos1) = w.sin_cos();
        let (sin2, cos2) = (2.0 * w).sin_cos();
        let mut db = 0.0;
        for section in &design.sections[..design.count] {
            let num_re = section.b[0] + section.b[1] * cos1 + section.b[2] * cos2;
            let num_im = -(section.b[1] * sin1 + section.b[2] * sin2);
            let den_re = 1.0 + section.a[0] * cos1 + section.a[1] * cos2;
            let den_im = -(section.a[0] * sin1 + section.a[1] * sin2);
            db += 10.0
                * ((num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im))
                    .log10();
        }
        db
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

    /// A settled 48 kHz sine through every curve matches the transfer
    /// function of the sections it plays, from 100 Hz to 20 kHz; the cast
    /// to f32 sets the tolerance, and deep stopbands reach the f32 floor.
    #[test]
    fn settled_response_matches_designed_sections() {
        let rate = 48_000u32;
        let cutoff = 1000.0;
        for (curve, gain, q) in curve_cases() {
            for frequency in [
                100.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0, 20_000.0,
            ] {
                let expected = section_gain_db(curve, cutoff, gain, q, frequency, f64::from(rate));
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
    /// floor, and the digital response is far below the analog curve near
    /// Nyquist because the bilinear transform warps frequency.
    #[test]
    fn stopband_floor_and_nyquist_warping_are_bounded() {
        let rate = 48_000u32;
        let lp48 = settled_gain_db(Curve::Lowpass48, 1000.0, 0.0, FLAT, 20_000.0, rate);
        assert!(lp48.is_finite() && lp48 < -120.0, "{lp48}");
        let hp48 = settled_gain_db(Curve::Highpass48, 1000.0, 0.0, FLAT, 100.0, rate);
        assert!(hp48.is_finite() && hp48 < -120.0, "{hp48}");
        let digital = section_gain_db(
            Curve::Lowpass12,
            1000.0,
            0.0,
            FLAT,
            20_000.0,
            f64::from(rate),
        );
        let analog = -10.0 * ((1.0f64 - 400.0).powi(2) + (20.0f64 / FLAT).powi(2)).log10();
        assert!(digital < analog - 10.0, "{digital} vs {analog}");
        let measured = settled_gain_db(Curve::Lowpass12, 1000.0, 0.0, FLAT, 20_000.0, rate);
        assert!((measured - digital).abs() < 0.1, "{measured} vs {digital}");
    }

    /// `GetGainAt` reports Studio's measured curves; the playback path keeps
    /// its own stages, so this pins the intentional difference and would
    /// catch a PCM change hidden in a response change.
    #[test]
    fn get_gain_at_does_not_redesign_the_playback_stages() {
        close(
            section_gain_db(Curve::Lowpass24, 1000.0, 0.0, 1.0, 1000.0, 48_000.0),
            3.010_299_956_639_812,
            1e-9,
        );
        close(
            gain_db(Curve::Lowpass24, 1000.0, 1000.0, 0.0, 1.0),
            0.0,
            1e-3,
        );
        let playback = section_gain_db(Curve::Lowpass6, 1000.0, 0.0, FLAT, 10_000.0, 48_000.0);
        let reported = gain_db(Curve::Lowpass6, 10_000.0, 1000.0, 0.0, FLAT);
        assert!(
            (playback - reported).abs() > 1.0,
            "{playback} vs {reported}"
        );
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

    /// The Audio EQ Cookbook lowpass prototype at the bilinear-warped
    /// frequency, used as an independent negative control against the
    /// measured single-precision Studio responses.
    fn exact_lowpass12_db(frequency: f64, cutoff: f64, q: f64) -> f64 {
        let rate = f64::from(SAMPLE_RATE);
        let nyquist = rate / 2.0;
        let frequency = frequency
            .abs()
            .clamp(FREQUENCY_EDGE * nyquist, (1.0 - FREQUENCY_EDGE) * nyquist);
        let x = (PI * frequency / rate).tan().abs() / (PI * cutoff / rate).tan();
        -10.0 * ((1.0 - x * x).powi(2) + (x / q).powi(2)).log10()
    }

    /// Archived Studio 0.751.0.7511598 observations: cycle11, holdout,
    /// cycle13 notch and validation, cycle14 edges and limits, and the
    /// direct 2026-12-20 server/client filter pair. The 315 rounded rows
    /// match to the recorded millibel and the three direct rows to 0.001 dB.
    #[test]
    fn archived_studio_filter_observations_match() {
        let mut checked = 0;
        for line in include_str!("../data/studio-filter-observations.tsv").lines() {
            if line.is_empty() || line.starts_with("dataset\t") {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 9, "{line}");
            let dataset = fields[0];
            let key = fields[1];
            let curve = Curve::from_name(fields[2]).expect(fields[2]);
            let frequency = if fields[3] == "inf" {
                f64::INFINITY
            } else {
                fields[3].parse().expect(fields[3])
            };
            let cutoff: f64 = fields[4].parse().expect(fields[4]);
            let gain: f64 = fields[5].parse().expect(fields[5]);
            let q: f64 = fields[6].parse().expect(fields[6]);
            let actual = gain_db(curve, frequency, cutoff, gain, q);
            match fields[7] {
                "mdB" => {
                    let expected: i64 = fields[8].parse().expect(fields[8]);
                    let measured = (actual * 1000.0).round() as i64;
                    assert_eq!(measured, expected, "{dataset} {key}: {actual}");
                }
                "exact" => {
                    let expected: f64 = fields[8].parse().expect(fields[8]);
                    assert!(
                        (actual - expected).abs() < 0.001,
                        "{dataset} {key}: {actual} vs {expected}"
                    );
                }
                mode => panic!("unknown mode {mode}"),
            }
            checked += 1;
        }
        assert_eq!(checked, 318);
    }

    /// A negative control: the exact f64 prototype that ignored single
    /// precision disagrees with the measured Studio high edge and notch
    /// center by more than one dB and cannot pass the archived checks.
    #[test]
    fn exact_prototype_control_disagrees_with_studio_edges_and_notch() {
        let exact_edge = exact_lowpass12_db(40_000.0, 1000.0, FLAT);
        assert!(
            (exact_edge - (-199.494_029_478)).abs() < 1e-6,
            "{exact_edge}"
        );
        let measured_edge = gain_db(Curve::Lowpass12, 40_000.0, 1000.0, 6.0, FLAT);
        assert!(
            (measured_edge - (-197.875_747_681)).abs() < 1e-4,
            "{measured_edge}"
        );
        assert!((measured_edge - exact_edge).abs() > 1.0);
        let measured_notch = gain_db(Curve::Notch, 1000.0, 1000.0, 0.0, 1.0);
        assert!(
            (measured_notch - (-126.635)).abs() < 1e-3,
            "{measured_notch}"
        );
        assert_eq!(SILENCE_DB, -80.0);
        assert!((measured_notch - SILENCE_DB).abs() > 40.0);
    }

    #[test]
    fn measured_lowpass_pair_matches_studio_regression() {
        let a = gain_db(Curve::Lowpass12, 20000.0, 1000.0, 6.0, FLAT);
        let b = gain_db(Curve::Lowpass12, 40000.0, 1000.0, 6.0, FLAT);
        assert!((a - (-70.216_751_098_632_81)).abs() < 1e-4, "{a}");
        assert!((b - (-197.875_747_680_664_1)).abs() < 1e-4, "{b}");
        let slope = a - b;
        assert!((slope - 127.658_996_582_031_25).abs() < 0.02, "{slope}");
        assert!((slope - 127.658_996_582_031_25).abs() < 1e-3, "{slope}");
    }
}
