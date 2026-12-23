//! Input queued by a client's `VirtualInput` objects, for the engine's
//! frame loop to feed through the same input pipeline as hardware events
//! (`rook-engine`'s `DataModel::drain_virtual_input`).

use rook_dom::InstanceId;
use rook_types::UserInputState;

/// One simulated input event, in window pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum VirtualInputEvent {
    Key {
        code: String,
        down: bool,
    },
    KeyRepeat {
        code: String,
    },
    Text {
        text: String,
    },
    MouseMove {
        x: f32,
        y: f32,
    },
    MouseMotion {
        dx: f32,
        dy: f32,
    },
    MouseButton {
        button: u8,
        down: bool,
    },
    PointerAction {
        x: f32,
        y: f32,
        wheel: f32,
        pan: (f32, f32),
        pinch: f32,
    },
    Touch {
        finger: (InstanceId, i64),
        state: UserInputState,
        x: f32,
        y: f32,
    },
}
