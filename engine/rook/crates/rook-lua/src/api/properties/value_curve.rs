use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::methods::animation::value_curve::curve_type;
use crate::runtime::world::World;

pub(super) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    match name {
        "Length" => Some(Value::Int32(w.value_curves.len(id) as i32)),
        "ValueType" => Some(Value::String(curve_type(w.value_curves.get(id)).into())),
        _ => None,
    }
}
