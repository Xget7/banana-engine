use super::runner::{order, route};
use super::*;
use std::f32::consts::FRAC_1_SQRT_2;

fn audio(samples: Vec<i16>) -> Arc<Audio> {
    Arc::new(Audio::from_pcm(100, 1, samples))
}

fn node(key: u32, kind: NodeKind<u32>) -> Node<u32> {
    Node { key, kind }
}

fn wire(from: u32, to: u32) -> Wire<u32> {
    Wire {
        from,
        to,
        sidechain: false,
        from_channel: None,
        to_channel: None,
    }
}

fn source(volume: f32) -> Source {
    Source {
        audio: audio(vec![16384; 1000]),
        position: 0.0,
        volume,
        speed: 1.0,
        looped: false,
        generation: 1,
    }
}

fn render(runner: &mut Runner<u32>, frames: usize) -> Vec<Frame> {
    let mut out = vec![[0.0; 2]; frames];
    runner.render(&mut out);
    out
}

/// A player through a fader into an output and an analyzer: heard at the
/// player's volume times the fader's, and measured the same.
#[test]
fn player_effect_output_and_analyzer() {
    let mut r = Runner::new(100);
    r.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(source(0.5)))),
            node(2, NodeKind::Effect(Some(Effect::Fader { volume: 2.0 }))),
            node(3, NodeKind::Output),
            node(4, NodeKind::Analyzer),
        ],
        wires: vec![wire(1, 2), wire(2, 3), wire(2, 4), wire(2, 4)],
    });
    let out = render(&mut r, 10);
    assert!(
        out.iter()
            .all(|f| (f[0] - 0.5).abs() < 1e-6 && f[0] == f[1])
    );
    let (_, peak) = r.meter(4).unwrap().levels();
    assert!((peak - 0.5).abs() < 1e-6, "a doubled wire counts once");
}

#[test]
fn a_gate_measures_a_mono_stream_after_centring_it() {
    let gate = Effect::Gate {
        threshold: [-8.0, -8.0],
        attack: 0.001,
        release: 0.001,
    };
    let stereo = Source {
        audio: Arc::new(Audio::from_pcm(100, 2, vec![16384; 2000])),
        ..source(1.0)
    };
    for (source, level) in [(source(1.0), 0.0), (stereo, 0.5)] {
        let mut r = Runner::new(100);
        r.sync(&Graph {
            topology: 0,
            nodes: vec![
                node(1, NodeKind::Player(Some(source))),
                node(2, NodeKind::Effect(Some(gate))),
                node(3, NodeKind::Output),
            ],
            wires: vec![wire(1, 2), wire(2, 3)],
        });
        let out = render(&mut r, 20);
        assert!((out[19][0] - level).abs() < 1e-5, "{:?} {level}", out[19]);
    }
}

#[test]
fn a_compressor_measures_a_mono_stream_after_centring_it() {
    let compressor = Effect::Compressor {
        threshold: -5.0,
        ratio: 50.0,
        attack: 0.001,
        release: 0.1,
        makeup: 0.0,
    };
    let mut r = Runner::new(100);
    r.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(source(1.0)))),
            node(2, NodeKind::Effect(Some(compressor))),
            node(3, NodeKind::Output),
        ],
        wires: vec![wire(1, 2), wire(2, 3)],
    });
    let out = render(&mut r, 20);
    assert!(
        (out[19][0] - 0.5 * FRAC_1_SQRT_2).abs() < 1e-5,
        "{:?}",
        out[19]
    );
}

