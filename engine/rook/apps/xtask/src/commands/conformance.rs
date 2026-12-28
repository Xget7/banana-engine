//! `cargo xtask conformance`: record Roblox's behavior in Studio, then check Rook
//! against it.
//!
//! Cases are Luau files under `conformance/cases/<group>/<name>.luau`. A case
//! calls `log(...)` to record lines and may yield. `record` runs every case in
//! a Studio playtest server through Studio's MCP server and writes the output
//! to `conformance/expected/<group>/<name>.txt`. `run` runs the same cases in
//! Rook and compares. Each expected file starts with the Studio version and
//! the signal mode the place used, and Rook runs the case in that mode.
//!
//! A case whose source has a `--! client input ...` line runs on the
//! playtest client instead, with the mouse and keyboard steps it lists
//! played while it runs (input only reaches clients; see [`client`]).
//! A `--! with server` line starts the server case of the same name in the
//! same session first, as a playtest runs both sides of a probe.
//! A server case with a `--! player` line needs the player a Studio
//! playtest has; Rook joins one for it.
//!
//! `--! players A B` joins several players before the case runs, and
//! `--! at <seconds> join <name>` or `--! at <seconds> leave <name>` changes
//! the session while it runs, for late joins, disconnects and rejoins. A
//! client case runs on the first player's client. Studio cannot record
//! these lines through its MCP server, so `record` refuses them.

mod client;
mod record;
mod run;
mod timed;

pub(crate) use record::record;
pub(crate) use run::run;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;

/// Wraps a case. Both sides run exactly this code; Rook's copy reports the
/// result through `print` with a marker instead of returning it.
fn wrap(case: &str) -> String {
    format!(
        r##"local __out = {{}}
local function log(...)
    local n = select("#", ...)
    local parts = table.create(n)
    for i = 1, n do
        parts[i] = tostring((select(i, ...)))
    end
    table.insert(__out, table.concat(parts, " "))
end
local __probe = Instance.new("BindableEvent")
local __immediate = false
__probe.Event:Connect(function() __immediate = true end)
__probe:Fire()
local __mode = if __immediate then "immediate" else "deferred"
local __ok, __err = pcall(function()
{case}
end)
if not __ok then
    log("ERROR", __err)
end
return "-- studio " .. version() .. "\n-- signals: " .. __mode .. "\n" .. table.concat(__out, "\n")
"##
    )
}

const TAP_SECONDS: f64 = 0.2;

const MARKER: &str = "\u{1}ROOK-CONFORMANCE\u{1}";

struct Case {
    /// `group/name`.
    id: String,
    source: String,
    server: Option<String>,
    /// For client cases, the input played while the case runs.
    input: Option<Vec<client::Step>>,
    /// Players joined before the case runs, in order.
    players: Vec<String>,
    /// Joins and leaves at a time after the case started, in time order.
    events: Vec<Event>,
    timed: Arc<[timed::Timed]>,
    /// Signal mode from a `--! signals` line, for a case with no
    /// expectation yet.
    signals: Option<bool>,
    character: bool,
    devices: Vec<Device>,
    settings: Vec<Setting>,
    navigation_key: Option<bool>,
    test_args: Option<String>,
    /// The place file the set was captured in, its scripts included.
    file: Option<Arc<[u8]>>,
}

#[derive(Clone, Copy)]
enum Device {
    Touch,
    Gamepad,
}

struct Setting {
    service: String,
    property: String,
    item: String,
}

/// A join or leave while a case runs.
struct Event {
    /// Seconds of server time after the case started.
    at: f64,
    action: EventAction,
}

enum EventAction {
    Join(String),
    Leave(String),
    Tap(rook_types::UserInputState, f32, f32),
}

impl Case {
    fn chat_permissions(&self) -> rook_engine::ChatPermissions {
        let joined = self.events.iter().filter_map(|e| match &e.action {
            EventAction::Join(name) => Some(name),
            EventAction::Leave(_) | EventAction::Tap(..) => None,
        });
        let users: std::collections::BTreeSet<i64> = (self.players.iter().chain(joined))
            .map(|name| self.user_id(name))
            .collect();
        let pairs = |&from| users.iter().map(move |&to| (from, to));
        rook_engine::ChatPermissions {
            groups: users.iter().map(|&user| (user, 0)).collect(),
            direct: users.iter().flat_map(pairs).collect(),
        }
    }

