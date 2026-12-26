use rustc_hash::{FxHashMap, FxHashSet};

use mlua::{Lua, Table, Value as LuaValue};

use crate::api::instance::instance_id;
use crate::runtime::ctx::args::display_value;
use crate::runtime::ctx::{ApiResult, ScriptError};
use crate::types::enums::LEnumItem;

#[derive(Debug, PartialEq)]
pub(super) enum Token {
    Text(String),
    Param { name: String, spec: String },
}

pub(super) type Captures = FxHashMap<String, String>;

pub(super) enum Malformed {
    Braces(&'static str),
    Parameter(String),
}

impl Malformed {
    pub(super) fn message(self) -> String {
        match self {
            Self::Braces(message) => message.into(),
            Self::Parameter(message) => message,
        }
    }
}

const SPECIFIERS: [&str; 9] = [
    "translate",
    "int",
    "num",
    "fixed",
    "datetime",
    "shorttime",
    "shortdate",
    "shortdatetime",
    "iso8601",
];

pub(super) fn validate(text: &str) -> Result<(), Malformed> {
    let incomplete =
        || Malformed::Braces("Incomplete parameter or unescaped '{' at end of string.");
    let mut from = 0;
    while let Some(at) = text[from..].find(['{', '}']).map(|i| from + i) {
        let brace = &text[at..at + 1];
        let after = &text[at + 1..];
        if after.starts_with(brace) {
            from = at + 2;
            continue;
        }
        if brace == "}" {
            return Err(Malformed::Braces(
                "Unescaped '}' at end of string, not part of a parameter token.",
            ));
        }
        let close = after.find('}').ok_or_else(incomplete)?;
        let parameter = &after[..close];
        if parameter.contains('{') {
            return Err(incomplete());
        }
        check_parameter(parameter, at + 1).map_err(Malformed::Parameter)?;
        from = at + close + 2;
    }
    Ok(())
}

fn check_parameter(parameter: &str, position: usize) -> Result<(), String> {
    if parameter.is_empty() {
        return Err(format!("Empty parameter token at [{position}]"));
    }
    let (name, spec) = match parameter.split_once(':') {
        Some((name, spec)) => (name, Some(spec)),
        None => (parameter, None),
    };
    if name.is_empty() {
        return Err(format!("Empty parameter name at [{position}]"));
    }
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(format!(
            "Invalid parameter name \"{name}\". Parameter names can only contain letters (A-Z, a-z), digits (0-9), and underscores (_)."
        ));
    }
    match spec {
        Some("") => Err(format!(
            "Empty parameter format specifier at [{}]",
            position + name.len() + 1
        )),
        Some(spec) if !SPECIFIERS.contains(&spec) => {
            Err(format!("Unknown format specifier \"{spec}\""))
        }
        _ => Ok(()),
    }
}

pub(super) fn parse(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut literal = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        literal.push_str(&rest[..at]);
        let brace = &rest[at..at + 1];
        let after = &rest[at + 1..];
        if let Some(after) = after.strip_prefix(brace) {
            literal.push_str(brace);
            rest = after;
            continue;
        }
        let close = after.find('}').filter(|_| brace == "{");
        let Some(close) = close else {
            literal.push_str(brace);
            rest = after;
            continue;
        };
        let (name, spec) = after[..close]
            .split_once(':')
            .unwrap_or((&after[..close], ""));
        if !literal.is_empty() {
            tokens.push(Token::Text(std::mem::take(&mut literal)));
        }
        tokens.push(Token::Param {
            name: name.to_owned(),
            spec: spec.to_owned(),
        });
        rest = &after[close + 1..];
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        tokens.push(Token::Text(literal));
    }
    tokens
}

#[derive(Clone, Copy)]
pub(super) struct Separators {
    group: char,
    decimal: char,
}

pub(super) fn separators(locale: &str) -> Separators {
    let (group, decimal) = match locale {
        "es" | "es-es" | "de" | "de-de" | "de-at" | "de-ch" | "it" | "it-it" | "pt" | "pt-br" => {
            ('.', ',')
        }
        "fr" | "fr-fr" | "fr-ca" | "pt-pt" | "ru" | "ru-ru" => ('\u{a0}', ','),
        _ => (',', '.'),
    };
    Separators { group, decimal }
}

fn canonical_integer(digits: &str) -> bool {
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
}