#[test]
fn dynamics_centre_a_mono_stream() {
    let gate = Effect::Gate {
        threshold: [-80.0, -79.0],
        attack: 0.001,
        release: 0.1,
    };
    let compressor = Effect::Compressor {
        threshold: 0.0,
        ratio: 4.0,
        attack: 0.01,
        release: 0.1,
        makeup: 0.0,
    };
    let stereo = Source {
        audio: Arc::new(Audio::from_pcm(100, 2, vec![16384; 2000])),
        ..source(1.0)
    };
    for (source, effects, level) in [
        (source(1.0), [gate, compressor], 0.5 * FRAC_1_SQRT_2),
        (source(1.0), [compressor, gate], 0.5 * FRAC_1_SQRT_2),
        (stereo, [gate, compressor], 0.5),
    ] {
        let mut r = Runner::new(100);
        r.sync(&Graph {
            topology: 0,
            nodes: vec![
                node(1, NodeKind::Player(Some(source))),
                node(2, NodeKind::Effect(Some(effects[0]))),
                node(3, NodeKind::Effect(Some(effects[1]))),
                node(4, NodeKind::Output),
            ],
            wires: vec![wire(1, 2), wire(2, 3), wire(3, 4)],
        });
        let out = render(&mut r, 20);
        assert!((out[19][0] - level).abs() < 1e-5, "{:?} {level}", out[19]);
        assert_eq!(out[19][0], out[19][1]);
    }
}

/// Two wires into one input add up; a node with no wire is silent; a
/// bypassed effect passes its input as it is.
#[test]
fn inputs_add_up() {
    let mut r = Runner::new(100);
    r.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(source(0.25)))),
            node(2, NodeKind::Effect(None)),
            node(3, NodeKind::Effect(None)),
            node(4, NodeKind::Output),
            node(5, NodeKind::Player(None)),
        ],
        wires: vec![wire(1, 2), wire(1, 3), wire(2, 4), wire(3, 4), wire(5, 4)],
    });
    let out = render(&mut r, 5);
    assert!(out.iter().all(|f| (f[0] - 0.25).abs() < 1e-6));
}

/// A listener hears each emitter with that emitter's gains, and nothing
/// reaches an output except through a wire.
#[test]
fn listeners_hear_emitters() {
    let mut r = Runner::new(100);
    r.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(5, NodeKind::Listener(vec![(2, [0.0, 0.4])])),
            node(1, NodeKind::Player(Some(source(1.0)))),
            node(2, NodeKind::Emitter),
            node(3, NodeKind::Output),
        ],
        wires: vec![wire(1, 2), wire(5, 3)],
    });
    let out = render(&mut r, 4);
    assert!(out.iter().all(|f| f[0] == 0.0 && (f[1] - 0.2).abs() < 1e-6));
}

/// A graph of the topology last synced changes only what listeners hear:
/// the runner takes the new gains and keeps everything else as it was.
#[test]
fn the_same_topology_moves_only_listeners() {
    let graph = |gains: f32, player: Option<Source>| Graph {
        topology: 7,
        nodes: vec![
            node(5, NodeKind::Listener(vec![(2, [0.0, gains])])),
            node(1, NodeKind::Player(player)),
            node(2, NodeKind::Emitter),
            node(3, NodeKind::Output),
        ],
        wires: vec![wire(1, 2), wire(5, 3)],
    };
    let mut r = Runner::new(100);
    r.sync(&graph(0.4, Some(source(1.0))));
    render(&mut r, 4);
    // Stopping the player is a new topology's change, not this one's.
    r.sync(&graph(0.8, None));
    render(&mut r, 4);
    let out = render(&mut r, 4);
    assert!(out.iter().all(|f| (f[1] - 0.4).abs() < 1e-6), "{out:?}");
}

/// A compressor's sidechain decides how much it turns its input down.
#[test]
fn sidechain_keys_the_compressor() {
    let compressor = Effect::Compressor {
        threshold: -40.0,
        ratio: 50.0,
        attack: 0.0001,
        release: 0.01,
        makeup: 0.0,
    };
    let run = |keyed: bool| {
        let mut r = Runner::new(1000);
        let mut wires = vec![wire(1, 3), wire(3, 4)];
        if keyed {
            wires.push(Wire {
                from: 2,
                to: 3,
                sidechain: true,
                from_channel: None,
                to_channel: None,
            });
        }
        r.sync(&Graph {
            topology: 0,
            nodes: vec![
                node(1, NodeKind::Player(Some(source(0.001)))),
                node(2, NodeKind::Player(Some(source(1.0)))),
                node(3, NodeKind::Effect(Some(compressor))),
                node(4, NodeKind::Output),
            ],
            wires,
        });
        render(&mut r, 200)[199][0]
    };
    // Quiet input under the threshold passes; a loud key turns it down.
    assert!((run(false) - 0.0005 * FRAC_1_SQRT_2).abs() < 1e-5);
    assert!(run(true) < 0.0001);
}

