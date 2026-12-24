use std::net::IpAddr;

use mlua::{Table, Value as LuaValue};

use crate::runtime::ctx::{ApiResult, ScriptError};

pub(super) fn checked_options(options: &Table) -> ApiResult<String> {
    if options.raw_len() > 0 {
        return Err(ScriptError("Unable to cast Array to Dictionary".into()));
    }
    for pair in options.pairs::<LuaValue, LuaValue>() {
        if let LuaValue::String(key) = pair?.0 {
            let key = key.to_string_lossy();
            if !["Url", "Method", "Headers", "Body", "Compress"].contains(&key.as_str()) {
                return Err(ScriptError(format!("Unrecognized request option {key}")));
            }
        }
    }
    let url = match options.get::<LuaValue>("Url")? {
        LuaValue::Nil => return Err(ScriptError("Invalid request options".into())),
        LuaValue::String(url) => url.to_string_lossy(),
        _ => return Err(ScriptError("Variant cast failed".into())),
    };
    let method = match options.get::<LuaValue>("Method")? {
        LuaValue::Nil => "GET".to_owned(),
        LuaValue::String(method) => method.to_string_lossy().to_ascii_uppercase(),
        _ => {
            return Err(ScriptError(
                "Invalid request options, Method should be a string".into(),
            ));
        }
    };
    match options.get::<LuaValue>("Headers")? {
        LuaValue::Nil => {}
        LuaValue::Table(headers) => check_headers(&headers)?,
        _ => {
            return Err(ScriptError(
                "Invalid request options, Headers should be a table".into(),
            ));
        }
    }
    if matches!(method.as_str(), "GET" | "HEAD") && !options.get::<LuaValue>("Body")?.is_nil() {
        return Err(ScriptError(
            "Invalid request options, Body should be empty for 'GET' or 'HEAD' method".into(),
        ));
    }
    Ok(url)
}

fn check_headers(headers: &Table) -> ApiResult<()> {
    for pair in headers.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair?;
        if !value.is_string() {
            return Err(ScriptError(format!(
                "Header {} must have its value be a string or secret!",
                name.to_string()?
            )));
        }
    }
    Ok(())
}

pub(super) fn has_scheme(url: &str, schemes: &[&str]) -> bool {
    url.split_once("://")
        .is_some_and(|(scheme, _)| schemes.iter().any(|s| scheme.eq_ignore_ascii_case(s)))
}

pub(super) fn refuse_private_address(url: &str) -> ApiResult<()> {
    if host(url).parse::<IpAddr>().is_ok_and(is_private) {
        return Err(ScriptError(
            "Request to private/reserved IP addresses is not allowed".into(),
        ));
    }
    Ok(())
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    }
}

fn is_private(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}
