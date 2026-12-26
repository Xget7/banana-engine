//! Every Instance's own methods: the tree, attributes and tags, services, and bindables.

use crate::api::methods::{RawMethod, first};

pub mod attributes;
pub(crate) mod bindables;
pub mod collections;
pub(crate) mod custom_events;
pub(crate) mod internal_services;
mod query;
pub mod scene_analysis;
mod services;
mod style;
pub mod tree;

pub fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            tree::native,
            query::native,
            style::native,
            attributes::native,
            collections::native,
            custom_events::native,
            services::native,
            scene_analysis::native,
            bindables::native,
        ],
        owner,
        name,
    )
}

pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(
        &[
            tree::luau_source,
            services::luau_source,
            bindables::luau_source,
        ],
        owner,
        name,
    )
}