#[test]
fn order_puts_sources_first() {
    assert_eq!(order(3, &[(2, 1), (1, 0)]), [2, 1, 0]);
    // A loop (a listener hearing an emitter it feeds) goes last.
    assert_eq!(order(3, &[(1, 2), (2, 1)]), [0, 1, 2]);
}

/// A splitter's Left pin wired to a mixer's Right pin moves the left
/// channel across; whole-stream pins pass both sides as they are.
#[test]
fn channel_pins_pick_and_place() {
    let src = [[0.5, -0.25]];
    let mut dst = [[0.0, 0.0]];
    route(&src, &mut dst, Some(Channel::Left), Some(Channel::Right));
    assert_eq!(dst, [[0.0, 0.5]]);
    let mut dst = [[0.0, 0.0]];
    route(&src, &mut dst, None, None);
    assert_eq!(dst, [[0.5, -0.25]]);
    let mut dst = [[0.0, 0.0]];
    route(&src, &mut dst, Some(Channel::Right), None);
    assert_eq!(dst, [[-0.25, -0.25]]);
    let mut dst = [[0.0, 0.0]];
    route(&src, &mut dst, None, Some(Channel::Left));
    assert_eq!(dst, [[0.125, 0.0]]);
    // A whole stream into Center is mixed to mono on both sides.
    let mut dst = [[0.0, 0.0]];
    route(&[[1.0, 0.0]], &mut dst, None, Some(Channel::Center));
    assert_eq!(dst, [[0.5, 0.5]]);
    // SurroundLeft is the left side.
    let mut dst = [[0.0, 0.0]];
    route(
        &src,
        &mut dst,
        Some(Channel::SurroundLeft),
        Some(Channel::Right),
    );
    assert_eq!(dst, [[0.0, 0.5]]);
}

/// Two wires between the same nodes on different pins of one side both
/// carry sound: neither is taken for a copy of the other, as a doubled
/// wire is.
#[test]
fn wires_on_different_pins_both_carry() {
    let mut r = Runner::new(100);
    r.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(source(0.25)))),
            node(2, NodeKind::Effect(None)),
            node(3, NodeKind::Output),
        ],
        wires: vec![
            Wire {
                to_channel: Some(Channel::Left),
                ..wire(1, 2)
            },
            Wire {
                to_channel: Some(Channel::SurroundLeft),
                ..wire(1, 2)
            },
            wire(2, 3),
        ],
    });
    let out = render(&mut r, 10);
    assert!(
        out.iter()
            .all(|f| (f[0] - 0.25).abs() < 1e-6 && f[1] == 0.0),
        "{out:?}"
    );
}

/// A synthetic PCM sine source at `rate` with amplitude 0.5 (mono, unless
/// `right_hz` gives the right channel a second frequency).
fn tone_source(rate: u32, frames: usize, left_hz: f64, right_hz: Option<f64>) -> Source {
    let sample = |frequency: f64, i: usize| {
        let t = i as f64 / f64::from(rate);
        (0.5 * f64::from(i16::MAX) * (std::f64::consts::TAU * frequency * t).sin()).round() as i16
    };
    let audio = match right_hz {
        None => {
            let pcm: Vec<i16> = (0..frames).map(|i| sample(left_hz, i)).collect();
            Arc::new(Audio::from_pcm(rate, 1, pcm))
        }
        Some(right) => {
            let pcm: Vec<i16> = (0..frames)
                .flat_map(|i| [sample(left_hz, i), sample(right, i)])
                .collect();
            Arc::new(Audio::from_pcm(rate, 2, pcm))
        }
    };
    Source {
        audio,
        position: 0.0,
        volume: 1.0,
        speed: 1.0,
        looped: false,
        generation: 1,
    }
}

