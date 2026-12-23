/// Why an EditableMesh operation failed. Script error wording is checked
/// in `rook-lua`; these texts say which element or limit was at fault
/// (Inference: Studio's exact texts are not in the Creator Hub), except
/// `Invalid id` and `NotVirtual`, which are measured.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MeshError {
    #[error("Invalid id")]
    InvalidId { kind: &'static str, id: i64 },
    #[error("Only virtual bones can be used in Facs Poses, unable to use bone \"{name}\", id {id}")]
    NotVirtual { name: String, id: i64 },
    #[error("{0}")]
    InvalidArgument(String),
    #[error("EditableMesh cannot contain more than {limit} {element}")]
    Limit { limit: u32, element: &'static str },
    #[error("EditableMesh is fixed-size, adding or removing elements is not allowed in-experience")]
    FixedSize,
    #[error("EditableMesh has no vertices")]
    NoVertices,
    #[error("EditableMesh has no faces")]
    NoFaces,
}

impl MeshError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }
}
