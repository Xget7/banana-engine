use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::InstanceId;
use rook_reflection::members::{Event, Function, Security, Tag, TypeKind, TypeRef};
use rook_reflection::{
    ClassId, Property, PropertyKind, PropertyType, Serialization, database, members,
};

use crate::api::methods::RawMethod;
use crate::api::scripts::caller_is_core;
use crate::runtime::ctx::args::{Args, cast_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, lua_error_message};

#[derive(Default)]
struct Filter {
    isa: Option<String>,
    exclude_inherited: bool,
    exclude_display: bool,
}

impl Filter {
    fn class(a: &Args, i: usize) -> ApiResult<Self> {
        let mut filter = Self::default();
        let Some(table) = table_arg(a, i)? else {
            return Ok(filter);
        };
        filter.isa = string_field(&table, "IsA")?;
        filter.exclude_display = bool_field(&table, "ExcludeDisplay")?;
        Ok(filter)
    }

    fn member(a: &Args, i: usize) -> ApiResult<Self> {
        let mut filter = Self::default();
        let Some(table) = table_arg(a, i)? else {
            return Ok(filter);
        };
        filter.exclude_inherited = bool_field(&table, "ExcludeInherited")?;
        filter.exclude_display = bool_field(&table, "ExcludeDisplay")?;
        bool_field(&table, "ExcludeEphemeral")?;
        Ok(filter)
    }
}

fn table_arg(a: &Args, i: usize) -> ApiResult<Option<Table>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Table(t) => Ok(Some(t.clone())),
        _ => Err(a.wrong(i, "table")),
    }
}

fn string_field(t: &Table, name: &str) -> ApiResult<Option<String>> {
    match t.raw_get::<LuaValue>(name).map_err(|e| cast(&e))? {
        LuaValue::Nil => Ok(None),
        LuaValue::String(s) => Ok(Some(s.to_string_lossy())),
        v => Err(ScriptError(format!(
            "Unable to cast {} to string",
            cast_name(&v)
        ))),
    }
}

fn bool_field(t: &Table, name: &str) -> ApiResult<bool> {
    match t.raw_get::<LuaValue>(name).map_err(|e| cast(&e))? {
        LuaValue::Nil => Ok(false),
        LuaValue::Boolean(b) => Ok(b),
        v => Err(ScriptError(format!(
            "Unable to cast {} to bool",
            cast_name(&v)
        ))),
    }
}

fn cast(e: &mlua::Error) -> ScriptError {
    ScriptError(lua_error_message(e))
}

fn allowed(security: Security, core: bool) -> bool {
    if core {
        !matches!(
            security,
            Security::RobloxSecurity | Security::NotAccessibleSecurity
        )
    } else {
        security == Security::None
    }
}

fn capabilities(lua: &Lua, security: Security) -> ApiResult<Table> {
    let caps = lua.create_table()?;
    if security != Security::None {
        caps.raw_set(1, security.capability())?;
    }
    Ok(caps)
}

fn type_entry(lua: &Lua, name: &str, category: &str) -> ApiResult<Table> {
    let t = lua.create_table()?;
    t.set("Name", name)?;
    t.set("Category", category)?;
    Ok(t)
}

fn type_value(lua: &Lua, ty: &TypeRef) -> ApiResult<Table> {
    type_entry(
        lua,
        &ty.name,
        match ty.kind {
            TypeKind::Primitive => "Primitive",
            TypeKind::DataType => "DataType",
            TypeKind::Class => "Class",
            TypeKind::Enum => "Enum",
            TypeKind::Group => "Group",
        },
    )
}

fn return_type(lua: &Lua, returns: &[TypeRef]) -> ApiResult<Table> {
    match returns {
        [] => type_entry(lua, "void", "Primitive"),
        [one] => type_value(lua, one),
        many => {
            let t = type_entry(lua, "Tuple", "Group")?;
            let types = lua.create_table()?;
            for (i, ty) in many.iter().enumerate() {
                types.raw_set(i + 1, type_value(lua, ty)?)?;
            }
            t.set("Types", types)?;
            Ok(t)
        }
    }
}

fn variant_type_name(ty: rbx_types::VariantType) -> String {
    use rbx_types::VariantType as T;
    match ty {
        T::String => "string".into(),
        T::Bool => "bool".into(),
        T::Int32 => "int".into(),
        T::Int64 => "int64".into(),
        T::Float32 => "float".into(),
        T::Float64 => "double".into(),
        other => format!("{other:?}"),
    }
}

fn property_type(lua: &Lua, p: &Property) -> ApiResult<Table> {
    match p.ty {
        PropertyType::Enum(id) => type_entry(lua, database().enum_info(id).name, "Enum"),
        PropertyType::Value(ty) => type_entry(lua, &variant_type_name(ty), "DataType"),
    }
}

