use mlua::{Lua, MetaMethod, UserData, UserDataFields, UserDataMethods, UserDataRef};
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, ScriptError, api_ret, with_world};
use crate::runtime::world::World;
use crate::types::enums::enum_item;
use crate::types::members::{Wording, add_unknown};
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};

const EXPERIENCE_DOMAIN: u32 = 1;
const INT64_LIMIT: f64 = 9_223_372_036_854_775_808.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LUser {
    pub(crate) id: i64,
    pub(crate) domain: u8,
    pub(crate) domain_id: i64,
}

impl LUser {
    fn in_experience(w: &World, id: i64) -> Self {
        Self {
            id,
            domain: EXPERIENCE_DOMAIN as u8,
            domain_id: id_property(w, w.dom.root(), "GameId"),
        }
    }

    pub(crate) fn id(&self) -> i64 {
        self.id
    }

    pub(crate) fn of_player(w: &World, player: InstanceId) -> Option<Self> {
        w.dom
            .is_a(player, "Player")
            .then(|| Self::in_experience(w, id_property(w, player, "UserId")))
    }
}

fn id_property(w: &World, instance: InstanceId, name: &str) -> i64 {
    w.dom.number_property(instance, name).unwrap_or(0.0) as i64
}

impl LUser {
    fn encode(&self) -> String {
        let mut bytes = [0; 17];
        bytes[0] = self.domain;
        bytes[1..9].copy_from_slice(&self.domain_id.to_be_bytes());
        bytes[9..].copy_from_slice(&self.id.to_be_bytes());
        format!("U1.{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    fn decode(text: &str) -> ApiResult<Self> {
        let payload = text
            .strip_prefix("U1.")
            .filter(|v| !v.is_empty())
            .ok_or_else(|| ScriptError("User string is missing required prefix".into()))?;
        let invalid = || ScriptError("User string has invalid payload length".into());
        if !matches!(payload.len(), 23 | 24) {
            return Err(invalid());
        }
        let engine = if payload.ends_with('=') {
            URL_SAFE
        } else {
            URL_SAFE_NO_PAD
        };
        let mut bytes = [0; 17];
        if engine
            .decode_slice(payload, &mut bytes)
            .map_err(|_| invalid())?
            != bytes.len()
        {
            return Err(invalid());
        }
        if !matches!(bytes[0], 1 | 3) {
            return Err(ScriptError("User string has invalid domain type".into()));
        }
        Ok(Self {
            domain: bytes[0],
            domain_id: i64::from_be_bytes(bytes[1..9].try_into().unwrap()),
            id: i64::from_be_bytes(bytes[9..].try_into().unwrap()),
        })
    }
}

impl UserData for LUser {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "User");
        f.add_field_method_get("Id", |_, t| Ok(t.id as f64));
        f.add_field_method_get("DomainId", |_, t| Ok(t.domain_id as f64));
        f.add_field_method_get("DomainType", |lua, t| {
            enum_item(lua, "DomainType", u32::from(t.domain))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        add_unknown(m, "User", Wording::Plain);
        m.add_method("ToString", |_, t, ()| Ok(t.encode()));
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(*t == *o));
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| Ok(t.encode()));
    }
}

fn from_id(lua: &Lua, args: &Args) -> ApiResult<LUser> {
    let id = args.number(0)?.trunc();
    if !(-INT64_LIMIT..INT64_LIMIT).contains(&id) {
        return Err(ScriptError(
            "User.fromId expects a finite int64 user ID".into(),
        ));
    }
    Ok(with_world(lua, |w| LUser::in_experience(w, id as i64)))
}

pub fn install(lua: &Lua) -> mlua::Result<()> {
    let user = lua.create_table()?;
    user.set(
        "fromId",
        api_ret(lua, |lua, args| from_id(lua, &Args::new(args, "fromId")))?,
    )?;
    user.set(
        "fromString",
        api_ret(lua, |_, args| {
            LUser::decode(&Args::new(args, "fromString").string(0)?)
        })?,
    )?;
    lua.globals().set("User", user)
}
