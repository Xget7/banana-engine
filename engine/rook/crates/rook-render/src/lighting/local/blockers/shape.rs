//! A blocker's shape: a part's box in the world, and the voxels it covers.

use super::*;

/// A part as the voxels see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::lighting::local) struct Blocker {
    pub(in crate::lighting::local) center: Vec3,
    /// The box's axes (unit columns).
    pub(in crate::lighting::local) axes: Mat3,
    /// Half the box along each axis, at least half a voxel, so a thin roof
    /// or wall still blocks a layer of voxels (in Studio a 0.2-stud roof
    /// blocks the sky and the sun as a thick one does).
    pub(in crate::lighting::local) half: Vec3,
    pub(in crate::lighting::local) min: Vec3,
    pub(in crate::lighting::local) max: Vec3,
    /// The box as it is, axis-aligned (for a rotated part, around it).
    pub(in crate::lighting::local) true_min: Vec3,
    pub(in crate::lighting::local) true_max: Vec3,
    pub(in crate::lighting::local) true_half: Vec3,
    pub(in crate::lighting::local) wedge: bool,
}

impl Blocker {
    /// A box centered at `center` along `axes`, `half` its size each way.
    pub(in crate::lighting::local) fn of_box(center: Vec3, axes: Mat3, true_half: Vec3) -> Self {
        let half = true_half.max(Vec3::splat(VOXEL * 0.5));
        let extent = rook_types::box_reach(axes, half);
        let true_extent = rook_types::box_reach(axes, true_half);
        Self {
            center,
            axes,
            half,
            min: center - extent,
            max: center + extent,
            true_min: center - true_extent,
            true_max: center + true_extent,
            true_half,
            wedge: false,
        }
    }

    /// The voxels whose centers it may hold.
    pub(in crate::lighting::local) fn centers(&self) -> Span {
        let lo = ((self.min - VOXEL * 0.5) / VOXEL).ceil().as_ivec3();
        let hi = ((self.max - VOXEL * 0.5) / VOXEL).floor().as_ivec3();
        (lo, hi)
    }

    pub(in crate::lighting::local) fn cells(&self) -> Span {
        let (lo, hi) = self.centers();
        let first = (self.true_min / VOXEL).floor().as_ivec3();
        let last = (self.true_max / VOXEL).ceil().as_ivec3() - 1;
        (lo.min(first), hi.max(last))
    }

    /// Whether its axes are the world's, in some order.
    pub(in crate::lighting::local) fn aligned(&self) -> bool {
        [self.axes.x_axis, self.axes.y_axis, self.axes.z_axis]
            .iter()
            .all(|a| a.abs().max_element() > 0.9999)
    }

    /// The voxels it fills whole, if it is aligned with the world (their
    /// centers are inside it too); `None` if none are.
    pub(super) fn whole(&self) -> Option<Span> {
        if !self.aligned() {
            return None;
        }
        let lo = (self.true_min / VOXEL).ceil().as_ivec3();
        let hi = (self.true_max / VOXEL).floor().as_ivec3() - 1;
        (!lo.cmpgt(hi).any()).then_some((lo, hi))
    }
}

pub(super) struct Shares {
    boxed: bool,
    to_local: Mat3,
    reach: Vec3,
}

impl Shares {
    pub(super) fn of(b: &Blocker) -> Self {
        let to_local = b.axes.transpose();
        let spread = Mat3::from_cols(
            to_local.x_axis.abs(),
            to_local.y_axis.abs(),
            to_local.z_axis.abs(),
        );
        Self {
            boxed: b.aligned() && !b.wedge,
            to_local,
            reach: spread * Vec3::splat(VOXEL * 0.5),
        }
    }

    pub(super) fn of_voxel(&self, b: &Blocker, k: IVec3) -> [u16; 3] {
        let low = k.as_vec3() * VOXEL;
        let overlap = b.true_max.min(low + VOXEL) - b.true_min.max(low);
        if overlap.min_element() <= 1e-3 {
            return [0; 3];
        }
        if self.boxed {
            let filled = overlap / VOXEL;
            let held = overlap / (b.true_max - b.true_min).min(Vec3::splat(VOXEL));
            let part = |v: f32| (v * 255.0 + 0.5) as u16;
            return [
                part(filled.x * filled.z * held.y),
                part(filled.y * filled.z * held.x),
                part(filled.x * filled.y * held.z),
            ];
        }
        let middle = self.to_local * (low + VOXEL * 0.5 - b.center);
        let (hy, hz) = (b.true_half.y, b.true_half.z);
        let apart = (middle.abs() - self.reach).cmpge(b.true_half).any();
        let inside = (middle.abs() + self.reach).cmple(b.true_half).all();
        let slope = middle.y * hz - middle.z * hy;
        let across = self.reach.y * hz + self.reach.z * hy;
        if apart || (b.wedge && slope >= across) {
            return [0; 3];
        }
        if inside && (!b.wedge || slope <= -across) {
            return [255; 3];
        }
        [(1, 0, 2), (0, 1, 2), (2, 0, 1)].map(|(along, u, v)| self.covered(b, low, along, u, v))
    }

