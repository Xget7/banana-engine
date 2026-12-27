use crate::interface_area::INTERFACE;
use mlua::{Function, IntoLua, Lua, MultiValue, Thread, Value};
use rook_dom::InstanceId;
use rook_gui::FontError;
use rook_types::Vector2;

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LVector2;
use crate::types::enums::{enum_item, item_name};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("TextService", "GetFamilyInfoAsync") => family_info,
        ("TextService", "GetTextBoundsAsync") => text_bounds,
        ("TextService", "GetTextSize") => get_text_size,
        ("TextService", "GetTextSizeOffsetAsync") => get_text_size_offset,
        _ => return None,
    })
}

/// `GetTextSize(text, size, font, frameSize)`: the bounds of `text` in an
/// `Enum.Font` wrapped to the frame's width (creator-docs
/// TextService:GetTextSize).
fn get_text_size(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let text = a.string(0)?;
    let size = a.number(1)? as f32;
    let font = item_name(lua, a.get(2), "Font")
        .and_then(rook_types::font_from_enum)
        .ok_or_else(|| a.wrong(2, "Font"))?;
    let frame = a.userdata::<LVector2>(3, "Vector2")?.0;
    let bounds = with_world(lua, |w| {
        let client = w.is_client;
        w.gui.text_size_on(&text, font, size, frame.0, client)
    });
    Outcome::ret(lua, LVector2(Vector2::new(bounds.x, bounds.y)))
}

/// How far a font's text sits from where its line starts; Rook's fonts
/// place text at the line's start.
fn get_text_size_offset(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.number(0)?;
    Outcome::ret(lua, 0.0)
}

/// Snapshot the parameters before loading. A second script may reuse or
/// destroy the params while this one waits for a family or face file.
#[derive(Debug)]
enum Request {
    Family(String),
    Bounds {
        text: String,
        font: rook_types::Font,
        size: f32,
        width: f32,
        rich: bool,
    },
}

#[derive(Debug)]
pub(crate) struct Waiting {
    thread: Thread,
    request: Request,
}

fn family_info(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    start(lua, Request::Family(a.string(0)?))
}

fn text_bounds(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let id = a.instance(0)?;
    let request = with_world(lua, |w| {
        let d = &w.dom;
        if !d.is_a(id, "GetTextBoundsParams") {
            return Err(ScriptError(
                "Argument 1 is invalid: expected 'GetTextBoundsParams' instance type".into(),
            ));
        }
        let size = crate::api::properties::text_bounds_size(d, id);
        let width = d.float_property(id, "Width").unwrap_or_default();
        if !size.is_finite() || !width.is_finite() || size < 0.0 || width < 0.0 {
            return Err(ScriptError("Invalid text size or width".into()));
        }
        Ok(Request::Bounds {
            text: d.string_property(id, "Text").unwrap_or_default(),
            font: crate::api::properties::text_bounds_font(d, id),
            size,
            width,
            rich: d.bool_property(id, "RichText").unwrap_or(false),
        })
    })?;
    start(lua, request)
}

fn metadata(lua: &Lua, family: &rook_gui::FontFamilyInfo) -> ApiResult<Value> {
    if family.name.is_empty()
        || family.faces.iter().any(|face| {
            face.name.is_empty()
                || rook_types::FontWeight::from_u16(face.weight).is_none()
                || !matches!(face.style.as_str(), "italic" | "normal")
        })
    {
        return Err(ScriptError("Invalid font family metadata".into()));
    }
    let result = lua.create_table()?;
    result.raw_set("Name", family.name.as_str())?;
    let faces = lua.create_table_with_capacity(family.faces.len(), 0)?;
    for (index, face) in family.faces.iter().enumerate() {
        let item = lua.create_table()?;
        item.raw_set("Name", face.name.as_str())?;
        item.raw_set(
            "Weight",
            enum_item(lua, "FontWeight", u32::from(face.weight))?,
        )?;
        item.raw_set(
            "Style",
            enum_item(lua, "FontStyle", u32::from(face.style == "italic"))?,
        )?;
        faces.raw_set(index + 1, item)?;
    }
    result.raw_set("Faces", faces)?;
    Ok(Value::Table(result))
}

fn resolve(lua: &Lua, request: &Request) -> Result<ApiResult<Value>, FontError> {
    match request {
        Request::Family(url) => {
            let family = with_world(lua, |w| w.gui.font_family(url))?;
            Ok(metadata(lua, &family))
        }
        Request::Bounds {
            text,
            font,
            size,
            width,
            rich,
        } => {
            let v = with_world(lua, |w| {
                let client = w.is_client;
                w.gui
                    .text_bounds_on(text, font.clone(), *size, *width, *rich, client)
            })?;
            Ok(LVector2(Vector2::new(v.x, v.y))
                .into_lua(lua)
                .map_err(Into::into))
        }
    }
}

fn queue(lua: &Lua, url: String, waiter: Waiting) {
    with_world(lua, |w| {
        w.area[INTERFACE].fonts.entry(url).or_default().push(waiter)
    });
}

// Raise asynchronous load failures inside the waiting script's pcall.
pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let wait: Function = lua
        .load(
            r#"
        local yield, error = coroutine.yield, error
        return function()
            local result, message = yield()
            if result == nil then error(message, 0) end
            return result
        end
    "#,
        )
        .set_name("=[rook] TextService")
        .eval()?;
    lua.set_named_registry_value("rook.wait_for_font", wait)
}

impl Request {
    fn unavailable(&self) -> ScriptError {
        ScriptError(
            match self {
                Self::Family(_) => "Temp read failed.",
                Self::Bounds { .. } => "Unable to load font",
            }
            .into(),
        )
    }
}

fn start(lua: &Lua, request: Request) -> ApiResult<Outcome> {
    match resolve(lua, &request) {
        Ok(value) => Outcome::ret(lua, value?),
        Err(FontError::Unavailable) => Err(request.unavailable()),
        Err(FontError::Pending(url)) => {
            let wait: Function = lua.named_registry_value("rook.wait_for_font")?;
            queue(
                lua,
                url,
                Waiting {
                    thread: lua.current_thread(),
                    request,
                },
            );
            Ok(Outcome::Call(wait, MultiValue::new()))
        }
    }
}

pub(crate) fn deliver(lua: &Lua, url: &str) {
    let waiting = with_world(lua, |w| w.area[INTERFACE].fonts.remove(url)).unwrap_or_default();
    for waiter in waiting {
        if waiter.thread.status() != mlua::prelude::LuaThreadStatus::Resumable {
            continue;
        }
        let value = match resolve(lua, &waiter.request) {
            Ok(value) => value,
            Err(FontError::Pending(next)) => {
                queue(lua, next, waiter);
                continue;
            }
            Err(FontError::Unavailable) => Err(waiter.request.unavailable()),
        };
        match value {
            Ok(value) => crate::runtime::threads::resume(lua, &waiter.thread, value),
            Err(e) => crate::runtime::threads::resume(lua, &waiter.thread, (Value::Nil, e.0)),
        }
    }
}
