//! Roblox member functions, one folder or file per topic in `methods/`.
//!
//! Each topic's `native(owner, name)` maps a member (by the class that
//! declares it in the API dump) to its implementation, and `luau_source`
//! does the same for members written in Luau. Members without one raise
//! "not implemented in Rook yet" and are counted. *Inert* members, whose
//! effect only matters to systems Rook doesn't have, do nothing, return
//! nil and are counted separately, so scripts keep running.

use mlua::{Lua, Value as LuaValue};
use rook_dom::{DomError, InstanceId};

use super::instance::push_instance;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::threads::dispatch;
use crate::runtime::world::World;

pub(crate) mod actors;
pub(crate) mod animation;
mod asset_service;
pub(crate) mod audio;
pub(crate) mod camera;
pub(crate) mod characters;
mod chat;
pub(crate) mod content;
mod context_actions;
pub(crate) mod controller;
pub(crate) mod core;
pub(crate) mod custom_logs;
mod data_model;
mod editable_image;
mod editable_mesh;
mod effects;
mod encoding;
pub(crate) mod gui;
mod input;
pub(crate) mod input_actions;
pub(crate) mod instances;
mod lighting;
pub(crate) mod localization;
mod materials;
pub(crate) mod navigation;
mod network;
pub(crate) mod physics;
mod player_scripts;
pub(crate) mod procedural_models;
pub(crate) mod prompts;
mod reflection;
pub(crate) mod remotes;
mod replicated_first;
pub(crate) mod run_service;
pub(crate) mod script_context;
mod serialization;
mod shared_tables;
pub(crate) mod teleport;
pub(crate) mod terrain;
pub(crate) mod tools;
mod tweens;
mod unique_ids;
mod user_settings;
pub(crate) mod web;
pub(crate) mod world_drag;

pub(crate) type RawMethod = fn(&Lua, InstanceId, &Args) -> ApiResult<Outcome>;

/// Members that are accepted and ignored for now (see module docs). Each
/// one is documented in `docs/guide/stubs.md` with what will take it over;
/// a test enforces that.
const INERT: &[(&str, &str)] = &[
    // Pre-approves an asset for LoadAsset, which doesn't check approvals.
    ("InsertService", "ApproveAssetId"),
    ("InsertService", "ApproveAssetVersionId"),
    // FunctionalTest reports results to Roblox's internal test harness.
    ("FunctionalTest", "Passed"),
    ("FunctionalTest", "Failed"),
    ("FunctionalTest", "Error"),
    ("FunctionalTest", "Warn"),
    // The legacy camera's pan mode: nothing a script sees changes.
    ("Camera", "SetCameraPanMode"),
];

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if INERT.contains(&(owner, name)) {
        return Some(inert);
    }
    first(
        &[
            instances::native,
            asset_service::native,
            custom_logs::native,
            controller::native,
            physics::native,
            characters::native,
            chat::native,
            tools::native,
            camera::native,
            gui::native,
            prompts::native,
            audio::native,
            effects::native,
            editable_image::native,
            editable_mesh::native,
            materials::native,
            navigation::native,
            network::native,
            lighting::native,
            terrain::native,
            teleport::native,
            input::native,
            input_actions::native,
            context_actions::native,
            player_scripts::native,
            user_settings::native,
            remotes::native,
            replicated_first::native,
            run_service::native,
            script_context::native,
            encoding::native,
            content::native,
            web::native,
            localization::native,
            core::native,
            data_model::native,
            actors::native,
            animation::native,
            shared_tables::native,
            serialization::native,
            unique_ids::native,
            procedural_models::native,
            reflection::native,
            world_drag::native,
        ],
        owner,
        name,
    )
}

/// Methods written in Luau because they yield in ways a single Rust call
/// can't express. Each source evaluates to the method function; it gets
/// the standard library functions it uses as chunk arguments, so scripts
/// replacing globals can't break it.
pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(
        &[
            instances::luau_source,
            tweens::luau_source,
            context_actions::luau_source,
            core::luau_source,
            gui::luau_source,
            remotes::luau_source,
            web::luau_source,
        ],
        owner,
        name,
    )
}

/// The first of a topic's tables that has the member: each member is in
/// one table, so the order only decides how soon it's found.
fn first<T>(tables: &[fn(&str, &str) -> Option<T>], owner: &str, name: &str) -> Option<T> {
    tables.iter().find_map(|table| table(owner, name))
}

/// Run a DOM mutation and fire the signals it caused.
pub(crate) fn mutate<R>(
    lua: &Lua,
    f: impl FnOnce(&mut World) -> Result<R, DomError>,
) -> ApiResult<R> {
    let start = with_world(lua, |w| w.dom.journal().end());
    let result = with_world(lua, f);
    dispatch(lua, start);
    result.map_err(ScriptError::from)
}

pub(crate) fn ret_instance(lua: &Lua, id: Option<InstanceId>) -> ApiResult<Outcome> {
    match id {
        Some(id) => Outcome::ret(lua, push_instance(lua, id)?),
        None => Outcome::ret(lua, LuaValue::Nil),
    }
}

pub(crate) fn ret_instances(lua: &Lua, ids: &[InstanceId]) -> ApiResult<Outcome> {
    super::instance::ret_instance_array(lua, ids)
}

fn inert(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, ())
}

fn nil(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, LuaValue::Nil)
}

fn true_(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, true)
}

fn false_(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, false)
}

#[cfg(test)]
pub(crate) fn inert_members() -> &'static [(&'static str, &'static str)] {
    INERT
}

/// Whether a member is inert, for reports.
pub(crate) fn is_inert(owner: &str, name: &str) -> bool {
    INERT.contains(&(owner, name))
}
