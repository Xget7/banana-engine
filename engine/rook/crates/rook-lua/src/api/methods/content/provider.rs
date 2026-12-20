use mlua::{Lua, Value as LuaValue};
use rook_content::ContentRef;
use rook_dom::InstanceId;

use super::RawMethod;
use super::preload::status_changed;
use crate::api::signal::LSignal;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKind;
use crate::types::enums::named_item;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ContentProvider", "GetAssetFetchStatus") => get_asset_fetch_status,
        ("ContentProvider", "GetAssetFetchStatusChangedSignal") => {
            get_asset_fetch_status_changed_signal
        }
        ("ContentProvider", "ListEncryptedAssets") => list_encrypted_assets,
        ("ContentProvider", "RegisterDefaultEncryptionKey") => register_default_encryption_key,
        ("ContentProvider", "RegisterDefaultSessionKey") => register_default_session_key,
        ("ContentProvider", "RegisterEncryptedAsset") => register_encrypted_asset,
        ("ContentProvider", "RegisterSessionEncryptedAsset") => register_session_encrypted_asset,
        ("ContentProvider", "UnregisterDefaultEncryptionKey") => unregister_default_encryption_key,
        ("ContentProvider", "UnregisterEncryptedAsset") => unregister_encrypted_asset,
        ("ContentProvider", "Preload") => preload,
        _ => return None,
    })
}

fn content_id(a: &Args, i: usize) -> ApiResult<String> {
    match a.get(i) {
        LuaValue::String(s) => Ok(s.to_string_lossy()),
        _ => Err(a.cast_error(i, "ContentId")),
    }
}

fn asset_id(a: &Args, i: usize) -> ApiResult<String> {
    let text = content_id(a, i)?;
    match ContentRef::parse(&text) {
        Some(ContentRef::Asset { .. } | ContentRef::AssetVersion(_)) => Ok(text),
        _ => Err(ScriptError(format!("{text} is not a valid asset ID"))),
    }
}

fn session_key(lua: &Lua, encrypted: &str) -> ApiResult<String> {
    with_world(lua, |w| w.session_key)
        .and_then(|key| crate::session_crypto::decrypt_session_string(&key, encrypted))
        .ok_or_else(|| ScriptError("The session key could not be decrypted".into()))
}

fn get_asset_fetch_status(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = content_id(a, 0)?;
    let status = with_world(lua, |w| w.content.status(&text));
    Outcome::ret(lua, named_item(lua, "AssetFetchStatus", status.name())?)
}

fn get_asset_fetch_status_changed_signal(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let text = content_id(a, 0)?;
    Outcome::ret(
        lua,
        LSignal {
            instance: this,
            kind: SignalKind::ContentFetchStatus(text),
        },
    )
}

fn list_encrypted_assets(lua: &Lua, _this: InstanceId, _a: &Args) -> ApiResult<Outcome> {
    let assets: Vec<String> = with_world(lua, |w| w.content.encrypted.keys().cloned().collect());
    let list = lua.create_table()?;
    for (i, asset) in assets.into_iter().enumerate() {
        list.set(i + 1, asset)?;
    }
    Outcome::ret(lua, list)
}

fn register_default_encryption_key(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    with_world(lua, |w| w.content.default_key = Some(key));
    Outcome::ret(lua, ())
}

fn unregister_default_encryption_key(
    lua: &Lua,
    _this: InstanceId,
    _a: &Args,
) -> ApiResult<Outcome> {
    with_world(lua, |w| w.content.default_key = None);
    Outcome::ret(lua, ())
}

fn register_default_session_key(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let encrypted = a.string(0)?;
    let key = session_key(lua, &encrypted)?;
    with_world(lua, |w| w.content.default_key = Some(key));
    Outcome::ret(lua, ())
}

fn register_encrypted_asset(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let asset = asset_id(a, 0)?;
    let key = a.string(1)?;
    with_world(lua, |w| _ = w.content.encrypted.insert(asset, key));
    Outcome::ret(lua, ())
}

fn register_session_encrypted_asset(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let asset = asset_id(a, 0)?;
    let encrypted = a.string(1)?;
    let key = session_key(lua, &encrypted)?;
    with_world(lua, |w| _ = w.content.encrypted.insert(asset, key));
    Outcome::ret(lua, ())
}

fn unregister_encrypted_asset(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let asset = content_id(a, 0)?;
    with_world(lua, |w| _ = w.content.encrypted.remove(&asset));
    Outcome::ret(lua, ())
}

fn preload(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = content_id(a, 0)?;
    let change = with_world(lua, |w| w.content.preload(text.clone()));
    if let Some(status) = change {
        status_changed(lua, &text, status);
    }
    Outcome::ret(lua, ())
}
