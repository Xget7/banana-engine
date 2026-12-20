//! Stable 64-bit mesh IDs. The high 32 bits are the attribute type tag
//! and the low 32 bits count up from 1, so an ID keeps naming the same
//! element (or nothing, once removed) as the mesh changes.

/// The kind of an ID, used to tell typed attributes apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdKind {
    Vertex,
    Face,
    Normal,
    Uv,
    Color,
    Bone,
}

impl IdKind {
    const fn tag(self) -> i64 {
        match self {
            Self::Vertex => 1,
            Self::Face => 2,
            Self::Normal => 3,
            Self::Uv => 4,
            Self::Color => 5,
            Self::Bone => 6,
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Vertex => "vertex",
            Self::Face => "face",
            Self::Normal => "normal",
            Self::Uv => "UV",
            Self::Color => "color",
            Self::Bone => "bone",
        }
    }

    pub(crate) const fn prefix(self) -> &'static str {
        match self {
            Self::Vertex => "v",
            Self::Face => "f",
            Self::Normal => "n",
            Self::Uv => "u",
            Self::Color => "c",
            Self::Bone => "b",
        }
    }
}

/// The Creator Hub's `Enum.MeshAttribute`, as the batch methods take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshAttr {
    Vertex,
    Normal,
    Color,
    Uv,
    Face,
}

/// Split an ID into its kind and serial, validating only its shape.
pub(crate) fn split(id: i64) -> Option<(IdKind, u32)> {
    if id <= 0 {
        return None;
    }
    let tag = id >> 32;
    let serial = u32::try_from(id & 0xffff_ffff).ok()?;
    let kind = match tag {
        1 => IdKind::Vertex,
        2 => IdKind::Face,
        3 => IdKind::Normal,
        4 => IdKind::Uv,
        5 => IdKind::Color,
        6 => IdKind::Bone,
        _ => return None,
    };
    Some((kind, serial))
}

pub(crate) fn make(kind: IdKind, serial: u32) -> i64 {
    (kind.tag() << 32) | i64::from(serial)
}

/// Counters for new IDs, one per kind, starting at 1.
#[derive(Debug, Clone, Default)]
pub(crate) struct NextIds {
    vertex: u32,
    face: u32,
    normal: u32,
    uv: u32,
    color: u32,
    bone: u32,
}

impl NextIds {
    pub(crate) fn alloc(&mut self, kind: IdKind) -> Option<i64> {
        let slot = match kind {
            IdKind::Vertex => &mut self.vertex,
            IdKind::Face => &mut self.face,
            IdKind::Normal => &mut self.normal,
            IdKind::Uv => &mut self.uv,
            IdKind::Color => &mut self.color,
            IdKind::Bone => &mut self.bone,
        };
        *slot = slot.checked_add(1)?;
        Some(make(kind, *slot))
    }
}
