//! `UniqueIdLookupService:GetOrCreateUniqueIdRemoteCommand` (creator-docs
//! snapshot 2026-12-18): reads or creates the RFC-4122-form UniqueId of an
//! instance and, when it had none, of its descendants lacking one.
//!
//! UniqueId stays a non-scriptable, RobloxScript-read property; the
//! service method is the game-script entry point. Generated ids use
//! `rbx_types::UniqueId`'s 32-digit lowercase hexadecimal Display form and
//! are stored on the instance's UniqueId property without journaling, as
//! loaded place ids are.

use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;

const CAPABILITY: &str = "RemoteCommand";

fn remote_command_service_supported() -> bool {
    false
}

fn require_capability(method: &str) -> ApiResult<()> {
    if remote_command_service_supported() {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "The current thread cannot call '{method}' (lacking capability {CAPABILITY})"
        )))
    }
}

fn unique_id_of(w: &World, id: InstanceId) -> Option<rbx_types::UniqueId> {
    let property = w.dom.property_id(id, "UniqueId")?;
    match w.dom.property(id, property) {
        Some(Value::UniqueId(uid)) if !uid.is_nil() => Some(uid),
        _ => None,
    }
}

fn store_unique_id(w: &mut World, id: InstanceId, uid: rbx_types::UniqueId) {
    if let Some(property) = w.dom.property_id(id, "UniqueId") {
        w.dom.load_property(id, property, Value::UniqueId(uid));
    }
}

fn get_or_create_remote(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability("GetOrCreateUniqueIdRemoteCommand")?;
    let target = a.instance(0)?;
    let text = with_world(lua, |w| -> Result<String, ScriptError> {
        if w.dom.get(target).is_none() {
            return Err(ScriptError("instance no longer exists".into()));
        }
        if let Some(uid) = unique_id_of(w, target) {
            return Ok(uid.to_string());
        }
        let mut ids = vec![target];
        ids.extend(w.dom.descendants(target));
        let mut root = None;
        for id in ids {
            if w.dom.property_id(id, "UniqueId").is_none() {
                continue;
            }
            let uid = match unique_id_of(w, id) {
                Some(uid) => uid,
                None => {
                    let uid = rbx_types::UniqueId::now().map_err(|error| {
                        ScriptError(format!("Unable to generate UniqueId: {error}"))
                    })?;
                    store_unique_id(w, id, uid);
                    uid
                }
            };
            if id == target {
                root = Some(uid);
            }
        }
        root.map(|uid| uid.to_string())
            .ok_or_else(|| ScriptError("Instance has no UniqueId property".into()))
    })?;
    Outcome::ret(lua, text)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("UniqueIdLookupService", "GetOrCreateUniqueIdRemoteCommand") => get_or_create_remote,
        _ => return None,
    })
}
