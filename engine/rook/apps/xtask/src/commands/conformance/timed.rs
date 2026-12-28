use std::path::Path;

use anyhow::Context;
use rook_engine::{GamepadAxis, GamepadKind, InputEvent};
use rook_types::{GamepadKey, UserInputState};

pub(super) type Timed = (f64, InputEvent);

pub(super) fn read(path: &Path) -> anyhow::Result<Vec<Timed>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut timed = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((time, action)) = words.split_first() else {
            continue;
        };
        let at = || format!("{}:{}: {line}", path.display(), number + 1);
        let time: f64 = time.parse().with_context(at)?;
        anyhow::ensure!(time.is_finite(), "{}", at());
        for event in events(action).with_context(at)? {
            timed.push((time, event));
        }
    }
    timed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(timed)
}

fn number(word: &str) -> anyhow::Result<f32> {
    let value: f32 = word.parse()?;
    anyhow::ensure!(value.is_finite(), "not a finite number: {word}");
    Ok(value)
}

fn pressed(word: &str) -> anyhow::Result<bool> {
    match word {
        "down" => Ok(true),
        "up" => Ok(false),
        _ => anyhow::bail!("expected down or up, not {word}"),
    }
}

fn second(word: &str) -> anyhow::Result<usize> {
    match word {
        "1" => Ok(0),
        "2" => Ok(1),
        _ => anyhow::bail!("expected 1 or 2, not {word}"),
    }
}

fn events(action: &[&str]) -> anyhow::Result<Vec<InputEvent>> {
    let event = match *action {
        ["pointer", "move", x, y] => InputEvent::MouseMove {
            x: number(x)?,
            y: number(y)?,
        },
        ["pointer", "motion", dx, dy] => InputEvent::MouseMotion {
            dx: number(dx)?,
            dy: number(dy)?,
        },
        ["pointer", "wheel", delta] => InputEvent::Wheel {
            delta: number(delta)?,
        },
        ["pointer", way @ ("down" | "up"), button] => InputEvent::MouseButton {
            button: button.parse()?,
            down: pressed(way)?,
        },
        ["focus", way @ ("in" | "out")] => InputEvent::Focus {
            focused: way == "in",
        },
        ["touch", finger, state, x, y] => InputEvent::Touch {
            finger: finger.parse()?,
            state: match state {
                "begin" => UserInputState::Begin,
                "move" => UserInputState::Change,
                "end" => UserInputState::End,
                "cancel" => UserInputState::Cancel,
                _ => anyhow::bail!("expected begin, move, end or cancel, not {state}"),
            },
            x: number(x)?,
            y: number(y)?,
        },
        ["gamepad", pad, ref rest @ ..] => {
            let pad: usize = pad.parse()?;
            anyhow::ensure!((1..=8).contains(&pad), "pads are 1 to 8");
            return gamepad(pad - 1, rest);
        }
        _ => anyhow::bail!("unknown input"),
    };
    Ok(vec![event])
}

fn gamepad(pad: usize, action: &[&str]) -> anyhow::Result<Vec<InputEvent>> {
    let axis = |axis, value| InputEvent::GamepadAxis { pad, axis, value };
    Ok(match *action {
        ["connect"] => vec![InputEvent::GamepadConnected {
            pad,
            kind: GamepadKind::Default,
            supported: Vec::new(),
        }],
        ["disconnect"] => vec![InputEvent::GamepadDisconnected { pad }],
        ["button", name, way] => {
            let key = GamepadKey::ITEMS
                .iter()
                .find_map(|&(item, key)| (item == name).then_some(key))
                .with_context(|| format!("no gamepad button {name}"))?;
            vec![InputEvent::GamepadButton {
                pad,
                key,
                down: pressed(way)?,
            }]
        }
        ["stick", stick, x, y] => {
            let stick = second(stick)?;
            vec![
                axis(GamepadAxis::StickX(stick), number(x)?),
                axis(GamepadAxis::StickY(stick), number(y)?),
            ]
        }
        ["trigger", trigger, pull] => {
            vec![axis(GamepadAxis::Trigger(second(trigger)?), number(pull)?)]
        }
        _ => anyhow::bail!("unknown gamepad input"),
    })
}
