//! `print`, `warn` and the other output, with the script and line that
//! called them.

use super::*;

pub(super) fn log(lua: &Lua, kind: MessageType, args: &MultiValue) {
    let text = args
        .iter()
        .map(|v| display_value(lua, v))
        .collect::<Vec<_>>()
        .join(" ");
    let source = caller(lua);
    with_world(lua, |w| w.push_log_from(kind, text.clone(), source));
    emit_event(lua, kind, &text, None);
}

/// The script and line that called an engine function, skipping Rook's
/// own wrapper frames.
pub(super) fn caller(lua: &Lua) -> Option<String> {
    for level in 1..8 {
        let found = lua.inspect_stack(level, |d| {
            let src = d.source().short_src.map(std::borrow::Cow::into_owned);
            (src, d.current_line())
        })?;
        if let (Some(src), Some(line)) = found
            && !src.starts_with('[')
        {
            return Some(crate::runtime::world::short_source(&src, line));
        }
    }
    None
}

fn level(lua: &Lua, kind: MessageType) -> mlua::Result<LuaValue> {
    let name = match kind {
        MessageType::Output => "MessageOutput",
        MessageType::Warning => "MessageWarning",
        MessageType::Info => "MessageInfo",
        MessageType::Error => "MessageError",
    };
    crate::types::enums::named_item(lua, "MessageType", name)
}

fn emit_event(lua: &Lua, kind: MessageType, text: &str, context: Option<Table>) {
    use crate::runtime::signal::SignalKey;
    let Some(id) = with_world(lua, |w| w.dom.find_service("LogService")) else {
        return;
    };
    let (Ok(message), Ok(level)) = (lua.create_string(text), level(lua, kind)) else {
        return;
    };
    crate::runtime::threads::fire(
        lua,
        &SignalKey::event(id, "MessageOut"),
        &[
            LuaValue::String(message),
            level,
            context.map_or(LuaValue::Nil, LuaValue::Table),
        ],
    );
}

pub(super) fn install_logging(lua: &Lua, std: &Table) -> mlua::Result<()> {
    // Logger extends Object and has its own read-only Name property.
    // The Instance.Name setter would update a different property.
    std.set(
        "new_logger",
        lua.create_function(|lua, (name, path): (String, String)| {
            let id = with_world(lua, |w| {
                let id = w.dom.create_by_name("Logger")?;
                w.dom
                    .set_property_by_name(id, "Name", rook_types::Value::String(name))?;
                w.dom
                    .set_property_by_name(id, "FullPath", rook_types::Value::String(path))?;
                w.loggers.insert(id);
                Ok::<_, rook_dom::DomError>(id)
            })
            .map_err(|e| mlua::Error::runtime(e.to_string()))?;
            push_instance(lua, id)
        })?,
    )?;
    let debug: Table = lua.globals().get("debug")?;
    std.set("log_stack", debug.get::<Function>("traceback")?)?;
    std.set(
        "clear_history",
        lua.create_function(|lua, ()| {
            with_world(lua, |w| w.history.clear());
            Ok(())
        })?,
    )?;
    std.set(
        "log_history",
        lua.create_function(|lua, ()| {
            let entries = lua.create_table()?;
            let history = with_world(lua, |w| w.history.clone());
            for (index, (entry, fields)) in history.into_iter().enumerate() {
                let row = lua.create_table()?;
                row.set("message", entry.message)?;
                row.set(
                    "timestamp",
                    entry
                        .wall
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs_f64(),
                )?;
                row.set("messageType", level(lua, entry.kind)?)?;
                if let Some(fields) = fields {
                    row.set("context", fields.raw_get::<LuaValue>("context")?)?;
                    row.set("logger", fields.raw_get::<LuaValue>("logger")?)?;
                }
                entries.raw_set(index + 1, row)?;
            }
            Ok(entries)
        })?,
    )?;
    std.set(
        "emit_log",
        lua.create_function(
            |lua,
             (name, text, stored, event, record): (
                String,
                String,
                Option<Table>,
                Option<Table>,
                Option<bool>,
            )| {
                let kind = match name.as_str() {
                    "MessageOutput" => MessageType::Output,
                    "MessageWarning" => MessageType::Warning,
                    "MessageInfo" => MessageType::Info,
                    "MessageError" => MessageType::Error,
                    _ => return Err(mlua::Error::runtime("Invalid log level")),
                };
                let source = caller(lua);
                if record.unwrap_or(true) {
                    with_world(lua, |w| {
                        w.push_log_from(kind, text.clone(), source);
                        if let Some(last) = w.history.back_mut() {
                            last.1 = stored;
                        }
                    });
                    emit_event(lua, kind, &text, event);
                } else {
                    with_world(lua, |w| {
                        let entry = crate::runtime::world::LogEntry {
                            kind,
                            message: text.clone(),
                            time: w.scheduler.now(),
                            wall: std::time::SystemTime::now(),
                            source,
                        };
                        w.log.push(entry);
                    });
                }
                Ok(())
            },
        )?,
    )?;
    let logging: Table = lua
        .load(include_str!("../luau/logging.luau"))
        .set_name("=[rook] LogService")
        .call(std.clone())?;
    std.set("logging", logging)
}
