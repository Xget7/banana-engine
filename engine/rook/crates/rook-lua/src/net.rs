//! Values crossing between DataModels (RemoteEvent/RemoteFunction arguments).
//!
//! Following creator-docs "Remote events and callbacks" (argument limits):
//! tables are copied (no metatables; functions and other non-transferable
//! values become nil), instances arrive as the receiver's copy or nil if the
//! receiver can't see them, and datatypes are copied by value. Mixed tables
//! keep their entries but Roblox's exact key conversion rules are
//! Inference.

use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_reflection::EnumId;
use rook_types::Value;

use crate::api::instance::{LuaInstance, push_instance};
use crate::runtime::ctx::convert::{datatype_value, to_lua};
use crate::runtime::ctx::{ApiResult, ScriptError, with_world};
use crate::types::enums::{LEnumItem, push_item};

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
        NetValue::Data(Value::NumberSequence(s)) => HEADER + 12 * s.keypoints.len(),
        NetValue::Data(Value::ColorSequence(s)) => HEADER + 16 * s.keypoints.len(),
        NetValue::Data(_) => 1 + 48,
        NetValue::Table(_) => HEADER,
    }
}

pub(crate) fn pack(lua: &Lua, values: &[LuaValue]) -> ApiResult<Vec<NetValue>> {
    let limit = with_world(lua, |w| w.message_limit);
    let mut left = limit;
    let packed: Vec<_> = (values.iter())
        .map(|v| to_net(v, 0, &mut left))
        .collect::<Option<_>>()
        .ok_or_else(|| {
            ScriptError(format!(
                "Remote payload is too large: the limit is {limit} bytes"
            ))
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

fn to_net(v: &LuaValue, depth: u32, left: &mut usize) -> Option<NetValue> {
    let value = match v {
        LuaValue::String(s) if s.as_bytes().len() > *left => return None,
        LuaValue::Buffer(b) if b.len() > *left => return None,
        LuaValue::Table(t) if depth < MAX_DEPTH => return table(t, depth, left),
        other => plain(other),
    };
    *left = left.checked_sub(own_size(&value))?;
    Some(value)
}

fn table(t: &mlua::Table, depth: u32, left: &mut usize) -> Option<NetValue> {
    *left = left.checked_sub(HEADER)?;
    let mut entries = Vec::new();
    for (k, v) in (t.clone().pairs::<LuaValue, LuaValue>()).filter_map(Result::ok) {
        let k = to_net(&k, depth + 1, left)?;
        let v = to_net(&v, depth + 1, left)?;
        if k != NetValue::Nil && v != NetValue::Nil {
            entries.push((k, v));
        }
    }
    Some(NetValue::Table(entries))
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
            if let Ok(i) = u.borrow::<LuaInstance>() {
                return NetValue::Instance(i.0);
            }
            if let Ok(e) = u.borrow::<LEnumItem>() {
                return NetValue::EnumItem(e.enum_id, e.value);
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
