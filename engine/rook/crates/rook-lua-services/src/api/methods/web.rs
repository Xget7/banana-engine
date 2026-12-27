use mlua::Lua;

use crate::api::methods::{RawMethod, first};
use crate::runtime::ctx::{ApiResult, ScriptError, with_world};

pub(crate) use rook_lua::api::methods::web::{json, pages, requests};

mod avatar_editor;
#[cfg(test)]
mod avatar_editor_tests;
pub(crate) mod capture;
mod config;
#[cfg(test)]
mod config_tests;
mod data_store_files;
pub(crate) mod data_stores;
pub(crate) mod filtering;
pub(crate) mod http;
mod http_options;
mod matchmaking;
mod memory_store_hash;
mod memory_store_queue;
mod memory_store_sorted;
mod memory_store_value;
mod memory_stores;
#[cfg(test)]
mod memory_stores_tests;
mod messaging;
mod platform;
mod storage_connection;
#[cfg(test)]
mod storage_tests;
mod storage_value;
mod users;
mod versioned;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            data_stores::native,
            config::native,
            http::native,
            users::native,
            filtering::native,
            matchmaking::native,
            memory_stores::native,
            messaging::native,
            avatar_editor::native,
            platform::native,
        ],
        owner,
        name,
    )
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(&[data_stores::luau_source, http::luau_source], owner, name)
}

fn ensure_server(lua: &Lua, denied: &'static str) -> ApiResult<()> {
    if with_world(lua, |world| world.is_client) {
        Err(ScriptError(denied.into()))
    } else {
        Ok(())
    }
}
