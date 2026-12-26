//! NetworkReplicator and NetworkServer members (creator-docs
//! NetworkReplicator, NetworkServer).
//!
//! Replicators are engine-managed instances: a ServerReplicator under
//! NetworkServer for each connected client, and a ClientReplicator under
//! NetworkClient on each client. Their Player association is kept in the
//! DataModel's world and cleared when the connection is torn down.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::{RawMethod, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::session_crypto::encrypt_session_string;

/// `NetworkReplicator:GetPlayer()`: the Player associated with this
/// connection (the remote client's on a ServerReplicator, the local
/// player on a ClientReplicator), or nil when it has none or the
/// replicator was torn down.
fn get_player(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let player = with_world(lua, |w| {
        if w.dom.is_destroyed(this) {
            return None;
        }
        w.network_replicators.get(&this).copied().flatten()
    });
    ret_instance(lua, player)
}

/// `NetworkServer:EncryptStringForPlayerId(toEncrypt, playerId)`: encrypts
/// `toEncrypt` with the session key of the connected player whose UserId
/// is `playerId`, or returns an empty string when no such player is
/// connected.
fn encrypt_string_for_player_id(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let plaintext = a.string(0)?;
    let player_id = a.number(1).map_err(|_| a.cast_error(1, "int64"))? as i64;
    let encrypted = with_world(lua, |w| {
        let key = w
            .dom
            .find_service("Players")
            .and_then(|players| {
                (w.dom.children(players).iter()).copied().find(|&p| {
                    w.dom.is_a(p, "Player")
                        && !w.dom.is_destroyed(p)
                        && w.dom.number_property(p, "UserId") == Some(player_id as f64)
                })
            })
            .and_then(|p| w.session_keys.get(&p).copied());
        let Some(key) = key else {
            return String::new();
        };
        let nonce = w.session_nonce;
        w.session_nonce = nonce.wrapping_add(1);
        encrypt_session_string(&key, nonce, &plaintext)
    });
    Outcome::ret(lua, encrypted)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("NetworkReplicator", "GetPlayer") => get_player,
        ("NetworkServer", "EncryptStringForPlayerId") => encrypt_string_for_player_id,
        _ => return None,
    })
}
