//! Values crossing between DataModels (RemoteEvent/RemoteFunction arguments).
//!
//! Following creator-docs "Remote events and callbacks" (argument limits):
//! tables are copied (no metatables; functions and other non-transferable
//! values become nil), instances arrive as the receiver's copy or nil if the
//! receiver can't see them, and datatypes are copied by value.

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_reflection::EnumId;
use rook_types::Value;

use crate::api::instance::{instance_id, push_instance};
use crate::runtime::ctx::convert::{datatype_value, to_lua};
use crate::runtime::ctx::{ApiResult, ScriptError, with_world};
use crate::types::enums::{LEnumItem, push_item};
use crate::types::user::LUser;

#[derive(Debug, Clone, PartialEq)]
pub enum NetValue {
    Nil,
    Bool(bool),
    Number(f64),
    String(Vec<u8>),
    /// A `buffer`, copied byte for byte (the receiver gets its own).
    Buffer(Vec<u8>),
    Vector3([f32; 3]),
    /// An instance, by its id in the DataModel that currently holds the value.
    Instance(InstanceId),
    EnumItem(EnumId, u32),
    User {
        id: i64,
        domain: u8,
        domain_id: i64,
    },
    Data(Value),
    Table(Vec<(NetValue, NetValue)>),
}

impl NetValue {
    /// Translate instance ids into the receiving DataModel.
    pub fn map_instances(&mut self, f: &dyn Fn(InstanceId) -> Option<InstanceId>) {
        match self {
            NetValue::Instance(id) => {
                *self = match f(*id) {
                    Some(mapped) => NetValue::Instance(mapped),
                    None => NetValue::Nil,
                };
            }
            NetValue::Table(entries) => {
                for (k, v) in entries.iter_mut() {
                    k.map_instances(f);
                    v.map_instances(f);
                }
                entries.retain(|(k, _)| *k != NetValue::Nil);
            }
            _ => {}
        }
    }
}

pub trait QueuedEvents: std::fmt::Debug + Send {
    fn take(&mut self, remote: InstanceId) -> Option<(Option<InstanceId>, Vec<NetValue>)>;
}

pub const MESSAGE_LIMIT: usize = 4 << 20;
pub const UNRELIABLE_LIMIT: usize = 1000;
const OUTBOX_LIMIT: usize = 64 << 20;

const MAX_DEPTH: u32 = 64;
const HEADER: usize = 2;
const NUMBER: usize = 9;

pub fn size_within(values: &[NetValue], limit: usize) -> Option<usize> {
    let mut left = limit;
    for value in values {
        weigh(value, 0, &mut left)?;
    }
    Some(limit - left)
}

fn weigh(value: &NetValue, depth: u32, left: &mut usize) -> Option<()> {
    *left = left.checked_sub(own_size(value))?;
    if let NetValue::Table(entries) = value {
        if depth >= MAX_DEPTH {
            return None;
        }
        for (k, v) in entries {
            weigh(k, depth + 1, left)?;
            weigh(v, depth + 1, left)?;
        }
    }
    Some(())
}

fn own_size(value: &NetValue) -> usize {
    match value {
        NetValue::Nil | NetValue::Bool(_) => 1,
        NetValue::Number(_) | NetValue::Instance(_) | NetValue::EnumItem(..) => NUMBER,
        NetValue::String(bytes) | NetValue::Buffer(bytes) => HEADER + bytes.len(),
        NetValue::Vector3(_) => 13,
        NetValue::User { .. } => 18,
        NetValue::Data(Value::NumberSequence(s)) => HEADER + 12 * s.keypoints.len(),
        NetValue::Data(Value::ColorSequence(s)) => HEADER + 16 * s.keypoints.len(),
        NetValue::Data(_) => 1 + 48,
        NetValue::Table(_) => HEADER,
    }
}

pub(crate) fn pack(lua: &Lua, values: &[LuaValue]) -> ApiResult<Vec<NetValue>> {
    let limit = with_world(lua, |w| w.message_limit);
    let mut left = limit;
    let mut above = Vec::new();
    let packed: Vec<_> = (values.iter())
        .map(|v| to_net(v, &mut above, &mut left))
        .collect::<Result<_, _>>()
        .map_err(|refused| {
            ScriptError(match refused {
                Refused::Cyclic => "tables cannot be cyclic".into(),
                Refused::TooLarge => {
                    format!("Remote payload is too large: the limit is {limit} bytes")
                }
            })
        })?;
    let waiting = with_world(lua, |w| {
        w.outbox_bytes += limit - left + std::mem::size_of::<RemoteMessage>();
        w.outbox_bytes
    });
    if waiting > OUTBOX_LIMIT.max(limit) {
        return Err(ScriptError(format!(
            "Too much remote data in one frame: the limit is {} bytes",
            OUTBOX_LIMIT.max(limit)
        )));
    }
    Ok(packed)
}

enum Refused {
    TooLarge,
    Cyclic,
}

fn to_net(
    v: &LuaValue,
    above: &mut Vec<*const std::ffi::c_void>,
    left: &mut usize,
) -> Result<NetValue, Refused> {
    let value = match v {
        LuaValue::String(s) if s.as_bytes().len() > *left => return Err(Refused::TooLarge),
        LuaValue::Buffer(b) if b.len() > *left => return Err(Refused::TooLarge),
        LuaValue::Table(t) if above.contains(&t.to_pointer()) => return Err(Refused::Cyclic),
        LuaValue::Table(t) if (above.len() as u32) < MAX_DEPTH => {
            above.push(t.to_pointer());
            let copied = table(t, above, left);
            above.pop();
            return copied;
        }
        other => plain(other),
    };
    spend(left, own_size(&value))?;
    Ok(value)
}

