use mlua::{
    AnyUserData, FromLuaMulti, Lua, MetaMethod, MultiValue, UserData, UserDataRef,
    Value as LuaValue,
};

use crate::runtime::ctx::args::{number_of, type_name};
use crate::runtime::ctx::{ScriptError, api_ret};
use crate::types::enums::{item_name, named_item};

const NAME: &str = "CatalogSearchParams";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LCatalogSearchParams {
    keyword: String,
    creator: String,
    creator_id: i64,
    min_price: i64,
    max_price: i64,
    limit: i64,
    off_sale: bool,
    sort: &'static str,
    aggregation: &'static str,
    category: &'static str,
    sales: &'static str,
    creator_type: &'static str,
    assets: Vec<&'static str>,
    bundles: Vec<&'static str>,
}

impl Default for LCatalogSearchParams {
    fn default() -> Self {
        Self {
            keyword: String::new(),
            creator: String::new(),
            creator_id: 0,
            min_price: 0,
            max_price: i32::MAX.into(),
            limit: 30,
            off_sale: false,
            sort: "Relevance",
            aggregation: "AllTime",
            category: "None",
            sales: "All",
            creator_type: "All",
            assets: Vec::new(),
            bundles: Vec::new(),
        }
    }
}

fn missing(key: &str) -> ScriptError {
    ScriptError(format!("'{key}' is not a valid member of {NAME}"))
}

fn expected(kind: &str, v: &LuaValue) -> ScriptError {
    ScriptError(format!(
        "invalid argument #3 ({kind} expected, got {})",
        type_name(v)
    ))
}

fn text(v: &LuaValue) -> Result<String, ScriptError> {
    match v {
        LuaValue::String(s) => Ok(s.to_string_lossy()),
        _ => Err(expected("string", v)),
    }
}

fn whole(v: &LuaValue) -> Result<i64, ScriptError> {
    number_of(v)
        .map(|n| n as i64)
        .ok_or_else(|| expected("number", v))
}

fn item(lua: &Lua, v: &LuaValue, of: &str) -> Result<&'static str, ScriptError> {
    item_name(lua, v, of).ok_or_else(|| ScriptError(format!("Invalid value for enum '{of}'")))
}

fn items(lua: &Lua, v: &LuaValue, of: &str) -> Result<Vec<&'static str>, ScriptError> {
    let LuaValue::Table(table) = v else {
        return Err(expected("table", v));
    };
    table
        .sequence_values::<LuaValue>()
        .map(|entry| item(lua, &entry?, of))
        .collect()
}

fn listed(lua: &Lua, names: &[&str], of: &str) -> mlua::Result<LuaValue> {
    let table = lua.create_table()?;
    for name in names {
        table.raw_push(named_item(lua, of, name)?)?;
    }
    Ok(LuaValue::Table(table))
}

impl LCatalogSearchParams {
    fn get(&self, lua: &Lua, key: &str) -> Result<LuaValue, ScriptError> {
        Ok(match key {
            "SearchKeyword" => LuaValue::String(lua.create_string(&self.keyword)?),
            "CreatorName" => LuaValue::String(lua.create_string(&self.creator)?),
            "CreatorId" => LuaValue::Number(self.creator_id as f64),
            "MinPrice" => LuaValue::Number(self.min_price as f64),
            "MaxPrice" => LuaValue::Number(self.max_price as f64),
            "Limit" => LuaValue::Number(self.limit as f64),
            "IncludeOffSale" => LuaValue::Boolean(self.off_sale),
            "SortType" => named_item(lua, "CatalogSortType", self.sort)?,
            "SortAggregation" => named_item(lua, "CatalogSortAggregation", self.aggregation)?,
            "CategoryFilter" => named_item(lua, "CatalogCategoryFilter", self.category)?,
            "SalesTypeFilter" => named_item(lua, "SalesTypeFilter", self.sales)?,
            "CreatorType" => named_item(lua, "CreatorTypeFilter", self.creator_type)?,
            "AssetTypes" => listed(lua, &self.assets, "AvatarAssetType")?,
            "BundleTypes" => listed(lua, &self.bundles, "BundleType")?,
            _ => return Err(missing(key)),
        })
    }

    fn set(&mut self, lua: &Lua, key: &str, v: &LuaValue) -> Result<(), ScriptError> {
        match key {
            "SearchKeyword" => self.keyword = text(v)?,
            "CreatorName" => self.creator = text(v)?,
            "CreatorId" => {
                self.creator_id =
                    whole(v).map_err(|e| ScriptError(crate::types::located(lua, e.0)))?;
            }
            "MinPrice" => self.min_price = whole(v)?,
            "MaxPrice" => self.max_price = whole(v)?,
            "Limit" => self.limit = whole(v)?,
            "IncludeOffSale" => {
                let LuaValue::Boolean(on) = v else {
                    return Err(expected("boolean", v));
                };
                self.off_sale = *on;
            }
            "SortType" => self.sort = item(lua, v, "CatalogSortType")?,
            "SortAggregation" => self.aggregation = item(lua, v, "CatalogSortAggregation")?,
            "CategoryFilter" => self.category = item(lua, v, "CatalogCategoryFilter")?,
            "SalesTypeFilter" => self.sales = item(lua, v, "SalesTypeFilter")?,
            "CreatorType" => self.creator_type = item(lua, v, "CreatorTypeFilter")?,
            "AssetTypes" => self.assets = items(lua, v, "AvatarAssetType")?,
            "BundleTypes" => self.bundles = items(lua, v, "BundleType")?,
            _ => return Err(missing(key)),
        }
        Ok(())
    }
}

impl UserData for LCatalogSearchParams {
    fn add_fields<F: mlua::UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", NAME);
        f.add_meta_field_with("__index", |lua| {
            api_ret(lua, |lua, args: MultiValue| {
                let (params, key) = <(UserDataRef<Self>, String)>::from_lua_multi(args, lua)?;
                params.get(lua, &key)
            })
        });
        f.add_meta_field_with("__newindex", |lua| {
            api_ret(lua, |lua, args: MultiValue| {
                let (params, key, v) =
                    <(AnyUserData, String, LuaValue)>::from_lua_multi(args, lua)?;
                params.borrow_mut::<Self>()?.set(lua, &key, &v)
            })
        });
    }

    fn add_methods<M: mlua::UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Type, |_, _, ()| Ok(NAME));
        m.add_meta_method(MetaMethod::Eq, |_, p, o: UserDataRef<Self>| Ok(*p == *o));
        m.add_meta_method(MetaMethod::ToString, |_, p, ()| {
            Ok(format!(
                "{NAME}{{SearchKeyword={}, CategoryFilter={}, SortType={}, SortAggregation={}, SalesTypeFilter={}, CreatorName={}, Limit={}, CreatorType={}, BundleTypes={}, AssetTypes={}, IncludeOffSale={}}}",
                p.keyword,
                p.category,
                p.sort,
                p.aggregation,
                p.sales,
                p.creator,
                p.limit,
                p.creator_type,
                p.bundles.join(", "),
                p.assets.join(", "),
                p.off_sale
            ))
        });
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let new = lua.create_table()?;
    new.set(
        "new",
        lua.create_function(|_, _: MultiValue| Ok(LCatalogSearchParams::default()))?,
    )?;
    lua.globals().set(NAME, new)
}
