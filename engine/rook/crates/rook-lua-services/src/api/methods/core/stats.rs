use crate::api::methods::warn;
use crate::services_area::SERVICES;
use mlua::Lua;
use rook_dom::InstanceId;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

mod memory;

const CAPABILITY: &str = "InternalTest";
const MEGABYTE: f64 = 1024.0 * 1024.0;

#[derive(Debug, Default)]
pub(crate) struct Stats {
    pub(crate) harmony_target: Option<i64>,
    pub(crate) saved_limit: Option<usize>,
    resident: Option<(u64, Option<f64>)>,
}

fn require_capability(lua: &Lua, method: &str) -> ApiResult<()> {
    if crate::api::methods::script_context::may_use_capability(lua) {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "The current thread cannot call '{method}' (lacking capability {CAPABILITY})"
        )))
    }
}

fn heap_mb(lua: &Lua) -> f64 {
    lua.used_memory() as f64 / MEGABYTE
}

fn resident_mb(lua: &Lua) -> Option<f64> {
    with_world(lua, |w| {
        let frame = w.scheduler.frame();
        match w.area[SERVICES].stats.resident {
            Some((cached, value)) if cached == frame => value,
            _ => {
                let value = memory::resident_bytes().map(|bytes| bytes as f64 / MEGABYTE);
                w.area[SERVICES].stats.resident = Some((frame, value));
                value
            }
        }
    })
}

fn tracking_enabled(lua: &Lua) -> bool {
    with_world(lua, |w| {
        let stats = w.dom.find_service("Stats");
        stats
            .and_then(|id| w.dom.bool_property(id, "MemoryTrackingEnabled"))
            .unwrap_or(false)
    })
}

fn categories(lua: &Lua) -> Vec<(&'static str, f64)> {
    let heap = heap_mb(lua);
    match resident_mb(lua) {
        Some(total) => vec![("LuaHeap", heap), ("Internal", (total - heap).max(0.0))],
        None => vec![("LuaHeap", heap)],
    }
}

fn get_memory_category_names(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "GetMemoryCategoryNames")?;
    if !tracking_enabled(lua) {
        warn(
            lua,
            "Stats:GetMemoryCategoryNames() returned no categories: MemoryTrackingEnabled is false"
                .into(),
        );
        return Outcome::ret(lua, Vec::<String>::new());
    }
    let names: Vec<&str> = categories(lua).into_iter().map(|(name, _)| name).collect();
    Outcome::ret(lua, names)
}

fn get_memory_usage_all(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "GetMemoryUsageMbAllCategories")?;
    if !tracking_enabled(lua) {
        warn(
            lua,
            "Stats:GetMemoryUsageMbAllCategories() returned nothing: MemoryTrackingEnabled is false"
                .into(),
        );
        return Outcome::ret(lua, Vec::<f64>::new());
    }
    let values: Vec<f64> = categories(lua)
        .into_iter()
        .map(|(_, value)| value)
        .collect();
    Outcome::ret(lua, values)
}

fn get_memory_usage_for_tag(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "DeveloperMemoryTag")?;
    let tag = crate::types::enums::item_name(lua, a.get(0), "DeveloperMemoryTag").unwrap_or("");
    if !tracking_enabled(lua) {
        warn(
            lua,
            format!(
                "Stats:GetMemoryUsageMbForTag({tag}) returned 0: MemoryTrackingEnabled is false"
            ),
        );
        return Outcome::ret(lua, 0.0);
    }
    let heap = heap_mb(lua);
    let value = match tag {
        "LuaHeap" => heap,
        "Internal" => resident_mb(lua).map_or(0.0, |total| (total - heap).max(0.0)),
        _ => 0.0,
    };
    Outcome::ret(lua, value)
}

fn get_total_memory_usage(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !tracking_enabled(lua) {
        warn(
            lua,
            "Stats:GetTotalMemoryUsageMb() returned 0: MemoryTrackingEnabled is false".into(),
        );
        return Outcome::ret(lua, 0.0);
    }
    let total = resident_mb(lua).unwrap_or_else(|| heap_mb(lua));
    Outcome::ret(lua, total)
}

