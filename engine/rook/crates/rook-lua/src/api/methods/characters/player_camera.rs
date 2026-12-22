use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::{CFrame, Value, Vector2};

use crate::api::properties;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::{LCFrame, LVector2};

struct CameraState {
    cframe: CFrame,
    fov: f64,
    viewport: Vector2,
}

pub(super) fn get_camera_state(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let state = with_world(lua, |w| -> Result<CameraState, ScriptError> {
        let dom = &w.dom;
        let authority = dom
            .find_service("Workspace")
            .and_then(|ws| dom.enum_item_property(ws, "AuthorityMode"));
        if authority != Some("Server") {
            return Err(ScriptError(
                "GetCameraState requires Server Authority to be enabled".into(),
            ));
        }
        if w.is_client {
            if dom.local_player() != Some(this) {
                return Err(ScriptError(
                    "GetCameraState can only be called on the local player from the client".into(),
                ));
            }
            let ws = dom
                .find_service("Workspace")
                .ok_or_else(|| ScriptError("Workspace.CurrentCamera is not available".into()))?;
            let camera = dom
                .ref_property(ws, "CurrentCamera")
                .filter(|&c| dom.is_a(c, "Camera") && !dom.is_destroyed(c))
                .ok_or_else(|| ScriptError("Workspace.CurrentCamera is not available".into()))?;
            let cframe = dom
                .cframe_property(camera, "CFrame")
                .ok_or_else(|| ScriptError("Workspace.CurrentCamera is not available".into()))?;
            let fov = match properties::get(w, camera, "FieldOfView") {
                Some(Value::Float32(v)) => v as f64,
                Some(Value::Float64(v)) => v,
                _ => dom
                    .float_property(camera, "FieldOfView")
                    .unwrap_or(70.0)
                    .clamp(1.0, 120.0) as f64,
            };
            let viewport = match properties::get(w, camera, "ViewportSize") {
                Some(Value::Vector2(v)) => v,
                _ => {
                    let size = dom
                        .vector2_property(camera, "ViewportSize")
                        .unwrap_or_default();
                    if size.x() > 0.0 && size.y() > 0.0 {
                        size
                    } else {
                        Vector2::ONE
                    }
                }
            };
            Ok(CameraState {
                cframe,
                fov,
                viewport,
            })
        } else {
            Err(ScriptError(
                "Player:GetCameraState() is not available on the server because Rook does not replicate client camera state".into(),
            ))
        }
    })?;
    let table = lua.create_table()?;
    table.set("CFrame", LCFrame(state.cframe))?;
    table.set("FieldOfView", state.fov)?;
    table.set("ViewportSize", LVector2(state.viewport))?;
    Outcome::ret(lua, table)
}
