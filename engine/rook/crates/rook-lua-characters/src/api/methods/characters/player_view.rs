//! PlayerViewService's device camera lookup
//! (docs/behavior/characters/players.md).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::CFrame;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LCFrame;

/// `PlayerViewService:GetDeviceCameraCFrame(player)`: a world-space CFrame
/// looking at the player's character from their device camera, or
/// `CFrame.identity` when no device camera information is available. Rook has
/// no device camera feed, so every Player on a client reads identity.
pub(super) fn get_device_camera_cframe(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let player = a.opt_instance(0)?;
    with_world(lua, |w| {
        if !w.is_client {
            return Err(ScriptError(
                "GetDeviceCameraCFrame must be called from the client".into(),
            ));
        }
        if !player.is_some_and(|p| w.dom.is_a(p, "Player")) {
            return Err(ScriptError("No player specified".into()));
        }
        Ok(())
    })?;
    Outcome::ret(lua, LCFrame(CFrame::IDENTITY))
}