fn rms_of(frames: &[Frame], side: usize) -> f64 {
    let sum: f64 = frames
        .iter()
        .map(|f| f64::from(f[side]) * f64::from(f[side]))
        .sum();
    (sum / frames.len() as f64).sqrt()
}

const FLAT_FILTER_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// A player through an AudioFilter into an output processes synthetic
/// PCM at the curve's gain, while the bypassed control passes the same
/// samples through unchanged.
#[test]
fn filter_processes_synthetic_pcm_with_bypass_control() {
    use crate::filter::{Curve, gain_db};
    let rate = 48_000u32;
    let source = tone_source(rate, rate as usize, 2000.0, None);
    let filtered = Effect::Filter {
        curve: Curve::Lowpass12,
        cutoff: 1000.0,
        gain: 0.0,
        q: FLAT_FILTER_Q,
    };
    let run = |effect: Option<Effect>| {
        let mut r = Runner::new(rate);
        r.sync(&Graph {
            topology: 0,
            nodes: vec![
                node(1, NodeKind::Player(Some(source.clone()))),
                node(2, NodeKind::Effect(effect)),
                node(3, NodeKind::Output),
            ],
            wires: vec![wire(1, 2), wire(2, 3)],
        });
        render(&mut r, 24_000)
    };
    let filtered_out = run(Some(filtered));
    let bypass_out = run(None);
    let start = 24_000 - 4800;
    let gain = 20.0 * (rms_of(&filtered_out[start..], 0) / rms_of(&bypass_out[start..], 0)).log10();
    let expected = gain_db(
        Curve::Lowpass12,
        2000.0,
        1000.0,
        0.0,
        f64::from(FLAT_FILTER_Q),
    );
    assert!((gain - expected).abs() < 0.15, "{gain} vs {expected}");
    // The bypass control is the source samples themselves.
    for i in [0usize, 100, 1000, 23_999] {
        let t = i as f64 / f64::from(rate);
        let sample = ((0.5 * f64::from(i16::MAX) * (std::f64::consts::TAU * 2000.0 * t).sin())
            .round() as i16) as f32
            / 32768.0;
        assert!(
            (bypass_out[i][0] - sample).abs() < 1e-6,
            "{i}: {:?}",
            bypass_out[i]
        );
        assert_eq!(bypass_out[i][0], bypass_out[i][1]);
    }
    assert!(
        filtered_out[start..]
            .iter()
            .all(|f| (f[0] - f[1]).abs() < 1e-6)
    );
}

