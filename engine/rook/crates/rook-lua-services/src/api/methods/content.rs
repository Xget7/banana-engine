use crate::api::methods::{RawMethod, first};
pub(crate) use rook_lua::api::methods::content::queue;

pub(crate) mod insert_service;
pub(crate) mod preload;
mod provider;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[preload::native, provider::native, insert_service::native],
        owner,
        name,
    )
}