fn spend(left: &mut usize, bytes: usize) -> Result<(), Refused> {
    *left = left.checked_sub(bytes).ok_or(Refused::TooLarge)?;
    Ok(())
}

fn table(
    t: &mlua::Table,
    above: &mut Vec<*const std::ffi::c_void>,
    left: &mut usize,
) -> Result<NetValue, Refused> {
    spend(left, HEADER)?;
    let mut entries = Vec::new();
    let mut keep = |k: NetValue, v: &LuaValue, left: &mut usize| {
        let v = to_net(v, above, left)?;
        if k != NetValue::Nil && v != NetValue::Nil {
            entries.push((k, v));
        }
        Ok(())
    };
    if t.raw_get::<LuaValue>(1).is_ok_and(|first| !first.is_nil()) {
        for i in 1..=t.raw_len() {
            let v = t.raw_get::<LuaValue>(i).unwrap_or(LuaValue::Nil);
            if !v.is_nil() {
                spend(left, NUMBER)?;
                keep(NetValue::Number(i as f64), &v, left)?;
            }
        }
    } else {
        for (k, v) in (t.clone().pairs::<LuaValue, LuaValue>()).filter_map(Result::ok) {
            let k = match &k {
                LuaValue::Integer(_) | LuaValue::Number(_) => string_key(k.to_string()),
                LuaValue::Table(key) => string_key(Ok(format!(
                    "<Table> (table: 0x{:016x})",
                    key.to_pointer() as usize
                ))),
                LuaValue::UserData(u) if u.is::<LUser>() => NetValue::Nil,
                other => plain(other),
            };
            spend(left, own_size(&k))?;
            keep(k, &v, left)?;
        }
    }
    Ok(NetValue::Table(entries))
}

fn string_key(text: mlua::Result<String>) -> NetValue {
    text.map_or(NetValue::Nil, |text| NetValue::String(text.into_bytes()))
}

fn plain(v: &LuaValue) -> NetValue {
    match v {
        LuaValue::Boolean(b) => NetValue::Bool(*b),
        LuaValue::Integer(i) => NetValue::Number(*i as f64),
        LuaValue::Number(n) => NetValue::Number(*n),
        LuaValue::String(s) => NetValue::String(s.as_bytes().to_vec()),
        LuaValue::Vector(v) => NetValue::Vector3([v.x(), v.y(), v.z()]),
        LuaValue::Buffer(b) => NetValue::Buffer(b.to_vec()),
        LuaValue::UserData(u) => {
            if let Some(id) = instance_id(u) {
                return NetValue::Instance(id);
            }
            if let Ok(e) = u.borrow::<LEnumItem>() {
                return NetValue::EnumItem(e.enum_id, e.value);
            }
            if let Ok(user) = u.borrow::<LUser>() {
                return NetValue::User {
                    id: user.id,
                    domain: user.domain,
                    domain_id: user.domain_id,
                };
            }
            datatype_value(u).map_or(NetValue::Nil, NetValue::Data)
        }
        _ => NetValue::Nil,
    }
}

pub(crate) fn from_net(lua: &Lua, v: &NetValue) -> mlua::Result<LuaValue> {
    Ok(match v {
        NetValue::Nil => LuaValue::Nil,
        NetValue::Bool(b) => LuaValue::Boolean(*b),
        NetValue::Number(n) => LuaValue::Number(*n),
        NetValue::String(s) => LuaValue::String(lua.create_string(s)?),
        NetValue::Vector3([x, y, z]) => LuaValue::Vector(mlua::Vector::new(*x, *y, *z)),
        NetValue::Buffer(b) => LuaValue::Buffer(lua.create_buffer(b)?),
        NetValue::Instance(id) => LuaValue::UserData(push_instance(lua, *id)?),
        NetValue::EnumItem(e, value) => push_item(lua, *e, *value)?,
        &NetValue::User {
            id,
            domain,
            domain_id,
        } => LuaValue::UserData(lua.create_userdata(LUser {
            id,
            domain,
            domain_id,
        })?),
        NetValue::Data(value) => to_lua(lua, value, None)?,
        NetValue::Table(entries) => {
            let t = lua.create_table()?;
            for (k, v) in entries {
                t.raw_set(from_net(lua, k)?, from_net(lua, v)?)?;
            }
            LuaValue::Table(t)
        }
    })
}

/// What a remote call asks the session to deliver.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteKind {
    /// Client → server `OnServerEvent`.
    FireServer,
    /// Server → one client's `OnClientEvent`.
    FireClient { player: InstanceId },
    /// Server → every client's `OnClientEvent`.
    FireAllClients,
    /// Client → server `OnServerInvoke`; the reply resumes `call`.
    InvokeServer { call: u64 },
    /// Server → client `OnClientInvoke`.
    InvokeClient { player: InstanceId, call: u64 },
    /// The answer to an invoke from the other side. If `ok` is false the
    /// first argument is the error message.
    Reply { call: u64, ok: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteMessage {
    /// The remote, in the sender's DataModel (unused for replies).
    pub remote: Option<InstanceId>,
    pub kind: RemoteKind,
    pub args: Vec<NetValue>,
}