/// A stereo stream keeps its sides separate through one filter, and two
/// filtered streams through different cutoffs keep their own state.
#[test]
fn filter_isolates_channels_and_streams() {
    use crate::filter::{Curve, gain_db};
    let rate = 48_000u32;
    let stereo = tone_source(rate, rate as usize, 500.0, Some(4000.0));
    let effect = Effect::Filter {
        curve: Curve::Lowpass12,
        cutoff: 1000.0,
        gain: 0.0,
        q: FLAT_FILTER_Q,
    };
    let mut runner = Runner::new(rate);
    runner.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(stereo))),
            node(2, NodeKind::Effect(Some(effect))),
            node(3, NodeKind::Output),
        ],
        wires: vec![wire(1, 2), wire(2, 3)],
    });
    let out = render(&mut runner, 24_000);
    let start = 24_000 - 2400;
    let sample_rms = |frequency: f64, side: usize| {
        let frames: Vec<Frame> = (0..2400)
            .map(|k| {
                let i = (start + k) as f64;
                let s = (0.5
                    * f64::from(i16::MAX)
                    * (std::f64::consts::TAU * frequency * i / f64::from(rate)).sin())
                .round();
                let v = (s / f64::from(i16::MAX)) as f32;
                [v, v]
            })
            .collect();
        rms_of(&frames, side)
    };
    let left_gain = 20.0 * (rms_of(&out[start..], 0) / sample_rms(500.0, 0)).log10();
    let right_gain = 20.0 * (rms_of(&out[start..], 1) / sample_rms(4000.0, 1)).log10();
    let expected_left = gain_db(
        Curve::Lowpass12,
        500.0,
        1000.0,
        0.0,
        f64::from(FLAT_FILTER_Q),
    );
    let expected_right = gain_db(
        Curve::Lowpass12,
        4000.0,
        1000.0,
        0.0,
        f64::from(FLAT_FILTER_Q),
    );
    assert!(
        (left_gain - expected_left).abs() < 0.05,
        "{left_gain} vs {expected_left}"
    );
    assert!(
        (right_gain - expected_right).abs() < 0.5,
        "{right_gain} vs {expected_right}"
    );

    // Two filters on one 2 kHz source at different cutoffs, each measured
    // by its own analyzer, with the plain source as the reference.
    let mono = tone_source(rate, rate as usize, 2000.0, None);
    let mut runner = Runner::new(rate);
    runner.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(mono))),
            node(
                2,
                NodeKind::Effect(Some(Effect::Filter {
                    curve: Curve::Lowpass12,
                    cutoff: 1000.0,
                    gain: 0.0,
                    q: FLAT_FILTER_Q,
                })),
            ),
            node(
                3,
                NodeKind::Effect(Some(Effect::Filter {
                    curve: Curve::Lowpass12,
                    cutoff: 2000.0,
                    gain: 0.0,
                    q: FLAT_FILTER_Q,
                })),
            ),
            node(4, NodeKind::Analyzer),
            node(5, NodeKind::Analyzer),
            node(6, NodeKind::Analyzer),
        ],
        wires: vec![wire(1, 2), wire(1, 3), wire(2, 4), wire(3, 5), wire(1, 6)],
    });
    let mut sink = vec![[0.0; 2]; 24_000];
    runner.render(&mut sink);
    let (a, _) = runner.meter(4).unwrap().levels();
    let (b, _) = runner.meter(5).unwrap().levels();
    let (plain, _) = runner.meter(6).unwrap().levels();
    let expected_a = 10.0_f64.powf(
        gain_db(
            Curve::Lowpass12,
            2000.0,
            1000.0,
            0.0,
            f64::from(FLAT_FILTER_Q),
        ) / 20.0,
    );
    let expected_b = 10.0_f64.powf(
        gain_db(
            Curve::Lowpass12,
            2000.0,
            2000.0,
            0.0,
            f64::from(FLAT_FILTER_Q),
        ) / 20.0,
    );
    let a_ratio = f64::from(a) / f64::from(plain);
    let b_ratio = f64::from(b) / f64::from(plain);
    assert!(
        (a_ratio - expected_a).abs() < 0.01,
        "{a_ratio} vs {expected_a}"
    );
    assert!(
        (b_ratio - expected_b).abs() < 0.01,
        "{b_ratio} vs {expected_b}"
    );
}