    /// The UserId a name joins with: its position among every name the case
    /// uses, so a rejoin keeps its first UserId.
    fn user_id(&self, name: &str) -> i64 {
        let player = self.players.iter().position(|n| n == name);
        let joined = self.events.iter().filter_map(|e| match &e.action {
            EventAction::Join(n) => Some(n),
            EventAction::Leave(_) | EventAction::Tap(..) => None,
        });
        let first = player.or_else(|| {
            for (at, other) in (self.players.len()..).zip(joined) {
                if other == name {
                    return Some(at);
                }
            }
            None
        });
        first.map_or(1, |i| i as i64 + 1)
    }
}

fn cases(root: &Path, filter: Option<&str>) -> anyhow::Result<Vec<Case>> {
    let dir = root.join("cases");
    let mut out = Vec::new();
    let place = match std::fs::read_to_string(dir.join("place.txt")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let file: Option<Arc<[u8]>> = match std::fs::read(dir.join("place.rbxl")) {
        Ok(bytes) => Some(bytes.into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let timed: Arc<[timed::Timed]> = timed::read(&dir.join("input.txt"))?.into();
    for entry in walkdir::WalkDir::new(&dir).sort_by_file_name() {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("luau") {
            continue;
        }
        let id = path
            .strip_prefix(&dir)?
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        if filter.is_some_and(|f| !id.contains(f)) {
            continue;
        }
        let source = fs_err::read_to_string(path)?;
        let input = client::steps(&source)?;
        let with_place = format!("{place}\n{source}");
        let (players, events, signals) = directives(&id, &with_place)?;
        let settings = settings(&id, &with_place)?;
        let devices = devices(&id, &with_place)?;
        let navigation_key = navigation_key(&id, &place, &source, input.is_some())?;
        let character = with_place.lines().any(|l| l.trim() == "--! character");
        let server = helper(&dir, &id, &source)?;
        let test_args = test_args(&id, &with_place)?;
        out.push(Case {
            id,
            source,
            server,
            input,
            players,
            events,
            timed: timed.clone(),
            signals,
            character,
            devices,
            settings,
            navigation_key,
            test_args,
            file: file.clone(),
        });
    }
    anyhow::ensure!(!out.is_empty(), "no cases found under {}", dir.display());
    Ok(out)
}

fn test_args(id: &str, source: &str) -> anyhow::Result<Option<String>> {
    let mut lines = source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("--! test-args"));
    let args = lines.next().map(|args| args.trim().to_owned());
    anyhow::ensure!(
        lines.next().is_none(),
        "{id}: more than one --! test-args line"
    );
    Ok(args)
}

fn helper(dir: &Path, id: &str, source: &str) -> anyhow::Result<Option<String>> {
    if !source.lines().any(|l| l.trim() == "--! with server") {
        return Ok(None);
    }
    let name = id
        .strip_prefix("client/")
        .with_context(|| format!("{id}: only a client case runs with a server case"))?;
    let path = dir.join("server").join(format!("{name}.luau"));
    Ok(Some(fs_err::read_to_string(path)?))
}

/// Read the `--! players`, `--! at` and `--! signals` lines, and the one
/// player `--! player` or a client case needs.
fn directives(id: &str, source: &str) -> anyhow::Result<(Vec<String>, Vec<Event>, Option<bool>)> {
    let mut players = Vec::new();
    let mut events = Vec::new();
    let mut signals = None;
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("--! players") {
            players.extend(rest.split_whitespace().map(str::to_owned));
        } else if let Some(rest) = line.strip_prefix("--! at ") {
            let mut parts = rest.split_whitespace();
            let at = parts
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|t| t.is_finite() && *t >= 0.0)
                .ok_or_else(|| {
                    anyhow::anyhow!("{id}: expected --! at <seconds> <join|leave> <name>")
                })?;
            let action = match (parts.next(), parts.next(), parts.next()) {
                (Some("join"), Some(name), None) => EventAction::Join(name.to_owned()),
                (Some("leave"), Some(name), None) => EventAction::Leave(name.to_owned()),
                _ => anyhow::bail!("{id}: expected --! at <seconds> <join|leave> <name>"),
            };
            events.push(Event { at, action });
        } else if let Some(rest) = line.strip_prefix("--! tap ") {
            let numbers: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|word| word.parse().ok())
                .filter(|n: &f64| n.is_finite() && *n >= 0.0)
                .collect();
            let (at, x, y, held) = match numbers[..] {
                [at, x, y] => (at, x, y, TAP_SECONDS),
                [at, x, y, held] => (at, x, y, held),
                _ => anyhow::bail!("{id}: expected --! tap <seconds> <x> <y> [held seconds]"),
            };
            let (x, y) = (x as f32, y as f32);
            for (at, state) in [
                (at, rook_types::UserInputState::Begin),
                (at + held, rook_types::UserInputState::End),
            ] {
                events.push(Event {
                    at,
                    action: EventAction::Tap(state, x, y),
                });
            }
        } else if let Some(mode) = line.strip_prefix("--! signals ") {
            signals = Some(match mode.trim() {
                "deferred" => true,
                "immediate" => false,
                other => anyhow::bail!("{id}: unknown signal mode {other}"),
            });
        }
    }
    events.sort_by(|a, b| a.at.total_cmp(&b.at));
    let needs_player =
        source.lines().any(|l| l.trim() == "--! player") || client::steps(source)?.is_some();
    if players.is_empty() && needs_player {
        players.push("Player1".to_owned());
    }
    Ok((players, events, signals))
}

