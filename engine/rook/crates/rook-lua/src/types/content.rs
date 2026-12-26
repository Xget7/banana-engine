//! Content: what modern asset properties (`ImageContent`, `AudioContent`,
//! `MouseIconContent`...) hold, a URI or an object, and the global
//! `Content` table that makes one. Measured in Studio 0.747: conformance
//! scripting/content.

use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rbx_types::ContentType;
pub(crate) use rook_dom::content_object_id as object_id;
use rook_dom::{
    InstanceId, OPAQUE_CONTENT_PREFIX, content_object_id, generated_content_id, object_ref,
};
use rook_types::Content;

use crate::runtime::ctx::args::{format_number, number_of, type_name};
use crate::runtime::ctx::with_world;
use crate::types::enums::enum_item;
use crate::types::err;
use crate::types::members::{Wording, not_a_member};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LContent(pub Content);

impl LContent {
    /// An empty URI is no content, as Studio shows it.
    pub(crate) fn new(c: Content) -> Self {
        match c.as_uri() {
            Some("") => Self(Content::none()),
            Some(uri) if generated_content_id(uri).is_some() => Self(Content::none()),
            _ => Self(c),
        }
    }

    fn opaque(&self) -> bool {
        self.0
            .as_uri()
            .is_some_and(|uri| uri.starts_with(OPAQUE_CONTENT_PREFIX))
    }

    /// `Enum.ContentSourceType`'s value for this content.
    fn source_type(&self) -> (u32, &'static str) {
        if self.opaque() {
            return (3, "Opaque");
        }
        match self.0.value() {
            ContentType::Uri(_) => (1, "Uri"),
            ContentType::Object(_) => (2, "Object"),
            _ => (0, "None"),
        }
    }

    /// The Rook instance an object content refers to; file referents name
    /// no Rook instance.
    pub(crate) fn instance(&self) -> Option<InstanceId> {
        if self.opaque() {
            return None;
        }
        self.0.as_object().and_then(|r| content_object_id(&r))
    }

    /// The object this content holds, if it is a live Rook instance.
    fn object(&self, lua: &Lua) -> LuaValue {
        let Some(id) = self.instance() else {
            return LuaValue::Nil;
        };
        if !with_world(lua, |w| w.dom.get(id).is_some()) {
            return LuaValue::Nil;
        }
        match crate::api::instance::push_instance(lua, id) {
            Ok(ud) => LuaValue::UserData(ud),
            Err(_) => LuaValue::Nil,
        }
    }

    fn object_class(&self, lua: &Lua) -> Option<String> {
        let id = self.instance()?;
        with_world(lua, |w| {
            w.dom.get(id).map(|_| w.dom.class_name(id).to_owned())
        })
    }
}

const MEMBERS: [&str; 3] = ["SourceType", "Uri", "Object"];

impl UserData for LContent {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "Content");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(
            MetaMethod::Eq,
            |_, t, o: UserDataRef<LContent>| Ok(*t == *o),
        );
        m.add_meta_method(MetaMethod::ToString, |lua, t, ()| {
            let (_, source) = t.source_type();
            if t.opaque() {
                return Ok(format!("Content{{SourceType={source}}}"));
            }
            Ok(match t.0.value() {
                ContentType::Uri(uri) => format!("Content{{SourceType={source}, Uri={uri}}}"),
                ContentType::Object(_) => format!(
                    "Content{{SourceType={source}, Object={}}}",
                    t.object_class(lua).unwrap_or_else(|| "nil".into())
                ),
                _ => format!("Content{{SourceType={source}}}"),
            })
        });
        m.add_meta_method(MetaMethod::Index, |lua, t, key: LuaValue| {
            let LuaValue::String(name) = &key else {
                return Err(not_a_member(&key, "Content", Wording::Plain));
            };
            match &*name.to_str()? {
                "SourceType" => enum_item(lua, "ContentSourceType", t.source_type().0),
                "Uri" => Ok(if t.opaque() {
                    LuaValue::Nil
                } else {
                    match t.0.as_uri() {
                        Some(uri) => LuaValue::String(lua.create_string(uri)?),
                        None => LuaValue::Nil,
                    }
                }),
                "Object" => Ok(t.object(lua)),
                _ => Err(not_a_member(&key, "Content", Wording::Plain)),
            }
        });
        m.add_meta_method(
            MetaMethod::NewIndex,
            |_, _, (key, _): (mlua::LuaString, LuaValue)| -> mlua::Result<()> {
                let key = key.to_string_lossy();
                Err(err(if MEMBERS.contains(&key.as_str()) {
                    format!("{key} member of Content is read-only and cannot be assigned to")
                } else {
                    // Inference: unknown members read as they do on lookup.
                    format!("{key} is not a valid member of Content")
                }))
            },
        );
    }
}