/// An effect keeps its history across an unrelated topology change and
/// across blocks, but a rewired input, bypass, or unbypass starts it from
/// silence so old ringing cannot leak into the reconnected stream.
#[test]
fn filter_resets_on_reconnection_and_bypass() {
    use crate::filter::Curve;
    let rate = 8_000u32;
    let source = Source {
        audio: Arc::new(Audio::from_pcm(rate, 1, vec![16_384; 80_000])),
        position: 0.0,
        volume: 1.0,
        speed: 1.0,
        looped: true,
        generation: 1,
    };
    let filtered = Effect::Filter {
        curve: Curve::Lowpass12,
        cutoff: 100.0,
        gain: 0.0,
        q: FLAT_FILTER_Q,
    };
    let set = |topology: u64, effect: Option<Effect>, wires: Vec<Wire<u32>>| Graph {
        topology,
        nodes: vec![
            node(1, NodeKind::Player(Some(source.clone()))),
            node(2, NodeKind::Effect(effect)),
            node(3, NodeKind::Output),
            node(5, NodeKind::Analyzer),
        ],
        wires,
    };
    let connected = vec![wire(1, 2), wire(2, 3), wire(2, 5)];
    let mut runner = Runner::new(rate);
    runner.sync(&set(0, Some(filtered), connected.clone()));
    let settled = render(&mut runner, 4000);
    assert!((settled[3999][0] - 0.5).abs() < 0.01, "{:?}", settled[3999]);

    // A wire that doesn't touch the filter's inputs keeps its state.
    let mut more = connected.clone();
    more.push(wire(1, 5));
    runner.sync(&set(1, Some(filtered), more));
    let kept = render(&mut runner, 16);
    assert!((kept[0][0] - 0.5).abs() < 0.01, "{:?}", kept[0]);

    // Disconnecting the input clears the state: output is silent at once.
    runner.sync(&set(2, Some(filtered), vec![wire(2, 3), wire(2, 5)]));
    let gone = render(&mut runner, 16);
    assert!(gone.iter().all(|f| f[0] == 0.0 && f[1] == 0.0), "{gone:?}");

    // Reconnecting starts the filter from silence, not from the old 0.5.
    runner.sync(&set(3, Some(filtered), connected.clone()));
    let reconnected = render(&mut runner, 8);
    assert!(reconnected[0][0].abs() < 0.01, "{:?}", reconnected[0]);
    assert!(
        reconnected.iter().all(|f| f[0].abs() < 0.1),
        "{reconnected:?}"
    );
    let later = render(&mut runner, 4000);
    assert!((later[3999][0] - 0.5).abs() < 0.01, "{:?}", later[3999]);

    // Bypass passes the source as it is; disabling bypass starts fresh.
    runner.sync(&set(4, None, connected.clone()));
    let bypass = render(&mut runner, 8);
    assert!(
        bypass
            .iter()
            .all(|f| (f[0] - 0.5).abs() < 1e-6 && f[0] == f[1]),
        "{bypass:?}"
    );
    runner.sync(&set(5, Some(filtered), connected));
    let again = render(&mut runner, 8);
    assert!(again[0][0].abs() < 0.05, "{:?}", again[0]);
}

/// One filtered emitter is heard by two listeners at once, each with its
/// own left and right gains, and the filter's output is shared upstream of
/// them rather than filtered per listener.
#[test]
fn filter_reaches_multiple_listeners_with_their_gains() {
    use crate::filter::{Curve, gain_db};
    let rate = 48_000u32;
    let mono = tone_source(rate, rate as usize, 2000.0, None);
    let gain = 10.0_f32.powf(
        gain_db(
            Curve::Lowpass12,
            2000.0,
            1000.0,
            0.0,
            f64::from(FLAT_FILTER_Q),
        ) as f32
            / 20.0,
    );
    let mut runner = Runner::new(rate);
    runner.sync(&Graph {
        topology: 0,
        nodes: vec![
            node(1, NodeKind::Player(Some(mono))),
            node(
                2,
                NodeKind::Effect(Some(Effect::Filter {
                    curve: Curve::Lowpass12,
                    cutoff: 1000.0,
                    gain: 0.0,
                    q: FLAT_FILTER_Q,
                })),
            ),
            node(3, NodeKind::Emitter),
            node(4, NodeKind::Listener(vec![(3, [0.5, 0.0])])),
            node(5, NodeKind::Analyzer),
            node(6, NodeKind::Listener(vec![(3, [0.0, 0.25])])),
            node(7, NodeKind::Analyzer),
            node(8, NodeKind::Analyzer),
        ],
        wires: vec![wire(1, 2), wire(2, 3), wire(4, 5), wire(6, 7), wire(1, 8)],
    });
    let mut sink = vec![[0.0; 2]; 24_000];
    runner.render(&mut sink);
    let (_, direct_peak) = runner.meter(8).unwrap().levels();
    let (left_rms, left_peak) = runner.meter(5).unwrap().levels();
    let (right_rms, right_peak) = runner.meter(7).unwrap().levels();
    let expected_left = 0.5 * gain;
    let expected_right = 0.25 * gain;
    assert!(
        (left_peak / direct_peak - expected_left).abs() < 0.01,
        "{} vs {expected_left}",
        left_peak / direct_peak
    );
    assert!(
        (right_peak / direct_peak - expected_right).abs() < 0.01,
        "{} vs {expected_right}",
        right_peak / direct_peak
    );
    assert!(left_rms > 0.0 && right_rms > 0.0);
}

