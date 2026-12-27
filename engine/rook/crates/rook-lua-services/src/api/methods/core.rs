use crate::api::methods::{RawMethod, first, mutate};

mod core_gui;
pub(crate) mod flags;
pub(crate) mod functional_test;
mod mem_storage;
pub(crate) mod stats;
pub(crate) mod studio_test;
mod test_service;
mod verdicts;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            flags::native,
            core_gui::native,
            functional_test::native,
            stats::native,
            studio_test::native,
            test_service::native,
        ],
        owner,
        name,
    )
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    mem_storage::luau_source(owner, name)
}