fn get_harmony_quality_level(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "GetHarmonyQualityLevel")?;
    let target = with_world(lua, |w| w.area[SERVICES].stats.harmony_target);
    let level = match target {
        Some(target) if target > 0 => {
            let used = heap_mb(lua);
            let target = target as f64;
            ((1.0 - used / target).clamp(0.0, 1.0) * 100.0).round() as i64
        }
        Some(_) => 0,
        None => 100,
    };
    Outcome::ret(lua, level)
}

fn set_harmony_memory_target(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "SetHarmonyMemoryTarget")?;
    let target = a.number(0)?;
    if !target.is_finite() || target < 1.0 {
        return Err(ScriptError(
            "targetMB must be a positive whole number of megabytes".into(),
        ));
    }
    let target = target.trunc() as i64;
    let limit = usize::try_from(target)
        .ok()
        .and_then(|mb| mb.checked_mul(1024 * 1024))
        .ok_or_else(|| ScriptError("targetMB is too large".into()))?;
    let first = with_world(lua, |w| w.area[SERVICES].stats.saved_limit.is_none());
    let previous = lua
        .set_memory_limit(limit)
        .map_err(|e| ScriptError(format!("Unable to set the memory target: {e}")))?;
    with_world(lua, |w| {
        if first {
            w.area[SERVICES].stats.saved_limit = Some(previous);
        }
        w.area[SERVICES].stats.harmony_target = Some(target);
    });
    Outcome::ret(lua, ())
}

fn reset_harmony_memory_target(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "ResetHarmonyMemoryTarget")?;
    let saved = with_world(lua, |w| {
        w.area[SERVICES].stats.harmony_target = None;
        w.area[SERVICES].stats.saved_limit.take()
    });
    if let Some(limit) = saved {
        lua.set_memory_limit(limit)
            .map_err(|e| ScriptError(format!("Unable to reset the memory target: {e}")))?;
    }
    Outcome::ret(lua, ())
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Stats", "GetHarmonyQualityLevel") => get_harmony_quality_level,
        ("Stats", "GetMemoryCategoryNames") => get_memory_category_names,
        ("Stats", "GetMemoryUsageMbAllCategories") => get_memory_usage_all,
        ("Stats", "GetMemoryUsageMbForTag") => get_memory_usage_for_tag,
        ("Stats", "GetTotalMemoryUsageMb") => get_total_memory_usage,
        ("Stats", "ResetHarmonyMemoryTarget") => reset_harmony_memory_target,
        ("Stats", "SetHarmonyMemoryTarget") => set_harmony_memory_target,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{SERVICES, resident_mb};
    use crate::runtime::scheduler::Clock;
    use rook_dom::Dom;

    #[test]
    fn stats_resident_snapshot_is_local_and_expires_on_frame_advance() {
        let new_runtime = || crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let first = new_runtime();
        let second = new_runtime();
        let frame = first.world().scheduler.frame();
        first.world_mut().area[SERVICES].stats.resident = Some((frame, None));
        assert_eq!(resident_mb(first.lua()), None);
        assert!(second.world().area[SERVICES].stats.resident.is_none());
        let sample = resident_mb(second.lua());
        assert_eq!(
            second.world().area[SERVICES].stats.resident,
            Some((frame, sample))
        );
        first.world_mut().area[SERVICES].stats.resident = Some((frame, Some(42.0)));
        assert_eq!(resident_mb(first.lua()), Some(42.0));
        first.world_mut().scheduler.begin_frame();
        let next = first.world().scheduler.frame();
        assert_ne!(frame, next);
        let refreshed = resident_mb(first.lua());
        assert_eq!(
            first.world().area[SERVICES].stats.resident,
            Some((next, refreshed))
        );
        assert_eq!(
            second.world().area[SERVICES].stats.resident,
            Some((frame, sample))
        );
    }
}
