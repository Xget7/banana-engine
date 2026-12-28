//! Errors as Roblox's output prints them, with the stack the error
//! carries or the thread's own.

use super::*;

/// Print an error the way Roblox's output does:
///
/// ```text
/// Workspace.Script:3: attempt to index nil with 'X'
/// Stack Begin
/// Script 'Workspace.Script', Line 3
/// Stack End
/// ```
pub fn report_error(lua: &Lua, thread: &Thread, e: &mlua::Error) {
    let message = lua_error_message(e);
    let stack = mlua_traceback(e)
        .map(|tb| parse_traceback(&tb))
        .filter(|l| !l.is_empty())
        .or_else(|| stack_lines(lua, thread))
        .map(framed)
        .unwrap_or_default();
    let text = [std::slice::from_ref(&message), &stack].concat().join("\n");
    let source = error_source(&text);
    with_world(lua, |w| w.errors += 1);
    tell_script_context(lua, thread, &message, &stack);
    crate::api::globals::log_uncaught(lua, thread, &message, stack, text, source);
}

pub(crate) fn warn_traced(lua: &Lua, message: &str) {
    let stack = stack_lines(lua, &lua.current_thread())
        .map(framed)
        .unwrap_or_default();
    crate::api::globals::log_text(lua, MessageType::Warning, message);
    for line in &stack {
        crate::api::globals::log_text(lua, MessageType::Info, line);
    }
}

fn tell_script_context(lua: &Lua, thread: &Thread, message: &str, stack: &[String]) {
    let heard = with_world(lua, |w| {
        let service = w.dom.find_service("ScriptContext")?;
        let key = crate::runtime::signal::SignalKey::event(service, "Error");
        (w.signals.has_connections(&key) && !w.telling_error).then(|| {
            w.telling_error = true;
            key
        })
    });
    let Some(key) = heard else {
        return;
    };
    let script = crate::runtime::threads::thread_env(lua, thread)
        .and_then(|env| crate::api::scripts::script_of_env(lua, &env))
        .and_then(|script| crate::api::instance::push_instance(lua, script).ok());
    let trace: String = (stack.iter())
        .filter(|line| !matches!(line.as_str(), "Stack Begin" | "Stack End"))
        .map(|line| format!("{line}\n"))
        .collect();
    if let (Ok(message), Ok(trace)) = (lua.create_string(message), lua.create_string(&trace)) {
        let values = [
            mlua::Value::String(message),
            mlua::Value::String(trace),
            script.map_or(mlua::Value::Nil, mlua::Value::UserData),
        ];
        crate::runtime::threads::fire(lua, &key, &values);
    }
    with_world(lua, |w| w.telling_error = false);
}

fn framed(lines: Vec<String>) -> Vec<String> {
    std::iter::once("Stack Begin".to_owned())
        .chain(lines)
        .chain(std::iter::once("Stack End".to_owned()))
        .collect()
}

/// `Workspace.Script:3: message` → `Script:3`; otherwise the first stack line.
fn error_source(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    if let Some((loc, _)) = first.split_once(": ")
        && let Some((chunk, line)) = loc.rsplit_once(':')
        && let Ok(line) = line.parse()
    {
        return Some(crate::runtime::world::short_source(chunk, line));
    }
    let frame = text.lines().find(|l| l.starts_with("Script '"))?;
    let chunk = frame.strip_prefix("Script '")?.split('\'').next()?;
    let line = frame
        .rsplit_once("Line ")?
        .1
        .split(' ')
        .next()?
        .parse()
        .ok()?;
    Some(crate::runtime::world::short_source(chunk, line))
}

/// The traceback mlua attached to an error, if any.
fn mlua_traceback(e: &mlua::Error) -> Option<String> {
    match e {
        mlua::Error::RuntimeError(s) => s
            .split_once(
                "
stack traceback:",
            )
            .map(|(_, tb)| tb.to_owned()),
        mlua::Error::CallbackError { traceback, cause } => {
            mlua_traceback(cause).or_else(|| (!traceback.is_empty()).then(|| traceback.clone()))
        }
        mlua::Error::WithContext { cause, .. } => mlua_traceback(cause),
        _ => None,
    }
}

/// Parse Lua-style traceback lines (`chunk:3: in function 'f'`) into
/// Roblox's `Script 'chunk', Line 3 - function f`. Engine frames are dropped.
fn parse_traceback(tb: &str) -> Vec<String> {
    tb.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (location, rest) = line.split_once(": in ")?;
            let (chunk, number) = location.rsplit_once(':')?;
            if chunk.starts_with('[') {
                return None;
            }
            let number: u32 = number.parse().ok()?;
            let suffix = rest
                .strip_prefix("function '")
                .and_then(|f| f.strip_suffix('\''))
                .map(|f| format!(" - function {f}"))
                .unwrap_or_default();
            Some(format!("Script '{chunk}', Line {number}{suffix}"))
        })
        .collect()
}

/// Turn Luau's `debug.traceback(thread)` into Roblox's stack lines.
fn stack_lines(lua: &Lua, thread: &Thread) -> Option<Vec<String>> {
    let traceback: Function = lua.named_registry_value("rook.traceback").ok()?;
    let tb: String = traceback.call(thread.clone()).ok()?;
    let lines: Vec<String> = tb
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            // "Workspace.Script:3 function foo" or "Workspace.Script:3"
            let (location, rest) = line.split_once(' ').unwrap_or((line, ""));
            let (chunk, number) = location.rsplit_once(':')?;
            if chunk.starts_with('[') {
                return None;
            }
            let number: u32 = number.parse().ok()?;
            let suffix = rest
                .strip_prefix("function ")
                .map(|f| format!(" - function {f}"))
                .unwrap_or_default();
            Some(format!("Script '{chunk}', Line {number}{suffix}"))
        })
        .collect();
    (!lines.is_empty()).then_some(lines)
}