fn property_serialized(p: &Property) -> bool {
    match &p.kind {
        PropertyKind::Canonical(Serialization::DoesNotSerialize) => false,
        PropertyKind::Canonical(_) => true,
        PropertyKind::Alias { canonical } => database()
            .find_property(p.owner, canonical)
            .is_some_and(property_serialized),
    }
}

fn property_security(owner: &str, name: &str) -> [Security; 2] {
    members()
        .classes
        .get(owner)
        .and_then(|c| c.property_security.get(name))
        .copied()
        .unwrap_or([Security::None; 2])
}

fn deprecation(preferred: Option<&str>) -> String {
    match preferred {
        Some(p) => format!("Deprecated. Use {p} instead."),
        None => "This member is deprecated.".into(),
    }
}

fn parameters(lua: &Lua, params: &[rook_reflection::members::Param]) -> ApiResult<Table> {
    let list = lua.create_table()?;
    for (i, p) in params.iter().enumerate() {
        let entry = lua.create_table()?;
        entry.set("Name", p.name.as_str())?;
        entry.set("Type", type_value(lua, &p.ty)?)?;
        if let Some(value) = default_value(lua, p.default.as_deref())? {
            entry.set("DefaultValue", value)?;
        }
        list.raw_set(i + 1, entry)?;
    }
    Ok(list)
}

fn default_value(lua: &Lua, text: Option<&str>) -> ApiResult<Option<LuaValue>> {
    let Some(text) = text.map(str::trim) else {
        return Ok(None);
    };
    let value = match text {
        "nil" => return Ok(None),
        "true" => LuaValue::Boolean(true),
        "false" => LuaValue::Boolean(false),
        _ if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') => {
            LuaValue::String(lua.create_string(&text[1..text.len() - 1])?)
        }
        _ => match text.parse::<f64>() {
            Ok(n) => LuaValue::Number(n),
            Err(_) => return Ok(None),
        },
    };
    Ok(Some(value))
}

fn class_entry(lua: &Lua, class: ClassId, filter: &Filter) -> ApiResult<Table> {
    let db = database();
    let c = db.class(class);
    let t = lua.create_table()?;
    t.set("Name", c.name)?;
    t.set("Serialized", true)?;
    if let Some(superclass) = c.superclass {
        t.set("Superclass", db.class(superclass).name)?;
    }
    let subclasses = lua.create_table()?;
    for (i, sub) in db
        .classes()
        .iter()
        .filter(|s| s.superclass == Some(class))
        .enumerate()
    {
        subclasses.raw_set(i + 1, sub.name)?;
    }
    t.set("Subclasses", subclasses)?;
    if !filter.exclude_display {
        let display = lua.create_table()?;
        display.set("Category", "General")?;
        if c.flags.deprecated {
            display.set("DeprecationMessage", "This class is deprecated.")?;
        }
        t.set("Display", display)?;
    }
    let permits = lua.create_table()?;
    if c.flags.service {
        permits.set("GetService", capabilities(lua, Security::None)?)?;
    }
    if !c.flags.not_creatable {
        permits.set("New", capabilities(lua, Security::None)?)?;
    }
    t.set("Permits", permits)?;
    Ok(t)
}

fn event_entry(lua: &Lua, owner: &str, e: &Event, filter: &Filter) -> ApiResult<Table> {
    let t = lua.create_table()?;
    t.set("Name", e.name.as_str())?;
    t.set("Owner", owner)?;
    t.set("Parameters", parameters(lua, &e.params)?)?;
    if !filter.exclude_display && e.tags.contains(&Tag::Deprecated) {
        let display = lua.create_table()?;
        display.set("DeprecationMessage", deprecation(e.preferred.as_deref()))?;
        t.set("Display", display)?;
    }
    let permits = lua.create_table()?;
    if e.security != Security::None {
        permits.set("Listen", capabilities(lua, e.security)?)?;
    }
    t.set("Permits", permits)?;
    Ok(t)
}

fn method_entry(lua: &Lua, owner: &str, f: &Function, filter: &Filter) -> ApiResult<Table> {
    let t = lua.create_table()?;
    t.set("Name", f.name.as_str())?;
    t.set("Owner", owner)?;
    t.set("Parameters", parameters(lua, &f.params)?)?;
    t.set("ReturnType", return_type(lua, &f.returns)?)?;
    t.set(
        "CanYield",
        f.tags.contains(&Tag::Yields) || f.tags.contains(&Tag::CanYield),
    )?;
    if !filter.exclude_display && f.tags.contains(&Tag::Deprecated) {
        let display = lua.create_table()?;
        display.set("DeprecationMessage", deprecation(f.preferred.as_deref()))?;
        t.set("Display", display)?;
    }
    let permits = lua.create_table()?;
    if f.security != Security::None {
        let caps = capabilities(lua, f.security)?;
        permits.set("Call", caps.clone())?;
        permits.set("CallParallel", caps)?;
    }
    t.set("Permits", permits)?;
    t.set("ReleaseState", "Stable")?;
    Ok(t)
}

