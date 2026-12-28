//! `SerializationService`: instance serialization to and from binary
//! `.rbxm` buffers and value serialization through the measured binary value
//! codec in [`value`] (creator-docs snapshot 2026-12-18; Studio 0.751 value
//! bytes captured 2026-12-21 in
//! `out/relay-coverage/world-batches/night1/value-binary-live`).
//!
//! Only Studio plugins and Open Cloud Luau Execution sessions may call the
//! instance methods; Rook grants `PluginOrOpenCloud` to its command bar and
//! compiled code, not ordinary game scripts. The value methods are open to
//! any script and do not yield in Rook. Instances round-trip through
//! `rook-formats`' binary serializer without journaling the created copies.

mod value;

use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_formats::Format;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::MessageType;

const CAPABILITY: &str = "PluginOrOpenCloud";

fn require_capability(lua: &Lua, method: &str) -> ApiResult<()> {
    if super::script_context::may_use_capability(lua) {
        Ok(())
    } else {
        Err(ScriptError(format!(
            "The current thread cannot call '{method}' (lacking capability {CAPABILITY})"
        )))
    }
}

fn check_class(dom: &Dom, class: &str, action: &str) -> Result<(), ScriptError> {
    let Some(info) = dom.database().class_by_name(class) else {
        return Err(ScriptError(format!(
            "SerializationService: cannot {action} unknown class \"{class}\""
        )));
    };
    if info.flags.service || info.flags.not_creatable {
        return Err(ScriptError(format!(
            "SerializationService: cannot {action} non-creatable class \"{class}\""
        )));
    }
    Ok(())
}

fn check_dom_tree(dom: &Dom, id: InstanceId) -> Result<(), ScriptError> {
    if dom.get(id).is_none() {
        return Err(ScriptError("instance no longer exists".into()));
    }
    if dom.is_destroyed(id) {
        return Err(ScriptError(
            "SerializationService: cannot serialize a destroyed instance".into(),
        ));
    }
    let class = dom.class_name(id).to_owned();
    check_class(dom, &class, "serialize")?;
    for child in dom.descendants(id) {
        let class = dom.class_name(child).to_owned();
        check_class(dom, &class, "serialize")?;
    }
    Ok(())
}

fn serialize_instances(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "SerializeInstancesAsync")?;
    let roots = a.instances(0)?;
    let data = with_world(lua, |w| -> Result<Vec<u8>, ScriptError> {
        for &id in &roots {
            check_dom_tree(&w.dom, id)?;
        }
        let (mut weak, kept) = rook_formats::from_dom_keeping(&w.dom, &roots);
        rook_formats::embed_generated_meshes(&mut weak, &w.dom)
            .and_then(|()| rook_formats::save_keeping(&weak, &kept, Format::Binary))
            .map(|saved| {
                for value in saved.unwritten {
                    w.push_log(
                        MessageType::Warning,
                        format!(
                            "Binary export omitted {}.{} of type {}",
                            value.class, value.property, value.type_name
                        ),
                    );
                }
                saved.bytes
            })
            .map_err(|error| ScriptError(format!("SerializationService: {error}")))
    })?;
    Outcome::ret(lua, LuaValue::Buffer(lua.create_buffer(&data)?))
}

fn deserialize_instances(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "DeserializeInstancesAsync")?;
    let bytes = a.buffer(0)?;
    if bytes.is_empty() {
        return Err(ScriptError("SerializationService: buffer is empty".into()));
    }
    let mut loaded = rook_formats::load_serialized(&bytes)
        .map_err(|error| ScriptError(format!("SerializationService: {error}")))?;
    let db = rook_reflection::database();
    let mut stack = loaded.dom.root().children().to_vec();
    while let Some(reference) = stack.pop() {
        let Some(instance) = loaded.dom.get_by_ref(reference) else {
            return Err(ScriptError(
                "SerializationService: invalid serialized tree".into(),
            ));
        };
        let Some(info) = db.class_by_name(&instance.class) else {
            return Err(ScriptError(format!(
                "SerializationService: cannot deserialize unknown class \"{}\"",
                instance.class
            )));
        };
        if info.flags.service || info.flags.not_creatable {
            return Err(ScriptError(format!(
                "SerializationService: cannot deserialize non-creatable class \"{}\"",
                instance.class
            )));
        }
        stack.extend_from_slice(instance.children());
    }
    let ids = with_world(lua, |w| -> Result<Vec<InstanceId>, ScriptError> {
        let was_enabled = w.dom.journal().is_enabled();
        w.dom.journal_mut().set_enabled(false);
        let result = (|| -> Result<Vec<InstanceId>, ScriptError> {
            let root = w.dom.root();
            let converted =
                rook_formats::copy_serialized_into_dom(&mut loaded.dom, &mut w.dom, root)
                    .map_err(|error| ScriptError(format!("SerializationService: {error}")))?;
            rook_formats::keep_replaced(&mut w.dom, &converted, &loaded.skipped);
            if let Some(warning) = rook_formats::unread_warning(&loaded.skipped) {
                w.push_log(MessageType::Warning, warning);
            }
            crate::runtime::area::loaded(w, &converted.top);
            for &top in &converted.top {
                w.dom.set_parent(top, None).map_err(ScriptError::from)?;
            }
            Ok(converted.top)
        })();
        w.dom.journal_mut().set_enabled(was_enabled);
        result
    })?;
    crate::api::methods::ret_instances(lua, &ids)
}

fn check_binary_format(
    lua: &Lua,
    a: &Args,
    index: usize,
    direction: value::Direction,
) -> ApiResult<()> {
    const FORMAT: &str = "SerializationFormat";
    let format = a.get(index);
    if format.is_nil() {
        return Ok(());
    }
    match crate::types::enums::item_name(lua, format, FORMAT) {
        None => Err(a.cast_error(index, FORMAT)),
        Some("Binary") => Ok(()),
        Some(name) => Err(direction.error(format!("{FORMAT}.{name} is not yet implemented"))),
    }
}

fn serialize_value(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    check_binary_format(lua, a, 1, value::Direction::Serialize)?;
    let data = value::encode(lua, a.get(0))?;
    Outcome::ret(lua, LuaValue::Buffer(lua.create_buffer(&data)?))
}

fn deserialize_value(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Buffer(buffer) = a.get(0) else {
        return Err(a.cast_error(0, "buffer"));
    };
    check_binary_format(lua, a, 1, value::Direction::Deserialize)?;
    let value = value::decode(lua, &buffer.to_vec())?;
    Outcome::ret(lua, value)
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SerializationService", "SerializeInstancesAsync") => serialize_instances,
        ("SerializationService", "DeserializeInstancesAsync") => deserialize_instances,
        ("SerializationService", "SerializeValue") => serialize_value,
        ("SerializationService", "DeserializeValue") => deserialize_value,
        _ => return None,
    })
}
