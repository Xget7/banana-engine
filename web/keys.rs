//! Browser keys to Roblox `Enum.KeyCode` names.
//!
//! The same keys as Rook's window (`rook-client/src/window/keys.rs`), named
//! as a page's `KeyboardEvent.code` names them.

const KEYS: &[(&str, &str)] = &[
    ("KeyA", "A"),
    ("KeyB", "B"),
    ("KeyC", "C"),
    ("KeyD", "D"),
    ("KeyE", "E"),
    ("KeyF", "F"),
    ("KeyG", "G"),
    ("KeyH", "H"),
    ("KeyI", "I"),
    ("KeyJ", "J"),
    ("KeyK", "K"),
    ("KeyL", "L"),
    ("KeyM", "M"),
    ("KeyN", "N"),
    ("KeyO", "O"),
    ("KeyP", "P"),
    ("KeyQ", "Q"),
    ("KeyR", "R"),
    ("KeyS", "S"),
    ("KeyT", "T"),
    ("KeyU", "U"),
    ("KeyV", "V"),
    ("KeyW", "W"),
    ("KeyX", "X"),
    ("KeyY", "Y"),
    ("KeyZ", "Z"),
    ("Digit0", "Zero"),
    ("Digit1", "One"),
    ("Digit2", "Two"),
    ("Digit3", "Three"),
    ("Digit4", "Four"),
    ("Digit5", "Five"),
    ("Digit6", "Six"),
    ("Digit7", "Seven"),
    ("Digit8", "Eight"),
    ("Digit9", "Nine"),
    ("Space", "Space"),
    ("Enter", "Return"),
    ("Escape", "Escape"),
    ("Backspace", "Backspace"),
    ("Tab", "Tab"),
    ("ShiftLeft", "LeftShift"),
    ("ShiftRight", "RightShift"),
    ("ControlLeft", "LeftControl"),
    ("ControlRight", "RightControl"),
    ("AltLeft", "LeftAlt"),
    ("AltRight", "RightAlt"),
    ("MetaLeft", "LeftSuper"),
    ("MetaRight", "RightSuper"),
    ("CapsLock", "CapsLock"),
    ("ArrowUp", "Up"),
    ("ArrowDown", "Down"),
    ("ArrowLeft", "Left"),
    ("ArrowRight", "Right"),
    ("Insert", "Insert"),
    ("Delete", "Delete"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "PageUp"),
    ("PageDown", "PageDown"),
    ("Minus", "Minus"),
    ("Equal", "Equals"),
    ("BracketLeft", "LeftBracket"),
    ("BracketRight", "RightBracket"),
    ("Backslash", "BackSlash"),
    ("Semicolon", "Semicolon"),
    ("Quote", "Quote"),
    ("Comma", "Comma"),
    ("Period", "Period"),
    ("Slash", "Slash"),
    ("Backquote", "Backquote"),
    ("F1", "F1"),
    ("F2", "F2"),
    ("F3", "F3"),
    ("F4", "F4"),
    ("F5", "F5"),
    ("F6", "F6"),
    ("F7", "F7"),
    ("F8", "F8"),
    ("F9", "F9"),
    ("F10", "F10"),
    ("F11", "F11"),
    ("F12", "F12"),
    ("Numpad0", "KeypadZero"),
    ("Numpad1", "KeypadOne"),
    ("Numpad2", "KeypadTwo"),
    ("Numpad3", "KeypadThree"),
    ("Numpad4", "KeypadFour"),
    ("Numpad5", "KeypadFive"),
    ("Numpad6", "KeypadSix"),
    ("Numpad7", "KeypadSeven"),
    ("Numpad8", "KeypadEight"),
    ("Numpad9", "KeypadNine"),
    ("NumpadEnter", "KeypadEnter"),
    ("NumpadAdd", "KeypadPlus"),
    ("NumpadSubtract", "KeypadMinus"),
    ("NumpadMultiply", "KeypadMultiply"),
    ("NumpadDivide", "KeypadDivide"),
    ("NumpadDecimal", "KeypadPeriod"),
];

/// The `Enum.KeyCode` name of the key a page calls `code`, if Roblox has one.
pub(crate) fn roblox_key(code: &str) -> Option<&'static str> {
    KEYS.iter()
        .find(|(page, _)| *page == code)
        .map(|(_, name)| *name)
}

// Roblox's KeyCode names come from Rook's reflection database, which only the `keys` test target turns on.
#[cfg(all(test, feature = "reflection"))]
mod tests {
    use super::{KEYS, roblox_key};

    #[test]
    fn every_name_is_a_key_code() {
        let e = rook_reflection::database().enum_by_name("KeyCode").unwrap();
        for (page, name) in KEYS {
            assert!(
                e.items.iter().any(|(n, _)| n == name),
                "{page} maps to {name}, which is not a KeyCode"
            );
        }
    }

    #[test]
    fn a_page_code_names_one_key() {
        for (i, (page, _)) in KEYS.iter().enumerate() {
            assert!(
                KEYS[..i].iter().all(|(earlier, _)| earlier != page),
                "{page} is listed twice"
            );
        }
        assert_eq!(roblox_key("KeyE"), Some("E"));
        assert_eq!(roblox_key("ShiftLeft"), Some("LeftShift"));
        assert_eq!(roblox_key("AudioVolumeUp"), None);
    }
}
