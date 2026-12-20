//! Opaque DataModel-scoped content: a frozen copy of an EditableMesh or
//! EditableImage made by `AssetService:CreateDataModelContentAsync`.
//! Scripts see only a Content value with SourceType Opaque; the copy is
//! held by the DataModel until it ends.

use crate::{Dom, EditableImage, EditableMesh, InstanceId};
use rook_types::{InstanceRef, Value};

/// High 64 bits marking a Content object reference as a Rook instance
/// handle (ASCII "ROOK") rather than a file referent, which names no Rook
/// instance.
const ROOK_REF_TAG: u64 = 0x524f_4f4b;

/// A `Content` object reference naming Rook instance `id`.
pub fn object_ref(id: InstanceId) -> rbx_types::Ref {
    rbx_types::Ref::some((u128::from(ROOK_REF_TAG) << 64) | u128::from(id.to_ref().0))
}

/// The Rook instance a `Content` object reference names, if it names one.
pub fn content_object_id(reference: &rbx_types::Ref) -> Option<InstanceId> {
    let value = u128::from_str_radix(&reference.to_string(), 16).ok()?;
    if u64::try_from(value >> 64).ok()? != ROOK_REF_TAG {
        return None;
    }
    Some(InstanceId::from_ref(InstanceRef(
        (value & u128::from(u64::MAX)) as u64,
    )))
}

impl Dom {
    /// The Rook instance `id`'s content property `name` refers to as an
    /// object, if it holds one.
    pub fn content_object_property(&self, id: InstanceId, name: &str) -> Option<InstanceId> {
        self.read_by_name(id, name, |value| match value {
            Value::Content(content) => content
                .as_object()
                .and_then(|reference| content_object_id(&reference)),
            _ => None,
        })
    }

    /// The first of `names` holding a Content object reference to a Rook
    /// instance.
    pub fn content_object_property_any(
        &self,
        id: InstanceId,
        names: &[&str],
    ) -> Option<InstanceId> {
        names
            .iter()
            .find_map(|name| self.content_object_property(id, name))
    }
}

/// The prefix of the URI a script-visible opaque Content carries; it is
/// hidden from scripts and decoded by `Content`'s view and AssetService.
pub const OPAQUE_CONTENT_PREFIX: &str = "rbxrookopaque://";

#[derive(Debug, Clone)]
pub enum OpaqueContent {
    Mesh(Box<EditableMesh>),
    Image(EditableImage),
}
