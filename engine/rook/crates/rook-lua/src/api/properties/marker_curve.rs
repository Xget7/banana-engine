use rook_dom::InstanceId;
use rook_types::Value;

use crate::runtime::world::World;

pub(super) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    match name {
        "Length" => Some(Value::Int32(w.marker_curves.len(id) as i32)),
        _ => None,
    }
}
