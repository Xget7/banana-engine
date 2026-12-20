/// Why an EditableMesh operation failed. Script error wording is checked
/// in `rook-lua`; these texts say which element or limit was at fault
/// (Inference: Studio's exact texts are not in the Creator Hub).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MeshError {
    #[error("Invalid {kind} ID {id}")]
    InvalidId { kind: &'static str, id: i64 },
    #[error("{0}")]
    InvalidArgument(String),
    #[error("EditableMesh cannot contain more than {limit} {element}")]
    Limit { limit: u32, element: &'static str },
    #[error("Cannot modify topology of a fixed-size EditableMesh")]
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