fn accepts(spec: &str, text: &str, source: Separators) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    match spec {
        "int" => canonical_integer(unsigned) && text != "-0",
        "fixed" => unsigned
            .split_once(source.decimal)
            .is_some_and(|(whole, part)| {
                canonical_integer(whole)
                    && !part.is_empty()
                    && part.bytes().all(|b| b.is_ascii_digit())
            }),
        "num" => {
            let (whole, part) = match unsigned.split_once(source.decimal) {
                Some((whole, part)) => (whole, Some(part)),
                None => (unsigned, None),
            };
            let mut groups = whole.split(source.group);
            let first = groups.next().unwrap_or("");
            canonical_integer(first)
                && first.len() <= 3
                && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
                && part.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        }
        "translate" => !text.is_empty(),
        _ => true,
    }
}

pub(super) fn literal_mask(pattern: &[Token]) -> Vec<bool> {
    let mut mask = Vec::new();
    for token in pattern {
        match token {
            Token::Text(text) => mask.extend(text.chars().map(|_| true)),
            Token::Param { .. } => mask.push(false),
        }
    }
    mask
}

pub(super) fn capture(pattern: &[Token], text: &str, source: Separators) -> Option<Captures> {
    let params = |t: &Token| matches!(t, Token::Param { .. });
    if !pattern.iter().any(params) || pattern.windows(2).any(|w| w.iter().all(params)) {
        return None;
    }
    let mut found = Vec::new();
    let mut failed = FxHashSet::default();
    if !matches_from(pattern, text, source, (0, 0), &mut failed, &mut found) {
        return None;
    }
    let mut captures = Captures::default();
    for (name, value) in found.into_iter().rev() {
        captures.entry(name).or_insert(value);
    }
    Some(captures)
}

fn matches_from(
    pattern: &[Token],
    text: &str,
    source: Separators,
    (index, at): (usize, usize),
    failed: &mut FxHashSet<(usize, usize)>,
    found: &mut Vec<(String, String)>,
) -> bool {
    let rest = &text[at..];
    let Some(token) = pattern.get(index) else {
        return rest.is_empty();
    };
    if failed.contains(&(index, at)) {
        return false;
    }
    let matched = match token {
        Token::Text(literal) => {
            rest.starts_with(literal.as_str())
                && matches_from(
                    pattern,
                    text,
                    source,
                    (index + 1, at + literal.len()),
                    failed,
                    found,
                )
        }
        Token::Param { name, spec } => {
            let ends = rest.char_indices().map(|(i, _)| i).chain([rest.len()]);
            let mut matched = false;
            for end in ends {
                if accepts(spec, &rest[..end], source)
                    && matches_from(pattern, text, source, (index + 1, at + end), failed, found)
                {
                    found.push((name.clone(), rest[..end].to_owned()));
                    matched = true;
                    break;
                }
            }
            matched
        }
    };
    if !matched {
        failed.insert((index, at));
    }
    matched
}

pub(super) fn render(
    source: &[Token],
    target: &[Token],
    captures: &Captures,
    (from, to): (Separators, Separators),
    translate: &dyn Fn(&str) -> String,
) -> ApiResult<String> {
    let mut out = String::new();
    for token in target {
        let (name, spec) = match token {
            Token::Text(text) => {
                out.push_str(text);
                continue;
            }
            Token::Param { name, spec } => (name, spec),
        };
        let declared = source.iter().find_map(|t| match t {
            Token::Param {
                name: n,
                spec: declared,
            } if n == name => Some(declared),
            _ => None,
        });
        let (Some(declared), Some(value)) = (declared, captures.get(name)) else {
            return Err(ScriptError(format!(
                "Match expression missing parameter \"{name}\" used in replace expression."
            )));
        };
        if declared != spec {
            return Err(ScriptError("Parameter format types did not match!".into()));
        }
        match spec.as_str() {
            "num" | "fixed" => out.extend(value.chars().map(|c| {
                if c == from.decimal {
                    to.decimal
                } else if c == from.group {
                    to.group
                } else {
                    c
                }
            })),
            "translate" | "" => out.push_str(&translate(value)),
            _ => out.push_str(value),
        }
    }
    Ok(out)
}

pub(super) fn format(
    lua: &Lua,
    tokens: &[Token],
    args: &LuaValue,
    locale: &str,
    translate: &dyn Fn(&str) -> String,
) -> ApiResult<String> {
    let has_params = tokens.iter().any(|t| matches!(t, Token::Param { .. }));
    let table = match args {
        LuaValue::Table(t) => Some(t),
        LuaValue::Nil if has_params => {
            return Err(ScriptError(
                "Found parameter token, but had no parameters".into(),
            ));
        }
        _ if has_params => {
            return Err(ScriptError(
                "Found parameter token but parameters was not a table".into(),
            ));
        }
        _ => None,
    };
    let mut out = String::new();
    for token in tokens {
        match (token, table) {
            (Token::Text(text), _) => out.push_str(text),
            (Token::Param { name, spec }, Some(table)) => {
                let value = argument(table, name)?;
                out.push_str(&show(lua, &value, spec, locale, translate)?);
            }
            (Token::Param { .. }, None) => {}
        }
    }
    Ok(out)
}