/// The one argument a constructor takes: any other count is refused before
/// its type is looked at.
fn one_arg(args: MultiValue) -> mlua::Result<LuaValue> {
    let mut args = args.into_vec();
    if args.len() != 1 {
        return Err(err("Invalid number of arguments."));
    }
    Ok(args.remove(0))
}

fn wrong(name: &str, expected: &str, got: &LuaValue) -> mlua::Error {
    err(format!(
        "invalid argument #1 to '{name}' ({expected} expected, got {})",
        type_name(got)
    ))
}

/// `Content.fromAssetId`'s id: rounded half away from zero, then made a
/// 64-bit integer. Measured: 2^63 wraps to the lowest one and ids beyond
/// it become 0. Inference: anything past 2^63 is "beyond" (Studio gave 0
/// for 1e19, and no double lies between the two that a script could test
/// cheaply).
fn asset_id(n: f64) -> i64 {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    let n = n.round();
    if n.abs() > LIMIT {
        0
    } else if n == LIMIT {
        i64::MIN
    } else {
        n as i64
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let t = lua.create_table()?;
    t.set(
        "fromUri",
        lua.create_function(|_, args: MultiValue| {
            let v = one_arg(args)?;
            let uri = match &v {
                LuaValue::String(s) => s.to_string_lossy(),
                LuaValue::Integer(_) | LuaValue::Number(_) => {
                    format_number(number_of(&v).unwrap_or_default())
                }
                _ => return Err(wrong("fromUri", "string", &v)),
            };
            Ok(LContent::new(Content::from_uri(uri)))
        })?,
    )?;
    t.set(
        "fromAssetId",
        lua.create_function(|_, args: MultiValue| {
            let v = one_arg(args)?;
            let n = number_of(&v).ok_or_else(|| wrong("fromAssetId", "number", &v))?;
            if !n.is_finite() {
                return Err(err("Invalid id. Expected a finite value."));
            }
            Ok(LContent(Content::from_uri(format!(
                "rbxassetid://{}",
                asset_id(n)
            ))))
        })?,
    )?;
    t.set(
        "fromObject",
        lua.create_function(|lua, args: MultiValue| -> mlua::Result<LContent> {
            let v = one_arg(args)?;
            match &v {
                LuaValue::Nil => Err(err("Expected Object, got nil.")),
                LuaValue::UserData(ud) => {
                    let Some(id) = crate::api::instance::instance_id(ud) else {
                        return Err(wrong("fromObject", "Object", &v));
                    };
                    let editable = with_world(lua, |w| {
                        w.dom.get(id).is_some()
                            && (w.dom.is_a(id, "EditableMesh") || w.dom.is_a(id, "EditableImage"))
                    });
                    if editable {
                        Ok(LContent(Content::from_referent(object_ref(id))))
                    } else {
                        Err(wrong("fromObject", "Object", &v))
                    }
                }
                v => Err(wrong("fromObject", "Object", v)),
            }
        })?,
    )?;
    t.set("none", LContent(Content::none()))?;
    t.set_readonly(true);
    lua.globals().set("Content", t)
}

#[cfg(test)]
mod tests {
    use super::asset_id;

    #[test]
    fn asset_ids_round_and_wrap_as_studio() {
        assert_eq!(asset_id(4.5), 5);
        assert_eq!(asset_id(-0.5), -1);
        assert_eq!(asset_id(2f64.powi(63)), i64::MIN);
        assert_eq!(asset_id(-(2f64.powi(63))), i64::MIN);
        assert_eq!(asset_id(1e19), 0);
        assert_eq!(asset_id(-1e20), 0);
    }
}
