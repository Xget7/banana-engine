//! RotationCurve.Length: the number of keys, read from the curve's runtime
//! state (`crate::api::methods::animation::rotation_curve`). Writing Length
//! is left to the stored property: the keys do not change, so a later read
//! still reports their count (Inference: Creator Hub documents the property
//! as ReadWrite without saying what a write does).

use rook_dom::InstanceId;
use rook_types::Value;

use crate::runtime::world::World;

pub(super) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    match name {
        "Length" => Some(Value::Int32(w.rotation_curves.len(id) as i32)),
        _ => None,
    }
}
