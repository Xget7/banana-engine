use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, mutate};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError};

const COPIED: [&str; 10] = [
    "ChildData",
    "ChildData2",
    "Content",
    "InitialSize",
    "MeshData",
    "MeshData2",
    "PhysicalConfigData",
    "PhysicsData",
    "Size",
    "TriangleCount",
];

#[allow(
    clippy::disallowed_methods,
    reason = "SubstituteGeometry copies the source's raw geometry Values (content, mesh, child and collision blobs, initial size, size and triangle count) onto the receiver"
)]
fn substitute_geometry(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(source) = a.object_of(lua, 0, "PartOperation")? else {
        return Err(ScriptError(
            "Parameter 1 must be PartOperation in SubstituteGeometry.".into(),
        ));
    };
    if source != this {
        mutate(lua, |w| {
            for name in COPIED {
                if let Some(value) = w.dom.property_by_name(source, name) {
                    w.dom.set_property_by_name(this, name, value)?;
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
