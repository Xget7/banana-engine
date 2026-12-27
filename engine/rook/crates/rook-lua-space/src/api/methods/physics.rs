//! Parts in the physics world: joints and assemblies, models' pivots and bounds, collision groups, and scene queries.

use crate::api::methods::{RawMethod, first, mutate};
pub(crate) use geometry_service::geometry_offset;

pub(crate) mod assemblies;
mod attachments;
mod collision_groups;
mod constraints;
mod geometry_service;
pub(crate) mod joints_service;
pub(crate) mod mesh_part;
pub(crate) mod models;
mod movers;
mod part_operation;
mod parts;
mod queries;
pub(crate) mod sensors;
mod workspace;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            models::native,
            movers::native,
            attachments::native,
            assemblies::native,
            collision_groups::native,
            constraints::native,
            geometry_service::native,
            joints_service::native,
            mesh_part::native,
            part_operation::native,
            queries::native,
            sensors::native,
            parts::native,
            workspace::native,
        ],
        owner,
        name,
    )
}
