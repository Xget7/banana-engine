//! `print`, `warn` and the other output, with the script and line that
//! called them.

use super::*;
use crate::runtime::log_history::{EventContext, Message, Row};
use crate::runtime::threads::raised;

pub(super) fn log(lua: &Lua, kind: MessageType, args: &MultiValue) {
    let text = args
        .iter()
        .map(|v| display_value(lua, v))
        .collect::<Vec<_>>()
        .join(" ");
    log_text(lua, kind, &text);
}

pub(crate) fn log_text(lua: &Lua, kind: MessageType, text: &str) {
    let source = caller(lua);
    with_world(lua, |w| {
        w.push_log_from(kind, text.to_owned(), source);
        w.history
            .announce(kind, text.to_owned(), EventContext::Empty);
    });
}

const REPORTS_PER_FRAME: u32 = 100;

#[derive(Default)]
struct Reports {
    frame: u64,
    count: u32,
}

fn may_report(lua: &Lua) -> bool {
    let frame = with_world(lua, |w| w.scheduler.frame());
    let mut reports = lua.remove_app_data::<Reports>().unwrap_or_default();
    if reports.frame != frame {
        reports = Reports { frame, count: 0 };
    }
    reports.count += 1;
    let allowed = reports.count <= REPORTS_PER_FRAME;
    lua.set_app_data(reports);
    allowed
}

fn raised_context(lua: &Lua, thread: &Thread, message: &str) -> Option<Table> {
    let raised: Table = lua.named_registry_value("rook.raised_logs").ok()?;
    let failure: Table = raised.raw_get(thread.clone()).ok()?;
    raised.raw_set(thread.clone(), LuaValue::Nil).ok()?;
    let same = failure.raw_get::<String>("message").ok()? == message;
    same.then(|| failure.raw_get("fields").ok()).flatten()
}

pub(crate) fn log_uncaught(
    lua: &Lua,
    thread: &Thread,
    message: &str,
    stack: Vec<String>,
    text: String,
    source: Option<String>,
) {
    let fields = raised_context(lua, thread, message);
    let table = raised::take(lua, message);
    let kind = if table.is_some() {
        MessageType::Info
    } else {
        MessageType::Error
    };
    let mut context = fields
        .as_ref()
        .and_then(|f| f.raw_get::<Table>("event").ok())
        .map_or(EventContext::Empty, EventContext::Fields);
    let mut rows: Vec<_> = std::iter::once((kind, message.to_owned()))
        .chain(stack.into_iter().map(|line| (MessageType::Info, line)))
        .collect();
    with_world(lua, |w| {
        w.push_error_rows(text, source, rows.iter().cloned(), fields);
    });
    if !may_report(lua) {
        return;
    }
    if let Some(table) = table {
        rows[0].1 = raised::describe(lua, &table);
    }
    with_world(lua, |w| {
        for (kind, message) in rows {
            let context = std::mem::replace(&mut context, EventContext::Empty);
            w.history.announce(kind, message, context);
        }
    });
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

pub(crate) fn deliver_messages(lua: &Lua) {
    use crate::runtime::signal::SignalKey;
    use crate::runtime::world::SignalBehavior;
    crate::runtime::threads::drain_deferred(lua);
    let messages = with_world(lua, |w| w.history.begin_delivery());
    if !messages.is_empty()
        && let Some(id) = with_world(lua, |w| w.dom.find_service("LogService"))
    {
        let key = SignalKey::event(id, "MessageOut");
        for message in messages {
            if let Ok(args) = event_args(lua, message) {
                crate::runtime::threads::fire(lua, &key, &args);
            }
        }
    }
    // Deferred handlers only run in the drain, and what they log is dropped
    // like what an immediate one logs.
    if with_world(lua, |w| w.signal_behavior) == SignalBehavior::Deferred {
        crate::runtime::threads::drain_deferred(lua);
    }
    with_world(lua, |w| w.history.end_delivery());
    crate::runtime::threads::drain_deferred(lua);
}

fn event_args(lua: &Lua, message: Message) -> mlua::Result<[LuaValue; 3]> {
    let context = match message.context {
        EventContext::Missing => LuaValue::Nil,
        EventContext::Empty => LuaValue::Table(lua.create_table()?),
        EventContext::Fields(fields) => LuaValue::Table(fields),
    };
    Ok([
        LuaValue::String(lua.create_string(&message.text)?),
        level(lua, message.kind)?,
        context,
    ])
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
    let raised = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    raised.set_metatable(Some(weak))?;
    lua.set_named_registry_value("rook.raised_logs", raised.clone())?;
    std.set("raised_logs", raised)?;
    std.set(
        "collect_loggers",
        lua.create_function(|lua, ()| lua.gc_collect())?,
    )?;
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
            let history: Vec<_> = with_world(lua, |w| w.history.shown().cloned().collect());
            for (index, Row { entry, fields, .. }) in history.into_iter().enumerate() {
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
            |lua, (name, text, stored, event): (String, String, Option<Table>, Option<Table>)| {
                let kind = match name.as_str() {
                    "MessageOutput" => MessageType::Output,
                    "MessageWarning" => MessageType::Warning,
                    "MessageInfo" => MessageType::Info,
                    "MessageError" => MessageType::Error,
                    _ => return Err(mlua::Error::runtime("Invalid log level")),
                };
                let source = caller(lua);
                with_world(lua, |w| {
                    w.push_log_with(kind, text.clone(), source, stored);
                    let context = event.map_or(EventContext::Empty, EventContext::Fields);
                    w.history.announce(kind, text, context);
                });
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
