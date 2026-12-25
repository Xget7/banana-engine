//! LocalizationTables and Translators: the entries a table holds (its
//! `Contents`, as JSON), and translating by key or by source text for one
//! locale. Rook has no automatic translation; text without an entry stays
//! as it is.

use rustc_hash::FxHashMap;
use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;
use serde::{Deserialize, Serialize};

use super::{RawMethod, mutate, ret_instances};
use crate::api::instance::push_instance;
use crate::api::methods::script_context;
use crate::runtime::ctx::args::{Args, cast_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

/// The locale Rook runs in: Roblox's `en-us`.
pub(crate) const LOCALE: &str = "en-us";

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("LocalizationTable", "GetTranslator") => get_translator,
        ("LocalizationTable", "SetEntries") => set_entries,
        ("LocalizationTable", "GetEntries") => get_entries,
        ("LocalizationTable", "SetContents") => set_contents,
        ("LocalizationTable", "GetContents") => get_contents,
        ("LocalizationTable", "SetEntry") => set_entry,
        ("LocalizationTable", "SetEntryValue") => set_entry_value,
        ("LocalizationTable", "SetEntryContext") => set_entry_context,
        ("LocalizationTable", "SetEntryExample") => set_entry_example,
        ("LocalizationTable", "SetEntryKey") => set_entry_key,
        ("LocalizationTable", "SetEntrySource") => set_entry_source,
        ("LocalizationTable", "RemoveEntry") => remove_entry,
        ("LocalizationTable", "RemoveEntryValue") => remove_entry_value,
        ("LocalizationTable", "RemoveTargetLocale") => remove_target_locale,
        ("LocalizationTable", "RemoveKey") => remove_key,
        ("LocalizationTable", "GetString") => get_string,
        ("Translator", "FormatByKey") => format_by_key,
        ("Translator", "Translate" | "RobloxOnlyTranslate") => translate,
        ("LocalizationService", "GetTranslatorForPlayer") => translator_for_player,
        ("LocalizationService", "GetTranslatorForPlayerAsync") => translator_for_player_async,
        ("LocalizationService", "GetTranslatorForLocaleAsync") => translator_for_locale,
        ("LocalizationService", "GetCorescriptLocalizations") => corescript_localizations,
        ("LocalizationService", "GetTableEntries") => get_table_entries,
        ("LocalizationService", "GetCountryRegionForPlayerAsync") => get_country_region_for_player,
        _ => return None,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Entry {
    key: String,
    source: String,
    context: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    examples: String,
    values: FxHashMap<String, String>,
}

fn canonical_locale(locale: &str) -> String {
    locale.to_lowercase().replace('_', "-")
}

impl Entry {
    fn matches(&self, key: &str, source: &str, context: &str) -> bool {
        if key.is_empty() {
            self.source == source && self.context == context
        } else {
            self.key == key
        }
    }

    fn locale_key(&self, locale: &str) -> Option<&String> {
        let wanted = canonical_locale(locale);
        self.values
            .keys()
            .find(|stored| canonical_locale(stored) == wanted)
    }

    fn set_value(&mut self, locale: &str, text: &str) {
        let key = self
            .locale_key(locale)
            .cloned()
            .unwrap_or_else(|| canonical_locale(locale));
        self.values.insert(key, text.to_owned());
    }

    fn remove_value(&mut self, locale: &str) {
        if let Some(key) = self.locale_key(locale).cloned() {
            self.values.remove(&key);
        }
    }

    fn remove_exact_value(&mut self, locale: &str) {
        self.values.remove(locale);
    }

    fn exact_text(&self, locale: &str) -> Option<&str> {
        self.locale_key(locale).map(|key| self.values[key].as_str())
    }

    /// The text for `locale`: its own, its language's, or the source.
    fn text(&self, locale: &str) -> &str {
        let language = locale.split('-').next().unwrap_or(locale);
        self.values
            .get(locale)
            .or_else(|| {
                self.values
                    .iter()
                    .find(|(l, _)| l.split('-').next() == Some(language))
                    .map(|(_, v)| v)
            })
            .map_or(&self.source, |v| v)
    }
}

/// A table's entries, parsed once from `Contents` and kept until it
/// changes.
fn entries(lua: &Lua, table: InstanceId) -> Rc<Vec<Entry>> {
    with_world(lua, |w| {
        let contents = w.dom.string_property(table, "Contents").unwrap_or_default();
        if let Some((raw, parsed)) = w.localization.get(&table)
            && *raw == contents
        {
            return parsed.clone();
        }
        let parsed: Rc<Vec<Entry>> = Rc::new(serde_json::from_str(&contents).unwrap_or_default());
        w.localization.insert(table, (contents, parsed.clone()));
        parsed
    })
}

fn store(lua: &Lua, table: InstanceId, list: Vec<Entry>) -> ApiResult<()> {
    let json = serde_json::to_string(&list).map_err(|e| ScriptError(e.to_string()))?;
    with_world(lua, |w| {
        w.localization.insert(table, (json.clone(), Rc::new(list)))
    });
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(table, "Contents", Value::String(json))
    })
}