fn property_entry(
    lua: &Lua,
    owner: &str,
    p: &Property,
    security: [Security; 2],
    filter: &Filter,
) -> ApiResult<Table> {
    let t = lua.create_table()?;
    t.set("Name", p.name)?;
    t.set("Owner", owner)?;
    t.set("Serialized", property_serialized(p))?;
    t.set("Type", property_type(lua, p)?)?;
    if !filter.exclude_display && p.flags.deprecated {
        let display = lua.create_table()?;
        display.set("DeprecationMessage", "This property is deprecated.")?;
        t.set("Display", display)?;
    }
    let permits = lua.create_table()?;
    if security[0] != Security::None {
        permits.set("Read", capabilities(lua, security[0])?)?;
    }
    if security[1] != Security::None {
        permits.set("Write", capabilities(lua, security[1])?)?;
    }
    t.set("Permits", permits)?;
    Ok(t)
}

fn get_class(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let filter = Filter::class(a, 1)?;
    let db = database();
    let Some(class) = db.class_by_name(&name) else {
        return Outcome::ret(lua, LuaValue::Nil);
    };
    if let Some(isa) = &filter.isa
        && !db.class_is_a(class.name, isa)
    {
        return Outcome::ret(lua, LuaValue::Nil);
    }
    Outcome::ret(lua, class_entry(lua, class.id, &filter)?)
}

fn get_classes(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let filter = Filter::class(a, 0)?;
    let db = database();
    let isa = filter
        .isa
        .as_deref()
        .and_then(|name| db.class_by_name(name))
        .map(|c| c.id);
    let list = lua.create_table()?;
    let mut n = 0;
    for class in db.classes() {
        if filter.isa.is_some() && !isa.is_some_and(|id| db.is_a(class.id, id)) {
            continue;
        }
        n += 1;
        list.raw_set(n, class_entry(lua, class.id, &filter)?)?;
    }
    Outcome::ret(lua, list)
}

fn get_events(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let filter = Filter::member(a, 1)?;
    let db = database();
    let Some(class) = db.class_by_name(&name) else {
        return Outcome::ret(lua, LuaValue::Nil);
    };
    let core = caller_is_core(lua);
    let list = lua.create_table()?;
    let mut n = 0;
    for owner in db.superclasses(class.id) {
        if filter.exclude_inherited && owner.id != class.id {
            break;
        }
        let Some(info) = members().classes.get(owner.name) else {
            continue;
        };
        for e in &info.events {
            if !allowed(e.security, core) {
                continue;
            }
            n += 1;
            list.raw_set(n, event_entry(lua, owner.name, e, &filter)?)?;
        }
    }
    Outcome::ret(lua, list)
}

fn get_methods(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let filter = Filter::member(a, 1)?;
    let db = database();
    let Some(class) = db.class_by_name(&name) else {
        return Outcome::ret(lua, LuaValue::Nil);
    };
    let core = caller_is_core(lua);
    let list = lua.create_table()?;
    let mut n = 0;
    for owner in db.superclasses(class.id) {
        if filter.exclude_inherited && owner.id != class.id {
            break;
        }
        let Some(info) = members().classes.get(owner.name) else {
            continue;
        };
        for f in &info.functions {
            if !allowed(f.security, core) {
                continue;
            }
            n += 1;
            list.raw_set(n, method_entry(lua, owner.name, f, &filter)?)?;
        }
    }
    Outcome::ret(lua, list)
}

fn get_properties(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let filter = Filter::member(a, 1)?;
    let db = database();
    let Some(class) = db.class_by_name(&name) else {
        return Outcome::ret(lua, LuaValue::Nil);
    };
    let core = caller_is_core(lua);
    let list = lua.create_table()?;
    let mut n = 0;
    for &id in &db.class(class.id).all_properties {
        let p = db.property(id);
        if filter.exclude_inherited && p.owner != class.id {
            continue;
        }
        let owner = db.class(p.owner).name;
        let security = property_security(owner, p.name);
        if !allowed(security[0], core) && !allowed(security[1], core) {
            continue;
        }
        n += 1;
        list.raw_set(n, property_entry(lua, owner, p, security, &filter)?)?;
    }
    Outcome::ret(lua, list)
}

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ReflectionService", "GetClass") => get_class,
        ("ReflectionService", "GetClasses") => get_classes,
        ("ReflectionService", "GetEventsOfClass") => get_events,
        ("ReflectionService", "GetMethodsOfClass") => get_methods,
        ("ReflectionService", "GetPropertiesOfClass") => get_properties,
        _ => return None,
    })
}