fn devices(id: &str, source: &str) -> anyhow::Result<Vec<Device>> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("--! device "))
        .map(|name| match name.trim() {
            "touch" => Ok(Device::Touch),
            "gamepad" => Ok(Device::Gamepad),
            other => anyhow::bail!("{id}: unknown device {other}"),
        })
        .collect()
}

fn navigation_key(
    id: &str,
    place: &str,
    source: &str,
    on_client: bool,
) -> anyhow::Result<Option<bool>> {
    let lines = |text: &str| {
        text.lines()
            .filter_map(|line| line.trim().strip_prefix("--! user-setting"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    anyhow::ensure!(
        lines(place).is_empty(),
        "{id}: --! user-setting belongs in a client case, not place.txt"
    );
    let lines = lines(source);
    let Some(rest) = lines.first() else {
        return Ok(None);
    };
    anyhow::ensure!(
        lines.len() == 1,
        "{id}: more than one --! user-setting line"
    );
    let value = match rest.split_whitespace().collect::<Vec<_>>()[..] {
        ["UiNavigationKeyBindEnabled", "true"] if rest.starts_with(' ') => true,
        ["UiNavigationKeyBindEnabled", "false"] if rest.starts_with(' ') => false,
        _ => anyhow::bail!("{id}: expected --! user-setting UiNavigationKeyBindEnabled true|false"),
    };
    anyhow::ensure!(
        on_client,
        "{id}: --! user-setting does nothing outside a client case"
    );
    Ok(Some(value))
}

fn settings(id: &str, source: &str) -> anyhow::Result<Vec<Setting>> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("--! set "))
        .map(|rest| {
            let mut words = rest.split_whitespace();
            match (
                words.next().and_then(|path| path.split_once('.')),
                words.next(),
                words.next(),
            ) {
                (Some((service, property)), Some(item), None) => Ok(Setting {
                    service: service.to_owned(),
                    property: property.to_owned(),
                    item: item.to_owned(),
                }),
                _ => anyhow::bail!("{id}: expected --! set Service.Property Item"),
            }
        })
        .collect()
}

fn expected_path(root: &Path, id: &str) -> PathBuf {
    root.join("expected").join(format!("{id}.txt"))
}

fn observed_path(root: &Path, id: &str) -> PathBuf {
    root.join("observed").join(format!("{id}.txt"))
}
