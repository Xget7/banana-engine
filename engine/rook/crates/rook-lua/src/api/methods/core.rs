//! What Roblox's own CoreScripts call: fast flags and engine features, StarterGui's handles on the GUI they draw (docs/behavior/gui/core-scripts.md), and MemStorageService.

use crate::api::methods::{RawMethod, first, mutate};

mod core_gui;
pub(crate) mod flags;
pub(crate) mod functional_test;
mod mem_storage;
pub(crate) mod stats;
mod studio_test;
mod test_service;
mod verdicts;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            flags::native,
            core_gui::native,
            functional_test::native,
            stats::native,
            studio_test::native,
            test_service::native,
        ],
        owner,
        name,
    )
}

pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    if !matches!(owner, "LogService" | "Logger") {
        return mem_storage::luau_source(owner, name);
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
