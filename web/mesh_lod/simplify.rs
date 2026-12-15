use super::Mesh;
use std::sync::Arc;

unsafe extern "C" {
    fn meshopt_simplifyWithAttributes(
        dst: *mut u32,
        src: *const u32,
        count: usize,
        positions: *const f32,
        vertices: usize,
        stride: usize,
        attributes: *const f32,
        attribute_stride: usize,
        weights: *const f32,
        channels: usize,
        locks: *const u8,
        target: usize,
        error: f32,
        options: u32,
        result_error: *mut f32,
    ) -> usize;
    fn meshopt_optimizeVertexCache(dst: *mut u32, src: *const u32, count: usize, vertices: usize);
}

// Each slot has a fixed distance in the renderer. Never skip a failed
// threshold or move a later, looser error limit closer to the camera.
const ERRORS: [f32; 3] = [0.005, 0.015, 0.035];

/// Returns whether the source was eligible, even if simplification could
/// not produce a smaller valid level. The worker charges only eligible work.
pub fn generate(mesh: &mut Arc<Mesh>) -> bool {
    generate_levels(mesh, false)
}

/// The two-level browser trial targets half and one fifth of the source.
/// Both profiles retain the same seam, error and minimum-size checks.
pub fn generate_levels(mesh: &mut Arc<Mesh>, two_levels: bool) -> bool {
    if super::eligible::check(mesh, false).is_err() {
        return false;
    }
    let count = mesh.indices.len();
    let vertices = mesh.positions.len();
    let attrs: Vec<[f32; 5]> = mesh
        .normals
        .iter()
        .zip(&mesh.uvs)
        .map(|(&[x, y, z], &[u, v])| [x, y, z, u, v])
        .collect();
    let weights = [0.25f32, 0.25, 0.25, 1., 1.];
    let mut dst = vec![0u32; count];
    let mut previous = count;
    let divisors: &[usize] = if two_levels { &[2, 5] } else { &[2, 4, 8] };
    for (&divisor, error) in divisors.iter().zip(ERRORS) {
        let target = (count / 3 / divisor).max(32) * 3;
        if target >= previous {
            break;
        }
        let mut measured = f32::NAN;
        // SAFETY: eligible checked every index and all stream lengths. Both
        // arrays are contiguous f32 records, dst holds count indices and
        // does not alias src. Lock open boundaries to keep seams together.
        let n = unsafe {
            meshopt_simplifyWithAttributes(
                dst.as_mut_ptr(),
                mesh.indices.as_ptr(),
                count,
                mesh.positions.as_ptr().cast(),
                vertices,
                12,
                attrs.as_ptr().cast(),
                20,
                weights.as_ptr(),
                weights.len(),
                std::ptr::null(),
                target,
                error,
                1,
                &mut measured,
            )
        };
        if !(0.0..=error).contains(&measured)
            || n < 3
            || !n.is_multiple_of(3)
            || n > previous * 9 / 10
            || dst[..n].iter().any(|&i| i as usize >= vertices)
        {
            break;
        }
        let m = Arc::make_mut(mesh);
        let start = m.indices.len();
        m.levels.starts.push(start as u32);
        m.indices.resize(start + n, 0);
        // SAFETY: dst[..n] contains complete triangles with valid indices.
        // The disjoint output was resized to hold exactly n new indices.
        unsafe {
            meshopt_optimizeVertexCache(m.indices[start..].as_mut_ptr(), dst.as_ptr(), n, vertices)
        };
        previous = n;
        // A level generated at 0.035 is reserved for Performance.
        m.levels.high_quality = (1 + m.levels.starts.len()).min(ERRORS.len()) as u8;
    }
    true
}
