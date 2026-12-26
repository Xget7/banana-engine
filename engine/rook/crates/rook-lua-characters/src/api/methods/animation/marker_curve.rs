use crate::characters_area::AT;
use mlua::{Lua, Table};
use rook_dom::InstanceId;
use rustc_hash::FxHashMap;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

const MAX_MARKER_LENGTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Marker {
    pub(crate) time: f64,
    pub(crate) value: String,
}

#[derive(Debug, Default)]
pub(crate) struct MarkerCurves {
    markers: FxHashMap<InstanceId, Vec<Marker>>,
}

impl MarkerCurves {
    pub(crate) fn get(&self, curve: InstanceId) -> &[Marker] {
        self.markers.get(&curve).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn len(&self, curve: InstanceId) -> usize {
        self.markers.get(&curve).map_or(0, Vec::len)
    }

    fn markers_mut(&mut self, curve: InstanceId) -> &mut Vec<Marker> {
        self.markers.entry(curve).or_default()
    }

    fn keep(&mut self, curve: InstanceId, markers: Vec<Marker>) {
        if markers.is_empty() {
            self.markers.remove(&curve);
        } else {
            self.markers.insert(curve, markers);
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.markers.remove(&id);
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("MarkerCurve", "GetMarkerAtIndex") => get_marker_at_index,
        ("MarkerCurve", "GetMarkers") => get_markers,
        ("MarkerCurve", "InsertMarkerAtTime") => insert_marker_at_time,
        ("MarkerCurve", "RemoveMarkerAtIndex") => remove_marker_at_index,
        _ => return None,
    })
}

fn index_arg(a: &Args, i: usize) -> ApiResult<i32> {
    Ok(rook_types::int32(a.number(i)?.round()))
}

fn marker_table(lua: &Lua, marker: &Marker) -> mlua::Result<Table> {
    let table = lua.create_table_with_capacity(0, 2)?;
    table.raw_set("Time", marker.time)?;
    table.raw_set("Value", marker.value.as_str())?;
    Ok(table)
}

fn get_marker_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let index = index_arg(a, 0)?;
    let marker = with_world(lua, |w| {
        let markers = w.area[AT].marker_curves.get(this);
        if index < 1 || index as usize > markers.len() {
            return None;
        }
        Some(markers[index as usize - 1].clone())
    });
    let Some(marker) = marker else {
        return Err(ScriptError("MarkerCurve index is out of range".into()));
    };
    Outcome::ret(lua, marker_table(lua, &marker)?)
}

fn get_markers(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let markers = with_world(lua, |w| w.area[AT].marker_curves.get(this).to_vec());
    let table = lua.create_table_with_capacity(markers.len(), 0)?;
    for (index, marker) in markers.iter().enumerate() {
        table.raw_set(index + 1, marker_table(lua, marker)?)?;
    }
    Outcome::ret(lua, table)
}

fn insert_marker_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    if !time.is_finite() {
        return Err(ScriptError(
            "MarkerCurve:InsertMarkerAtTime time must be finite".into(),
        ));
    }
    let value = a.string(1)?;
    if value.len() > MAX_MARKER_LENGTH {
        return Err(ScriptError(format!(
            "MarkerCurve:InsertMarkerAtTime marker is longer than {MAX_MARKER_LENGTH} characters"
        )));
    }
    if !value.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err(ScriptError(
            "MarkerCurve:InsertMarkerAtTime marker must only contain printable characters".into(),
        ));
    }
    let (added, index) = with_world(lua, |w| {
        let markers = w.area[AT].marker_curves.markers_mut(this);
        let at = markers.partition_point(|m| m.time < time);
        if markers.get(at).is_some_and(|m| m.time == time) {
            markers[at] = Marker { time, value };
            (false, at)
        } else {
            markers.insert(at, Marker { time, value });
            (true, at)
        }
    });
    let table = lua.create_table_with_capacity(2, 0)?;
    table.raw_set(1, added)?;
    table.raw_set(2, index)?;
    Outcome::ret(lua, table)
}

fn remove_marker_at_index(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let start = index_arg(a, 0)?;
    let count = match a.opt_number(1)? {
        Some(n) => rook_types::int32(n),
        None => 1,
    };
    if start < 1 {
        return Err(ScriptError(
            "Invalid argument provided: startingIndex.".into(),
        ));
    }
    let removed = with_world(lua, |w| {
        let len = w.area[AT].marker_curves.len(this);
        if start as usize > len || count < 1 {
            return 0;
        }
        let from = start as usize - 1;
        let to = (from + count as usize).min(len);
        let mut markers = w.area[AT].marker_curves.get(this).to_vec();
        markers.drain(from..to);
        w.area[AT].marker_curves.keep(this, markers);
        to - from
    });
    Outcome::ret(lua, removed as i32)
}
