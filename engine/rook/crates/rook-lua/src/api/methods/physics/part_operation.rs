use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

const COPIED: [&str; 10] = [
    "ChildData",
    "ChildData2",
    "Content",
    "InitialSize",
    "MeshData",
    "MeshData2",
    "PhysicalConfigData",
    "PhysicsData",
    "SmoothingAngle",
    "TriangleCount",
];

#[allow(
    clippy::disallowed_methods,
    reason = "SubstituteGeometry copies the source's raw geometry Values (content, mesh, child and collision blobs, initial size, size and triangle count) onto the receiver"
)]
fn substitute_geometry(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.is_empty() {
        return Err(a.missing(0));
    }
    let source = a.object_of(lua, 0, "PartOperation")?;
    if let Some(source) = source.filter(|&source| source != this) {
        mutate(lua, |w| {
            for name in COPIED {
                if let Some(value) = w.dom.property_by_name(source, name) {
                    w.dom.set_property_by_name(this, name, value)?;
                }
            }
            if let Some(size) = w
                .dom
                .vector3_property(source, "InitialSize")
                .or_else(|| w.dom.vector3_property(source, "Size"))
            {
                w.dom.set_property_by_name(
                    this,
                    "Size",
                    Value::Vector3(rook_types::Vector3(size)),
                )?;
            }
            for name in ["Mass", "AssemblyMass", "SmoothingAngle"] {
                if let Some(property) = w.dom.property_id(this, name) {
                    w.dom.report_property(this, property);
                }
            }
            Ok(())
        })?;
    }
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("PartOperation", "SubstituteGeometry") => Some(substitute_geometry),
        _ => None,
    }
}