fn argument(table: &Table, name: &str) -> ApiResult<LuaValue> {
    let first: LuaValue = table.raw_get(1)?;
    let array = !first.is_nil() || table.pairs::<LuaValue, LuaValue>().next().is_none();
    let index = name.parse::<usize>().ok();
    if array {
        let index = index.unwrap_or(0);
        let length = table.raw_len();
        if index == 0 || index > length {
            let range = match length {
                0 => "of empty array".to_owned(),
                n => format!("[1-{n}]"),
            };
            return Err(ScriptError(format!(
                "Parameter index \"{index}\" was out of range {range}"
            )));
        }
        return Ok(table.raw_get(index)?);
    }
    if index.is_some() {
        return Err(ScriptError(
            "Expected array table, but table contained named arguments.".into(),
        ));
    }
    let value: LuaValue = table.raw_get(name)?;
    if value.is_nil() {
        return Err(ScriptError(format!(
            "Parameter name \"{name}\" not found in table"
        )));
    }
    Ok(value)
}

fn show(
    lua: &Lua,
    value: &LuaValue,
    spec: &str,
    locale: &str,
    translate: &dyn Fn(&str) -> String,
) -> ApiResult<String> {
    let number = match value {
        LuaValue::Integer(n) => Some(*n as f64),
        LuaValue::Number(n) => Some(*n),
        LuaValue::Boolean(b) if spec != "translate" => Some(f64::from(u8::from(*b))),
        _ => None,
    };
    if matches!(spec, "int" | "num" | "fixed") && number.is_none() {
        return Err(ScriptError(format!(
            "Format type {spec} requires numerical parameter.\n"
        )));
    }
    if let Some(date) = number.and_then(|n| date(n, spec)) {
        return Ok(date);
    }
    Ok(match (number, spec) {
        (Some(n), "int") => format!("{:.0}", n.round_ties_even()),
        (Some(n), "num") => grouped(n, separators(locale)),
        (Some(n), "translate") => precise(n),
        (Some(n), "") if matches!(value, LuaValue::Boolean(_)) => format!("{n:.0}"),
        (Some(n), _) => two_places(n),
        (None, _) => match value {
            LuaValue::String(s) if spec == "translate" => translate(&s.to_string_lossy()),
            LuaValue::String(s) => s.to_string_lossy(),
            LuaValue::Nil => "nil".into(),
            LuaValue::Table(_) => "{}".into(),
            LuaValue::UserData(u) if instance_id(u).is_some() => "Instance".into(),
            LuaValue::UserData(u) => match u.borrow::<LEnumItem>() {
                Ok(item) => item.name().to_owned(),
                Err(_) => display_value(lua, value),
            },
            other => display_value(lua, other),
        },
    })
}

fn date(seconds: f64, spec: &str) -> Option<String> {
    let pattern = match spec {
        "datetime" => "%Y-%m-%d %H:%M:%S",
        "shorttime" => "%H:%M",
        "shortdate" => "%d/%m/%Y",
        "shortdatetime" => "%d/%m/%Y %H:%M",
        "iso8601" => "%Y-%m-%dT%H:%M:%SZ",
        _ => return None,
    };
    let at = chrono::DateTime::from_timestamp(seconds.floor() as i64, 0)?;
    Some(at.format(pattern).to_string())
}

fn two_places(n: f64) -> String {
    if n.is_nan() {
        "nan".into()
    } else {
        format!("{n:.2}")
    }
}

fn grouped(n: f64, separators: Separators) -> String {
    let text = two_places(n);
    let (sign, unsigned) = match text.strip_prefix('-') {
        Some(unsigned) => ("-", unsigned),
        None => ("", text.as_str()),
    };
    let Some((whole, part)) = unsigned.split_once('.') else {
        return text;
    };
    let mut out = sign.to_owned();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(separators.group);
        }
        out.push(digit);
    }
    out.push(separators.decimal);
    out.push_str(part);
    out
}

fn precise(n: f64) -> String {
    if !n.is_finite() || n == 0.0 {
        return two_places(n).trim_end_matches(".00").to_owned();
    }
    let trim = |s: &str| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s.to_owned()
        }
    };
    let scientific = format!("{n:.19e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-4..20).contains(&exponent) {
        let places = usize::try_from(19 - exponent).unwrap_or(0);
        trim(&format!("{n:.places$}"))
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.abs())
    }
}
