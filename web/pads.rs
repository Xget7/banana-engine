//! A browser's gamepad state (the "standard" mapping of the W3C Gamepad
//! specification) as the state Rook reads from a pad.

use rook_engine::pads::PadState;
use rook_types::GamepadKey::{self, *};

/// The standard mapping's buttons in order. 6 and 7 are the triggers, which
/// come as values, and 16 is the pad's own center button, which fires
/// nothing in Studio.
const BUTTONS: [Option<GamepadKey>; 16] = [
    Some(ButtonA),
    Some(ButtonB),
    Some(ButtonX),
    Some(ButtonY),
    Some(ButtonL1),
    Some(ButtonR1),
    None,
    None,
    Some(ButtonSelect),
    Some(ButtonStart),
    Some(ButtonL3),
    Some(ButtonR3),
    Some(DPadUp),
    Some(DPadDown),
    Some(DPadLeft),
    Some(DPadRight),
];

/// `down` has a bit for each button in the browser's order; a browser's
/// stick Y is down positive.
pub fn standard(down: u32, sticks: [(f32, f32); 2], triggers: [f32; 2]) -> PadState {
    let mut state = PadState {
        sticks: sticks.map(|(x, y)| (x, 0.0 - y)),
        triggers,
        ..PadState::default()
    };
    for (i, key) in BUTTONS.iter().enumerate() {
        if let Some(key) = *key {
            state.set(key, down & (1 << i) != 0);
        }
    }
    state
}
