//! Text filtering: `TextService:FilterStringAsync` and its
//! TextFilterResult, and Chat's older filtering members. With no endpoint
//! for the `textfilter` domain ([`super::requests`]) text passes through
//! unchanged: a local session has no one to filter for. Roblox filters
//! through a service of its own with no public API, so the request is
//! Rook's (`docs/design/web-endpoints.md`).

use mlua::{IntoLuaMulti, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use serde_json::json;

use super::RawMethod;
use super::requests::{self as web, WebRequest};
use crate::api::instance::push_instance;
use crate::api::scripts::caller_is_core;
use crate::runtime::ctx::args::{Args, cast_error};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::World;
use crate::services_area::SERVICES;

/// A text as filtered for chat between users, and for everyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Filtered {
    chat: String,
    broadcast: String,
}

impl Filtered {
    fn unchanged(text: String) -> Self {
        Self {
            chat: text.clone(),
            broadcast: text,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Translated {
    pub source: InstanceId,
    filtered: Filtered,
    locales: Vec<String>,
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TextService", "FilterStringAsync") => filter_string,
        ("TextService", "FilterAndTranslateStringAsync") => filter_and_translate,
        ("TextFilterTranslatedResult", "GetTranslationForLocale") => translation_for_locale,
        ("TextFilterTranslatedResult", "GetTranslations") => translations,
        ("TextFilterResult", "GetChatForUserAsync") => |l, t, _| result(l, t, false),
        ("TextFilterResult", "GetNonChatStringForUserAsync") => |l, t, _| result(l, t, false),
        ("TextFilterResult", "GetNonChatStringForBroadcastAsync") => |l, t, _| result(l, t, true),
        ("Chat", "FilterStringAsync") => |l, _, a| chat_filter(l, a, false),
        ("Chat", "FilterStringForBroadcast") => |l, _, a| chat_filter(l, a, true),
        _ => return None,
    })
}

/// Filter `text` from `user` and answer with what `answer` makes of it.
fn filter(
    lua: &Lua,
    text: String,
    user: i64,
    context: &str,
    answer: impl FnOnce(&Lua, Filtered) -> mlua::Result<mlua::MultiValue> + Send + 'static,
) -> ApiResult<Outcome> {
    let Some(url) = web::url(lua, "textfilter", "/v1/filter-text") else {
        return Ok(Outcome::Return(answer(lua, Filtered::unchanged(text))?));
    };
    let body = json!({ "text": text, "userId": user, "context": context });
    web::call(
        lua,
        WebRequest::post_json(url, &body),
        Box::new(move |lua, reply| {
            let json = web::json(reply)?;
            let field = |name: &str| json[name].as_str().map(str::to_owned);
            let filtered = Filtered {
                chat: field("chat").ok_or("no chat in the answer")?,
                broadcast: field("broadcast").ok_or("no broadcast in the answer")?,
            };
            answer(lua, filtered).map_err(|e| e.to_string())
        }),
    )
}

/// `FilterStringAsync(text, fromUserId, context)`: a TextFilterResult.
fn filter_string(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let user = a.number(1)? as i64;
    let context =
        crate::types::enums::item_name(lua, a.get(2), "TextFilterContext").unwrap_or("PrivateChat");
    filter(lua, text, user, context, |lua, filtered| {
        let result = with_world(lua, |w| new_result(w, filtered));
        push_instance(lua, result)?.into_lua_multi(lua)
    })
}

fn new_result(w: &mut World, filtered: Filtered) -> InstanceId {
    let id = w.dom.create_by_name("TextFilterResult").expect("a class");
    w.area[SERVICES].filter_results.insert(id, filtered);
    id
}

fn filter_and_translate(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.check_declared(lua)?;
    let text = a.string(0)?;
    let user = a.number(1)? as i64;
    let published = web::url(lua, "textfilter", "/v1/filter-text").is_some();
    let LuaValue::Table(list) = a.get(2) else {
        return Err(a.wrong(2, "table"));
    };
    let mut locales = Vec::new();
    for locale in list.sequence_values::<LuaValue>() {
        match locale? {
            LuaValue::String(locale) => locales.push(locale.to_string_lossy()),
            other => return Err(cast_error(&other, "string")),
        }
    }
    if !caller_is_core(lua) && with_world(lua, |w| w.is_client) {
        return Err(ScriptError(
            "Must only be called from server scripts".into(),
        ));
    }
    if !published {
        locales.clear();
    }
    let context =
        crate::types::enums::item_name(lua, a.get(3), "TextFilterContext").unwrap_or("PrivateChat");
    filter(lua, text, user, context, move |lua, filtered| {
        let result = with_world(lua, |w| {
            let source = new_result(w, filtered.clone());
            let id = w
                .dom
                .create_by_name("TextFilterTranslatedResult")
                .expect("a class");
            w.dom
                .set_property_by_name(id, "SourceText", Value::Ref(Some(source.to_ref())))
                .map_err(|e| mlua::Error::runtime(e.to_string()))?;
            if !published {
                w.dom
                    .set_property_by_name(id, "SourceLanguage", Value::String("en-us".into()))
                    .map_err(|e| mlua::Error::runtime(e.to_string()))?;
            }
            let translated = Translated {
                source,
                filtered,
                locales,
            };
            w.area[SERVICES].translated_results.insert(id, translated);
            Ok::<_, mlua::Error>(id)
        })?;
        push_instance(lua, result)?.into_lua_multi(lua)
    })
}

fn translation_for_locale(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let locale = a.string(0)?;
    let result = with_world(lua, |w| {
        let translated = w.area[SERVICES].translated_results.get(&this)?;
        translated
            .locales
            .contains(&locale)
            .then(|| translated.filtered.clone())
            .map(|filtered| new_result(w, filtered))
    });
    match result {
        Some(id) => Outcome::ret(lua, push_instance(lua, id)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

fn translations(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let results: Vec<(String, InstanceId)> = with_world(lua, |w| {
        let Some(translated) = w.area[SERVICES].translated_results.get(&this).cloned() else {
            return Vec::new();
        };
        translated
            .locales
            .into_iter()
            .map(|locale| (locale, new_result(w, translated.filtered.clone())))
            .collect()
    });
    let table = lua.create_table()?;
    for (locale, id) in results {
        table.set(locale, push_instance(lua, id)?)?;
    }
    Outcome::ret(lua, table)
}

fn result(lua: &Lua, this: InstanceId, broadcast: bool) -> ApiResult<Outcome> {
    let text = with_world(lua, |w| {
        w.area[SERVICES].filter_results.get(&this).map(|f| {
            if broadcast {
                f.broadcast.clone()
            } else {
                f.chat.clone()
            }
        })
    });
    Outcome::ret(lua, text.unwrap_or_default())
}

/// `Chat:FilterStringAsync(text, from, to)` and
/// `FilterStringForBroadcast(text, from)`: the text as filtered.
fn chat_filter(lua: &Lua, a: &Args, broadcast: bool) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let from = a.instance(1)?;
    let user = with_world(lua, |w| w.dom.number_property(from, "UserId")).unwrap_or(0.0) as i64;
    if broadcast {
        filter(lua, text, user, "PublicChat", |lua, f| {
            f.broadcast.into_lua_multi(lua)
        })
    } else {
        filter(lua, text, user, "PrivateChat", |lua, f| {
            f.chat.into_lua_multi(lua)
        })
    }
}