    fn covered(&self, b: &Blocker, low: Vec3, along: usize, u: usize, v: usize) -> u16 {
        const ACROSS: u32 = 4;
        let mut step = Vec3::ZERO;
        step[along] = VOXEL;
        let step = self.to_local * step;
        let mut covered = 0;
        for i in 0..ACROSS * ACROSS {
            let mut at = low;
            at[u] += ((i % ACROSS) as f32 + 0.5) * (VOXEL / ACROSS as f32);
            at[v] += ((i / ACROSS) as f32 + 0.5) * (VOXEL / ACROSS as f32);
            covered += u16::from(b.crosses(self.to_local * (at - b.center), step));
        }
        (covered * 255 + 8) / 16
    }
}

impl Blocker {
    fn crosses(&self, from: Vec3, step: Vec3) -> bool {
        let (mut near, mut far) = (0.0f32, 1.0f32);
        for axis in 0..3 {
            let (o, d, h) = (from[axis], step[axis], self.true_half[axis]);
            if d.abs() < 1e-6 {
                if o.abs() > h {
                    return false;
                }
            } else {
                let (a, b) = ((-h - o) / d, (h - o) / d);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
        }
        if self.wedge {
            let slope = |v: Vec3| v.y * self.true_half.z - v.z * self.true_half.y;
            let (start, rise) = (slope(from), slope(step));
            if rise.abs() < 1e-6 {
                if start > 0.0 {
                    return false;
                }
            } else if rise > 0.0 {
                far = far.min(-start / rise);
            } else {
                near = near.max(-start / rise);
            }
        }
        near < far
    }
}

/// A mesh's box in its own space (center, half size); `None` for terrain
/// or a mesh with no vertex that is a number.
pub(super) fn mesh_bounds(mesh: &Mesh) -> Option<(Vec3, Vec3)> {
    if mesh.terrain.is_some() {
        return None;
    }
    let (min, max) = crate::mesh::bounds_of(mesh.positions.iter().copied())?;
    Some(((min + max) * 0.5, (max - min) * 0.5))
}

impl Blockers {
    /// Which parts block: opaque ones that cast shadows (measured: a roof
    /// with `CastShadow` off blocks nothing, nor does such a post block
    /// lights with `Shadows`; a roof at Transparency 0.5 blocks only a
    /// tenth or so), as boxes; balls, cylinders and unions block
    /// their whole box (Approximation).
    pub(super) fn blocker(&mut self, part: &PartInstance, scene: &Scene) -> Option<Blocker> {
        // A ViewportFrame's parts are in a world of their own.
        if part.space != Space::Workspace
            || !part.cast_shadow
            || part.over
            || part.transparency >= 0.5
        {
            return None;
        }
        if !matches!(part.layer, Layer::Base) {
            return None;
        }
        let (center, half) = match part.shape {
            DrawShape::Part(_) => (Vec3::ZERO, part.size * 0.5),
            DrawShape::File(hash) => {
                let (center, half) = match self.bounds.get(&hash) {
                    Some(bounds) => (*bounds)?,
                    // Not loaded yet: the part comes back when it is.
                    None => {
                        let bounds = mesh_bounds(scene.meshes.get(&hash)?);
                        self.bounds.insert(hash, bounds);
                        bounds?
                    }
                };
                (center * part.size, half * part.size.abs())
            }
            DrawShape::Head | DrawShape::Truss(_) | DrawShape::Adorn(_) => return None,
        };
        let axes = part.rotation;
        let mut b = Blocker::of_box(part.position + axes * center, axes, half);
        b.wedge = part.shape == DrawShape::Part(PartShape::Wedge);
        // Voxel spans are i32s, grown and shrunk by one; a part parked
        // past `REACH` (a float's range away, say) is in no grid's voxels.
        let within = |v: Vec3| v.abs().cmplt(Vec3::splat(REACH)).all();
        (within(b.min) && within(b.max)).then_some(b)
    }
}