/// Every table a translator looks in: its own, or for one from
/// LocalizationService, the game's tables there.
fn tables_of(lua: &Lua, translator: InstanceId) -> Vec<InstanceId> {
    with_world(lua, |w| match w.translators.get(&translator) {
        Some(Some(table)) => vec![*table],
        _ => w
            .dom
            .find_service("LocalizationService")
            .map(|s| {
                w.dom
                    .descendants(s)
                    .into_iter()
                    .filter(|&d| w.dom.class_name(d) == "LocalizationTable")
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn new_translator(lua: &Lua, table: Option<InstanceId>, locale: &str) -> ApiResult<Outcome> {
    let id = with_world(lua, |w| -> Result<InstanceId, rook_dom::DomError> {
        let id = w.dom.create_by_name("Translator")?;
        w.dom
            .set_property_by_name(id, "LocaleId", Value::String(locale.to_owned()))?;
        w.translators.insert(id, table);
        Ok(id)
    })?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

fn get_translator(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let locale = a.opt_string(0)?.unwrap_or_else(|| LOCALE.to_owned());
    new_translator(lua, Some(this), &locale)
}

fn translator_for_player(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.object(0)?.is_none() {
        return Err(ScriptError("Player cannot be nil".into()));
    }
    new_translator(lua, None, LOCALE)
}

fn translator_for_player_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.object(0)?.is_none() {
        return Err(ScriptError(
            "Argument 1 is invalid: expected 'Instance' instance type".into(),
        ));
    }
    new_translator(lua, None, LOCALE)
}

fn translator_for_locale(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if !a.get(0).is_nil() && cast_name(a.get(0)) == "null" {
        return Ok(Outcome::Yield);
    }
    new_translator(lua, None, &a.string(0)?)
}

/// The CoreScripts' own tables (clients running them).
fn corescript_localizations(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let allowed = script_context::may_use_capability(lua);
    let tables = with_world(lua, |w| {
        w.core_scripts
            .filter(|_| allowed)
            .map(|folder| {
                w.dom
                    .children(folder)
                    .iter()
                    .copied()
                    .filter(|&c| w.dom.class_name(c) == "LocalizationTable")
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    ret_instances(lua, &tables)
}

/// `{ {Key=, Source=, Context=, Example=, Values={locale=text}} }`.
fn set_entries(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let list = match a.get(0) {
        LuaValue::Table(list) => list,
        LuaValue::Nil => return Err(a.missing(0)),
        _ => return Err(ScriptError("entries was not an array.".into())),
    };
    let mut out = Vec::new();
    for item in list.clone().sequence_values::<Table>() {
        let item = item?;
        let text = |k: &str| item.get::<Option<String>>(k).map(Option::unwrap_or_default);
        let mut values = FxHashMap::default();
        if let Some(v) = item.get::<Option<Table>>("Values")? {
            for pair in v.pairs::<String, String>() {
                let (locale, value) = pair?;
                values.insert(locale, value);
            }
        }
        out.push(Entry {
            key: text("Key")?,
            source: text("Source")?,
            context: text("Context")?,
            examples: text("Example")?,
            values,
        });
    }
    store(lua, this, out)?;
    Outcome::ret(lua, ())
}

fn entries_table(lua: &Lua, list: &[Entry]) -> mlua::Result<Table> {
    let result = lua.create_table()?;
    for (i, e) in list.iter().enumerate() {
        let t = lua.create_table()?;
        t.set("Key", e.key.as_str())?;
        t.set("Source", e.source.as_str())?;
        t.set("Context", e.context.as_str())?;
        t.set("Example", e.examples.as_str())?;
        let values = lua.create_table()?;
        for (locale, text) in &e.values {
            values.set(locale.as_str(), text.as_str())?;
        }
        t.set("Values", values)?;
        result.raw_set(i + 1, t)?;
    }
    Ok(result)
}

fn get_entries(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let list = entries_table(lua, &entries(lua, this))?;
    Outcome::ret(lua, list)
}

/// The LocalizationTables under LocalizationService in search order:
/// each direct child table's subtree from its lowest descendants back up
/// to that child, child order.
fn service_tables(dom: &rook_dom::Dom, service: InstanceId) -> Vec<InstanceId> {
    fn collect(dom: &rook_dom::Dom, table: InstanceId, out: &mut Vec<InstanceId>) {
        for &child in dom.children(table) {
            if dom.class_name(child) == "LocalizationTable"
                && dom.get(child).is_some()
                && !dom.is_destroyed(child)
            {
                collect(dom, child, out);
            }
        }
        out.push(table);
    }
    let mut out = Vec::new();
    for &child in dom.children(service) {
        if dom.class_name(child) == "LocalizationTable"
            && dom.get(child).is_some()
            && !dom.is_destroyed(child)
        {
            collect(dom, child, &mut out);
        }
    }
    out
}

/// The RootLocalizationTable chain of the nearest GuiBase2d ancestor
/// (including the object itself) that has one, table then its
/// LocalizationTable ancestors.
fn root_tables(dom: &rook_dom::Dom, instance: InstanceId) -> Vec<InstanceId> {
    let mut at = Some(instance);
    while let Some(id) = at {
        if dom.is_a(id, "GuiBase2d")
            && let Some(table) = dom.ref_property(id, "RootLocalizationTable")
            && dom.class_name(table) == "LocalizationTable"
            && dom.get(table).is_some()
            && !dom.is_destroyed(table)
        {
            let mut out = vec![table];
            let mut parent = dom.parent(table);
            while let Some(p) = parent {
                if dom.class_name(p) != "LocalizationTable"
                    || dom.get(p).is_none()
                    || dom.is_destroyed(p)
                {
                    break;
                }
                out.push(p);
                if out.len() >= 64 {
                    break;
                }
                parent = dom.parent(p);
            }
            return out;
        }
        at = dom.parent(id);
    }
    Vec::new()
}

/// LocalizationService:GetTableEntries (creator-docs snapshot 2026-12-18):
/// root table chain for the given instance, then the LocalizationTable
/// hierarchy under the service, then the cloud table (empty offline).
fn get_table_entries(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let instance = a.opt_instance(0)?;
    let tables = with_world(lua, |w| {
        let mut tables = Vec::new();
        if let Some(instance) = instance {
            tables.extend(root_tables(&w.dom, instance));
        }
        if let Some(service) = w.dom.find_service("LocalizationService") {
            tables.extend(service_tables(&w.dom, service));
        }
        tables
    });
    let result = lua.create_table()?;
    for table in tables {
        result.raw_push(entries_table(lua, &entries(lua, table))?)?;
    }
    result.raw_push(lua.create_table()?)?;
    Outcome::ret(lua, result)
}

/// LocalizationService:GetCountryRegionForPlayerAsync: Rook has no client
/// IP geolocation, so a live Player answers XX (Unknown Country).
fn get_country_region_for_player(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let player = a.instance(0)?;
    let live = with_world(lua, |w| {
        w.dom.is_a(player, "Player") && w.dom.get(player).is_some() && !w.dom.is_destroyed(player)
    });
    if !live {
        return Err(ScriptError("Instance was not a player".into()));
    }
    Outcome::ret(lua, "XX")
}

fn set_contents(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let json = a.string(0)?;
    let parsed: serde_json::Value = serde_json::from_str(&json)
        .map_err(|_| ScriptError("JSON parse error: Unspecific syntax error.".into()))?;
    if !parsed.is_array() {
        return Err(ScriptError("Root is not an array".into()));
    }
    if (parsed.as_array()).is_some_and(|list| list.iter().any(|e| e.get("values").is_none())) {
        return Err(ScriptError("Entry does not have \"values\"".into()));
    }
    let list: Vec<Entry> =
        serde_json::from_value(parsed).map_err(|e| ScriptError(format!("SetContents: {e}")))?;
    store(lua, this, list)?;
    Outcome::ret(lua, ())
}

fn get_contents(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let json =
        serde_json::to_string(&*entries(lua, this)).map_err(|e| ScriptError(e.to_string()))?;
    Outcome::ret(lua, json)
}

fn update_entries(
    lua: &Lua,
    this: InstanceId,
    f: impl FnOnce(&mut Vec<Entry>) -> ApiResult<()>,
) -> ApiResult<()> {
    let old = entries(lua, this);
    let mut list = (*old).clone();
    f(&mut list)?;
    if list != *old {
        store(lua, this, list)?;
    }
    Ok(())
}

fn find_entry(list: &[Entry], key: &str, source: &str, context: &str) -> Option<usize> {
    list.iter().position(|e| e.matches(key, source, context))
}

fn conflicts(list: &[Entry], index: Option<usize>, key: &str, source: &str, context: &str) -> bool {
    list.iter().enumerate().any(|(i, e)| {
        Some(i) != index && e.key == key && e.source == source && e.context == context
    })
}

fn duplicate(method: &str) -> ScriptError {
    ScriptError(format!(
        "{method}: an entry with this key, source and context already exists"
    ))
}

fn remove_matching(
    lua: &Lua,
    this: InstanceId,
    key: &str,
    source: &str,
    context: &str,
) -> ApiResult<()> {
    update_entries(lua, this, |list| {
        if let Some(i) = find_entry(list, key, source, context) {
            list.remove(i);
        }
        Ok(())
    })
}

fn remove_value_of(
    lua: &Lua,
    this: InstanceId,
    key: &str,
    source: &str,
    context: &str,
    locale: &str,
) -> ApiResult<()> {
    update_entries(lua, this, |list| {
        if let Some(i) = find_entry(list, key, source, context) {
            list[i].remove_value(locale);
        }
        Ok(())
    })
}

fn remove_entry(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    remove_matching(lua, this, &a.string(0)?, &a.string(1)?, &a.string(2)?)?;
    Outcome::ret(lua, ())
}

fn remove_entry_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    remove_value_of(
        lua,
        this,
        &a.string(0)?,
        &a.string(1)?,
        &a.string(2)?,
        &a.string(3)?,
    )?;
    Outcome::ret(lua, ())
}

fn remove_target_locale(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let locale = a.string(0)?;
    update_entries(lua, this, |list| {
        for entry in list.iter_mut() {
            entry.remove_exact_value(&locale);
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn remove_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    remove_matching(lua, this, &a.string(0)?, "", "")?;
    Outcome::ret(lua, ())
}

fn set_entry(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let locale = a.string(1)?;
    let text = a.string(2)?;
    let source_locale = with_world(lua, |w| w.dom.string_property(this, "SourceLocaleId"))
        .unwrap_or_else(|| LOCALE.to_owned());
    let is_source = canonical_locale(&locale) == canonical_locale(&source_locale);
    update_entries(lua, this, |list| {
        let i = match find_entry(list, &key, "", "") {
            Some(i) => i,
            None => {
                list.push(Entry {
                    key: key.clone(),
                    ..Entry::default()
                });
                list.len() - 1
            }
        };
        if is_source {
            list[i].source.clone_from(&text);
        }
        list[i].set_value(&locale, &text);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn validate_format(text: &str) -> ApiResult<()> {
    let incomplete =
        || ScriptError("Incomplete parameter or unescaped '{' at end of string.".into());
    let unescaped =
        || ScriptError("Unescaped '}' at end of string, not part of a parameter token.".into());
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|i| from + i) {
        if text[from..open].contains('}') {
            return Err(unescaped());
        }
        let after = &text[open + 1..];
        let close = after.find('}').ok_or_else(incomplete)?;
        let parameter = &after[..close];
        if parameter.contains('{') {
            return Err(incomplete());
        }
        if parameter.split(':').next().unwrap_or("").trim().is_empty() {
            return Err(ScriptError(format!(
                "Empty parameter token at [{}]",
                open + 1
            )));
        }
        from = open + close + 2;
    }
    if text[from..].contains('}') {
        return Err(unescaped());
    }
    Ok(())
}

fn set_entry_value(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let source = a.string(1)?;
    let context = a.string(2)?;
    let locale = a.string(3)?;
    let text = a.string(4)?;
    if text.is_empty() {
        remove_value_of(lua, this, &key, &source, &context, &locale)?;
        return Outcome::ret(lua, ());
    }
    validate_format(&text)?;
    update_entries(lua, this, |list| {
        let i = match find_entry(list, &key, &source, &context) {
            Some(i) => i,
            None => {
                if key.is_empty() && source.is_empty() {
                    return Err(ScriptError(
                        "Cannot create entry with empty source text and no key.".into(),
                    ));
                }
                list.push(Entry {
                    key: key.clone(),
                    source: source.clone(),
                    context: context.clone(),
                    ..Entry::default()
                });
                list.len() - 1
            }
        };
        list[i].set_value(&locale, &text);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn set_entry_context(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let source = a.string(1)?;
    let context = a.string(2)?;
    let new_context = a.string(3)?;
    update_entries(lua, this, |list| {
        match find_entry(list, &key, &source, &context) {
            Some(i) => {
                if list[i].context == new_context {
                    return Ok(());
                }
                let (key, source) = (list[i].key.clone(), list[i].source.clone());
                if conflicts(list, Some(i), &key, &source, &new_context) {
                    return Err(duplicate("LocalizationTable:SetEntryContext"));
                }
                list[i].context = new_context;
            }
            None => {
                if conflicts(list, None, &key, &source, &new_context) {
                    return Err(duplicate("LocalizationTable:SetEntryContext"));
                }
                list.push(Entry {
                    key: key.clone(),
                    source: source.clone(),
                    context: new_context,
                    ..Entry::default()
                });
            }
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn set_entry_example(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let source = a.string(1)?;
    let context = a.string(2)?;
    let example = a.string(3)?;
    update_entries(lua, this, |list| {
        let i = match find_entry(list, &key, &source, &context) {
            Some(i) => i,
            None => {
                list.push(Entry {
                    key: key.clone(),
                    source: source.clone(),
                    context: context.clone(),
                    ..Entry::default()
                });
                list.len() - 1
            }
        };
        list[i].examples = example;
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn set_entry_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let source = a.string(1)?;
    let context = a.string(2)?;
    let new_key = a.string(3)?;
    update_entries(lua, this, |list| {
        match find_entry(list, &key, &source, &context) {
            Some(i) => {
                if list[i].key == new_key {
                    return Ok(());
                }
                let taken = !new_key.is_empty()
                    && list
                        .iter()
                        .enumerate()
                        .any(|(j, e)| j != i && e.key == new_key);
                if taken {
                    return Err(duplicate("LocalizationTable:SetEntryKey"));
                }
                list[i].key = new_key;
            }
            None => {
                if !new_key.is_empty() && list.iter().any(|e| e.key == new_key) {
                    return Err(duplicate("LocalizationTable:SetEntryKey"));
                }
                list.push(Entry {
                    key: new_key,
                    source,
                    context,
                    ..Entry::default()
                });
            }
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn set_entry_source(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let source = a.string(1)?;
    let context = a.string(2)?;
    let new_source = a.string(3)?;
    update_entries(lua, this, |list| {
        match find_entry(list, &key, &source, &context) {
            Some(i) => {
                if list[i].source == new_source {
                    return Ok(());
                }
                let (key, context) = (list[i].key.clone(), list[i].context.clone());
                if conflicts(list, Some(i), &key, &new_source, &context) {
                    return Err(duplicate("LocalizationTable:SetEntrySource"));
                }
                list[i].source = new_source;
            }
            None => {
                if conflicts(list, None, &key, &new_source, &context) {
                    return Err(duplicate("LocalizationTable:SetEntrySource"));
                }
                list.push(Entry {
                    key,
                    source: new_source,
                    context,
                    ..Entry::default()
                });
            }
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn get_string(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let locale = a.string(0)?;
    let key = a.string(1)?;
    let list = entries(lua, this);
    let Some(entry) = list.iter().find(|e| e.key == key) else {
        return Err(ScriptError(format!(
            "LocalizationTable does not contain key \"{key}\""
        )));
    };
    let Some(text) = entry.exact_text(&locale) else {
        return Err(ScriptError(format!(
            "LocalizationTable entry with key \"{key}\" does not contain locale \"{locale}\""
        )));
    };
    Outcome::ret(lua, text.to_owned())
}

fn locale_of(lua: &Lua, translator: InstanceId) -> String {
    with_world(lua, |w| w.dom.string_property(translator, "LocaleId"))
        .unwrap_or_else(|| LOCALE.to_owned())
}

/// The entry's text with `{1}` or `{name}` (any `:format` after the name
/// dropped) replaced from `args`. Confirmed: creator-docs
/// Translator:FormatByKey; a key no table has is an error.
fn format_by_key(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let key = a.string(0)?;
    let locale = locale_of(lua, this);
    let text = tables_of(lua, this).into_iter().find_map(|t| {
        entries(lua, t)
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.text(&locale).to_owned())
    });
    let Some(text) = text else {
        return Err(ScriptError(format!(
            "Key {key} not found for locale {locale}"
        )));
    };
    let args = match a.get(1) {
        LuaValue::Table(t) => Some(t.clone()),
        _ => None,
    };
    Outcome::ret(lua, substitute(&text, args.as_ref())?)
}

fn substitute(text: &str, args: Option<&Table>) -> mlua::Result<String> {
    let Some(args) = args else {
        return Ok(text.to_owned());
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            rest = &rest[open..];
            break;
        };
        let name = &rest[open + 1..open + close];
        let name = name.split(':').next().unwrap_or(name).trim();
        let value: LuaValue = match name.parse::<i64>() {
            Ok(i) => args.get(i)?,
            Err(_) => args.get(name)?,
        };
        match value {
            LuaValue::Nil => out.push_str(&rest[open..=open + close]),
            LuaValue::String(s) => out.push_str(&s.to_string_lossy()),
            LuaValue::Integer(n) => out.push_str(&n.to_string()),
            LuaValue::Number(n) => out.push_str(&crate::runtime::ctx::args::format_number(n)),
            other => out.push_str(&format!("{other:?}")),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The entry whose source is `text`, in `locale`; `text` itself without
/// one.
fn translate(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.opt_instance(0)?;
    let text = a.string(1)?;
    let locale = locale_of(lua, this);
    let found = tables_of(lua, this).into_iter().find_map(|t| {
        entries(lua, t)
            .iter()
            .find(|e| e.source == text)
            .map(|e| e.text(&locale).to_owned())
    });
    Outcome::ret(lua, found.unwrap_or(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positional_and_named_arguments() {
        let lua = Lua::new();
        let args = lua.create_table().unwrap();
        args.raw_set(1, "Ana").unwrap();
        args.set("count", 3).unwrap();
        assert_eq!(
            substitute("{1} has {count:int} {missing}", Some(&args)).unwrap(),
            "Ana has 3 {missing}"
        );
    }
}
