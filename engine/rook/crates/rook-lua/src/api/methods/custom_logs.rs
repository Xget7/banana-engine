//! `CustomLog`: an internal-test instance that writes a `<Name>.log` file in
//! the engine's logs directory (Creator Hub CustomLog, snapshot 2026-12-18).
//!
//! The methods require the InternalTest capability, which Rook grants to
//! its command bar and compiled Roblox code, not ordinary game scripts.
//! Each instance's open path and open/closed state live on the DataModel's
//! runtime; file access goes through `rook_platform`'s platform files.

use std::path::{Path, PathBuf};

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

const CAPABILITY: &str = "InternalTest";

#[derive(Debug)]
struct LogFile {
    path: PathBuf,
    open: bool,
}

#[derive(Debug, Default)]
pub(crate) struct CustomLogs {
    files: FxHashMap<InstanceId, LogFile>,
}

impl CustomLogs {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.files.remove(&id);
    }

    fn is_open(&self, id: InstanceId) -> bool {
        self.files.get(&id).is_some_and(|file| file.open)
    }

    fn path(&self, id: InstanceId) -> Option<&Path> {
        self.files.get(&id).map(|file| file.path.as_path())
    }

    fn open_path(&self, id: InstanceId) -> Option<&Path> {
        self.files
            .get(&id)
            .filter(|file| file.open)
            .map(|file| file.path.as_path())
    }

    fn set_open(&mut self, id: InstanceId, path: PathBuf) {
        self.files.insert(id, LogFile { path, open: true });
    }

    fn close(&mut self, id: InstanceId) {
        if let Some(file) = self.files.get_mut(&id) {
            file.open = false;
        }
    }
}

/// The class's rule that a CustomLog cannot be parented or contain
/// instances, applied where a script writes `Parent`.
pub(crate) fn parent_rejection(
    w: &World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<String> {
    if name != "Parent" {
        return None;
    }
    let Value::Ref(reference) = value else {
        return None;
    };
    let parent = reference.map(InstanceId::from_ref);
    if parent.is_some() && w.dom.is_a(id, "CustomLog") {
        return Some("CustomLog instances cannot be parented".into());
    }
    if parent.is_some_and(|p| w.dom.is_a(p, "CustomLog")) {
        return Some("CustomLog instances cannot contain other instances".into());
    }
    None
}

fn require_capability(lua: &Lua, method: &str) -> ApiResult<()> {
    if super::script_context::may_use_capability(lua) {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "The current thread cannot call '{method}' (lacking capability {CAPABILITY})"
        )))
    }
}

fn log_path(dir: &Path, name: &str) -> ApiResult<PathBuf> {
    if name.is_empty() {
        return Err(ScriptError("CustomLog name is empty".into()));
    }
    if name.contains(['/', '\\', '\0']) {
        return Err(ScriptError(
            "CustomLog name resolves outside the logs directory".into(),
        ));
    }
    Ok(dir.join(format!("{name}.log")))
}

fn open(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "Open")?;
    let (already_open, name, dir) = with_world(lua, |w| {
        (
            w.custom_logs.is_open(this),
            w.dom.name(this).to_owned(),
            w.logs_dir.clone(),
        )
    });
    if already_open {
        return Err(ScriptError("CustomLog is already open".into()));
    }
    let Some(dir) = dir else {
        return Err(ScriptError("No logs directory is available".into()));
    };
    let path = log_path(&dir, &name)?;
    let files = &rook_platform::get().files;
    files
        .create_dir_all(&dir)
        .map_err(|e| ScriptError(format!("Unable to open CustomLog file: {e}")))?;
    let file = files
        .create(&path)
        .map_err(|e| ScriptError(format!("Unable to open CustomLog file: {e}")))?;
    drop(file);
    with_world(lua, |w| w.custom_logs.set_open(this, path));
    Outcome::ret(lua, ())
}

fn get_log_path(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "GetLogPath")?;
    let path = with_world(lua, |w| {
        w.custom_logs
            .path(this)
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    Outcome::ret(lua, path)
}

fn write_append(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "WriteAppend")?;
    let append = a.string_bytes(0)?;
    let path = with_world(lua, |w| {
        w.custom_logs.open_path(this).map(Path::to_path_buf)
    });
    let Some(path) = path else {
        return Err(ScriptError("CustomLog is not open".into()));
    };
    let files = &rook_platform::get().files;
    let mut data = files
        .read(&path)
        .map_err(|e| ScriptError(format!("Unable to write CustomLog file: {e}")))?;
    data.extend_from_slice(&append);
    files
        .write(&path, &data)
        .map_err(|e| ScriptError(format!("Unable to write CustomLog file: {e}")))?;
    Outcome::ret(lua, ())
}

fn close(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "Close")?;
    with_world(lua, |w| w.custom_logs.close(this));
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("CustomLog", "Open") => open,
        ("CustomLog", "GetLogPath") => get_log_path,
        ("CustomLog", "WriteAppend") => write_append,
        ("CustomLog", "Close") => close,
        _ => return None,
    })
}

pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    if !matches!(owner, "LogService" | "Logger") {
        return None;
    }
    Some(match name {
        "GetLogger" => "return (...).logging.GetLogger",
        "ClearOutput" if owner == "LogService" => "return (...).logging.ClearOutput",
        "GetLogHistory" if owner == "LogService" => "return (...).logging.GetLogHistory",
        "GetLogHistoryAsync" if owner == "LogService" => "return (...).logging.GetLogHistoryAsync",
        "Log" => "return (...).logging.Log",
        "Info" => "return (...).logging.Info",
        "Output" => "return (...).logging.Output",
        "Warn" => "return (...).logging.Warn",
        "Error" => "return (...).logging.Error",
        _ => return None,
    })
}