/// The remaining graph effects change synthetic PCM through the mix graph:
/// the tremolo and limiter lower the level, the flanger adds a swept copy
/// while Mix 0 leaves the signal dry, and the gate mutes or passes it by
/// its thresholds.
#[test]
fn remaining_graph_effects_change_synthetic_pcm() {
    let rate = 48_000u32;
    let source = tone_source(rate, rate as usize, 2000.0, None);
    let run = |effect: Option<Effect>| {
        let mut r = Runner::new(rate);
        r.sync(&Graph {
            topology: 0,
            nodes: vec![
                node(1, NodeKind::Player(Some(source.clone()))),
                node(2, NodeKind::Effect(effect)),
                node(3, NodeKind::Output),
            ],
            wires: vec![wire(1, 2), wire(2, 3)],
        });
        render(&mut r, 24_000)
    };
    let bypass = run(None);
    let plain = rms_of(&bypass, 0);
    let tremolo = run(Some(Effect::Tremolo {
        depth: 1.0,
        duty: 0.5,
        frequency: 5.0,
        shape: 0.0,
        skew: 0.0,
        square: 0.0,
    }));
    let tremolo_ratio = rms_of(&tremolo, 0) / plain;
    assert!(
        (0.3..0.85).contains(&tremolo_ratio),
        "tremolo ratio {tremolo_ratio}"
    );

    let limiter = run(Some(Effect::Limiter {
        max_level: -12.0,
        release: 0.01,
    }));
    let ceiling = 10.0_f32.powf(-12.0 / 20.0);
    assert!(
        limiter.iter().all(|f| f[0].abs() <= ceiling + 1e-4),
        "{:?}",
        limiter.iter().map(|f| f[0].abs()).fold(0.0_f32, f32::max)
    );
    assert!(rms_of(&limiter, 0) < plain);

    let flanger = run(Some(Effect::Flanger {
        depth: 0.5,
        mix: 0.85,
        rate: 5.0,
    }));
    assert!(flanger.iter().any(|f| f[0].is_finite() && f[1].is_finite()));
    assert!(
        flanger
            .iter()
            .zip(&bypass)
            .any(|(a, b)| (a[0] - b[0]).abs() > 0.01),
        "the flanged copy changes the stream"
    );
    let dry = run(Some(Effect::Flanger {
        depth: 0.5,
        mix: 0.0,
        rate: 5.0,
    }));
    assert!(
        dry.iter()
            .zip(&bypass)
            .all(|(a, b)| (a[0] - b[0]).abs() < 1e-6),
        "Mix 0 stays dry"
    );

    let closed = run(Some(Effect::Gate {
        threshold: [0.0, 6.0],
        attack: 0.01,
        release: 0.1,
    }));
    assert!(closed.iter().all(|f| f[0] == 0.0 && f[1] == 0.0));
    let open = run(Some(Effect::Gate {
        threshold: [-30.0, -18.0],
        attack: 0.01,
        release: 0.1,
    }));
    let open_tail = rms_of(&open[24_000 - 4800..], 0);
    let plain_tail = rms_of(&bypass[24_000 - 4800..], 0);
    assert!(
        (open_tail / plain_tail - f64::from(FRAC_1_SQRT_2)).abs() < 0.05,
        "{} vs {plain_tail}",
        open_tail
    );
}
