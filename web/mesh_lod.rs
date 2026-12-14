//! Build missing index levels on the simulation side, once per mesh sent.
//! Only the render packet gets the extra levels. Physics, saved assets and
//! the original full-detail vertex and triangle order are unchanged.
use rook_content::decode::mesh::Mesh;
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

/// Keep scratch allocations and CPU work bounded on the single-threaded worker.
/// Meshes outside the budget stay at the detail supplied by the place.
pub fn prepare(frame: &mut rook_render::remote::RemoteFrame) {
    let mut budget = 60_000;
    for mesh in frame.new_meshes_mut() {
        if mesh.indices.len() > budget || !eligible(mesh) {
            continue;
        }
        budget -= mesh.indices.len();
        generate(mesh);
    }
}
fn eligible(mesh: &Mesh) -> bool {
    let n = mesh.positions.len();
    mesh.terrain.is_none()
        && mesh.faces.is_empty()
        && mesh.colors.is_empty()
        && mesh.levels.starts.is_empty()
        && (1..=60_000).contains(&n)
        && mesh.uvs.len() == n
        && mesh.normals.len() == n
        && mesh.indices.len() >= 3 * 128
        && mesh.indices.len() % 3 == 0
        && mesh.indices.iter().all(|&i| (i as usize) < n)
        && mesh
            .positions
            .iter()
            .flatten()
            .chain(mesh.normals.iter().flatten())
            .chain(mesh.uvs.iter().flatten())
            .all(|x| x.is_finite())
}

fn generate(mesh: &mut Arc<Mesh>) {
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
    for (divisor, error) in [(2, 0.005), (4, 0.015), (8, 0.035)] {
        let target = (count / 3 / divisor).max(32) * 3;
        if target >= previous {
            break;
        }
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
                std::ptr::null_mut(),
            )
        };
        if n < 3
            || n % 3 != 0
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
        // The coarsest generated level is reserved for Performance.
        m.levels.high_quality = (1 + m.levels.starts.len()).min(3) as u8;
    }
}
