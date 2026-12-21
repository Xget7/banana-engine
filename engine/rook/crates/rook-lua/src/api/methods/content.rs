//! Loading content from scripts: published models (`require`, `InsertService`) and `ContentProvider`'s preloads.

use crate::api::methods::{RawMethod, first};

pub(crate) mod assets;
pub(crate) mod insert_service;
pub(crate) mod preload;
mod provider;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            preload::native,
            provider::native,
            assets::native,
            insert_service::native,
        ],
        owner,
        name,
    )
}
