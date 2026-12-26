//! The window's gamepads (docs/behavior/input/gamepads.md). Each source
//! reports a pad's whole state, which `rook_engine::pads` turns into the
//! game's events. gilrs reads most pads; on Windows, where its only backend
//! doesn't list Sony's, `sony` reads those over HID.

#[cfg(windows)]
mod sony;
#[cfg(any(windows, test))]
mod sony_reports;
mod system;

use rook_engine::pads::{PadState, Pads};
use rook_engine::{GamepadKind, InputEvent};
use rook_types::GamepadKey;

/// Which source a pad came from, and its id there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PadId {
    System(gilrs::GamepadId),
    #[cfg_attr(not(windows), allow(dead_code))]
    Sony(u64),
}

#[derive(Debug)]
enum PadChange {
    Connected {
        id: PadId,
        kind: GamepadKind,
        supported: Vec<GamepadKey>,
    },
    State(PadId, PadState),
    Disconnected(PadId),
}

#[derive(Debug)]
pub(crate) struct Gamepads {
    system: system::System,
    #[cfg(windows)]
    sony: Option<sony::Sony>,
    pads: Pads<PadId>,
    changes: Vec<PadChange>,
}

impl Gamepads {
    pub(crate) fn new() -> Self {
        Self {
            system: system::System::new(),
            #[cfg(windows)]
            sony: sony::Sony::new()
                .inspect_err(|e| tracing::warn!("PlayStation pads won't be read: {e}"))
                .ok(),
            pads: Pads::default(),
            changes: Vec::new(),
        }
    }

    /// What the pads did since the last read, in order.
    pub(crate) fn read(&mut self, focused: bool, mut send: impl FnMut(InputEvent)) {
        let mut changes = std::mem::take(&mut self.changes);
        self.system.poll(&mut changes);
        #[cfg(windows)]
        if let Some(sony) = &mut self.sony {
            sony.poll(&mut changes);
        }
        for change in changes.drain(..) {
            match change {
                PadChange::Connected {
                    id,
                    kind,
                    supported,
                } => self.pads.connect(id, kind, supported, &mut send),
                PadChange::Disconnected(id) => self.pads.disconnect(&id, &mut send),
                PadChange::State(id, state) => self.pads.report(&id, state, focused, &mut send),
            }
        }
        self.changes = changes;
    }
}
