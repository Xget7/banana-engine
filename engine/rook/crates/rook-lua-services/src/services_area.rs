use mlua::{Lua, Table};
use rook_dom::{Dom, InstanceId};
use rook_types::Value;
use rustc_hash::FxHashMap;

use crate::api::methods::content::preload::ContentRequests;
use crate::api::methods::core::functional_test::{self, FunctionalTests};
use crate::api::methods::core::stats::Stats;
use crate::api::methods::web::capture::Captures;
use crate::api::methods::web::filtering::{Filtered, Translated};
use crate::api::methods::web::{data_stores, http};
use crate::api::methods::{
    RawMethod, chat, content, core, first, network, replicated_first, serialization, service_calls,
    web,
};
use crate::runtime::area::{Area, AreaData, Key};
use crate::runtime::world::World;

pub const SERVICES: Key<Services> = Key::new();

#[derive(Debug, Default)]
pub struct Services {
    pub(crate) captures: Captures,
    pub(crate) content: ContentRequests,
    pub(crate) filter_results: FxHashMap<InstanceId, Filtered>,
    pub(crate) translated_results: FxHashMap<InstanceId, Translated>,
    pub(crate) functional_tests: FunctionalTests,
    pub(crate) stats: Stats,
}

impl AreaData for Services {
    fn held(&self, _: &Dom) -> Vec<InstanceId> {
        (self.translated_results.values())
            .map(|translated| translated.source)
            .collect()
    }

    fn forget(&mut self, id: InstanceId) {
        self.captures.made.retain(|&made| made != id);
        self.filter_results.remove(&id);
        self.translated_results.remove(&id);
        self.functional_tests.forget(id);
    }
}

pub(crate) static AREA: Area = Area {
    state: Some(|_| Box::new(Services::default())),
    install,
    member,
    luau_source,
    property_derived,
    unused: |w| w.area[SERVICES].captures.made.clone(),
    before_trim,
    ..Area::NONE
};

pub trait ServicesWorld {
    fn note_functional_tests(&mut self);
}

impl ServicesWorld for World {
    fn note_functional_tests(&mut self) {
        functional_test::note_changes(self);
    }
}

fn before_trim(w: &mut World) {
    let dom = &w.dom;
    let captures = &mut w.area[SERVICES].captures;
    captures.made.retain(|&id| !dom.is_destroyed(id));
    functional_test::note_changes(w);
}

fn install(lua: &Lua) -> mlua::Result<()> {
    let std: Table = lua.named_registry_value("rook.std")?;
    std.set("datastore", data_stores::datastore_helpers(lua)?)?;
    let mem_storage: Table = lua
        .load(include_str!("api/luau/mem_storage.luau"))
        .set_name("=[rook] MemStorageService")
        .call(std.clone())?;
    std.set("mem_storage", mem_storage)?;
    http::install(lua)
}

fn member(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            chat::native,
            network::native,
            replicated_first::native,
            content::native,
            web::native,
            service_calls::native,
            core::native,
            serialization::native,
        ],
        owner,
        name,
    )
}

fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(&[core::luau_source, web::luau_source], owner, name)
}

fn property_derived(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    (name == "RequestQueueSize" && w.dom.is_a(id, "ContentProvider"))
        .then(|| Value::Int32(w.area[SERVICES].content.queue_size() as i32))
}
