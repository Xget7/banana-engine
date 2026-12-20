//! PlayerViewService's device camera lookup (creator-docs
//! PlayerViewService:GetDeviceCameraCFrame).

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::CFrame;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::types::LCFrame;

/// `PlayerViewService:GetDeviceCameraCFrame(player?)`: a world-space CFrame
/// looking at the player's character from their device camera, or
/// `CFrame.identity` when no device camera information is available
/// (non-mobile, camera off, or a session without a device camera). Rook has
/// no device camera feed, so every valid call reads identity; an optional
/// non-Player instance is refused as the typed `Player?` parameter.
pub(super) fn get_device_camera_cframe(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if let Some(player) = a.opt_instance(0)? {
        let is_player = with_world(lua, |w| w.dom.is_a(player, "Player"));
        if !is_player {
            return Err(a.wrong(0, "Player"));
        }
    }
    Outcome::ret(lua, LCFrame(CFrame::IDENTITY))
}
