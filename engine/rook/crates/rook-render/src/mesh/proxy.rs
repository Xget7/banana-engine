//! Distant mesh silhouettes. Cluster in object space once, before the mesh
//! enters the GPU pool. Use existing vertices so every instance, including
//! image layers on an architectural union, can share the same index range.

use super::MeshData;
use crate::{Aabb, GpuMesh, MeshPool};
use glam::Vec3;
use rustc_hash::FxHashSet;

/// Limit a six-cell proxy to about eight pixels per cell. Retain the
/// angular limit on small canvases. Zoom and large canvases tighten it.
pub(crate) fn diagonal_ratio_squared(studs_per_pixel: f32) -> f32 {
    (48. * studs_per_pixel).clamp(0., 0.1).powi(2)
}

pub(crate) fn distant(eye: Vec3, bounds: Aabb, ratio_squared: f32) -> bool {
    if bounds.is_empty() {
        return false;
    }
    let d2 = eye.distance_squared(eye.clamp(bounds.min, bounds.max));
    d2.is_finite()
        && d2 > 400. * 400.
        && (bounds.max - bounds.min).length_squared() < d2 * ratio_squared
}

pub(crate) fn upload(pool: &mut MeshPool, mut data: MeshData) -> GpuMesh {
    let count = data.indices.len();
    let Some(indices) = cluster(&data) else {
        return pool.add(&data);
    };
    data.indices.extend(indices);
    let mut gpu = pool.add(&data);
    if gpu.indices.is_empty() {
        // The extra range can put a previously valid mesh over the page limit.
        data.indices.truncate(count);
        return pool.add(&data);
    }
    let start = gpu.indices.start + count as u32;
    gpu.levels.last_mut().unwrap().end = start;
    gpu.proxy = Some(start..gpu.indices.end);
    gpu
}

fn cluster(data: &MeshData) -> Option<Vec<u32>> {
    let end = data
        .levels
        .starts
        .first()
        .copied()
        .map_or(data.indices.len(), |i| i as usize);
    if !(3 * 64..=3_000_000).contains(&end) || data.vertices.len() > 100_000 {
        return None;
    }
    let source = data.indices.get(..end)?;
    let (min, max) = data.bounds();
    let scale = (max - min).max(Vec3::splat(1e-6));
    const SIDE: usize = 6;
    const CELLS: usize = SIDE * SIDE * SIDE;
    let mut best = [f32::INFINITY; CELLS];
    let mut rep = [0; CELLS];
    let mut cells = Vec::with_capacity(data.vertices.len());
    for (i, v) in data.vertices.iter().enumerate() {
        let pos = (Vec3::from(v.position) - min) / scale * (SIDE - 1) as f32;
        if !pos.is_finite() {
            return None;
        }
        let grid = pos
            .round()
            .clamp(Vec3::ZERO, Vec3::splat((SIDE - 1) as f32));
        let cell = grid.x as usize + SIDE * (grid.y as usize + SIDE * grid.z as usize);
        let error = grid.distance_squared(pos);
        if error < best[cell] {
            best[cell] = error;
            rep[cell] = i as u32;
        }
        cells.push(cell as u8);
    }
    let mut seen = FxHashSet::default();
    let mut proxy = Vec::new();
    for tri in source.as_chunks::<3>().0 {
        let mut t = [0; 3];
        for (target, &i) in t.iter_mut().zip(tri) {
            *target = *cells.get(i as usize)?;
        }
        let [a, b, c] = t;
        if a == b || b == c || c == a {
            continue;
        }
        // Cyclic permutations cover the same face. Keep opposite winding.
        if b < a && b < c {
            t.rotate_left(1);
        } else if c < a && c < b {
            t.rotate_right(1);
        }
        if seen.insert(t) {
            proxy.extend(t.map(|cell| rep[cell as usize]));
        }
    }
    (proxy.len() >= 3 && proxy.len() < end / 2).then_some(proxy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_and_prominent_meshes_keep_the_original() {
        let bounds = |distance, width| Aabb {
            min: Vec3::Z * distance,
            max: Vec3::Z * distance + Vec3::splat(width),
        };
        let small = diagonal_ratio_squared(1. / 400.);
        assert!(!distant(Vec3::ZERO, Aabb::EMPTY, small));
        assert!(!distant(Vec3::ZERO, bounds(400., 1.), small));
        assert!(!distant(Vec3::ZERO, bounds(600., 40.), small));
        assert!(distant(Vec3::ZERO, bounds(600., 5.), small));

        let building = bounds(600., 20.);
        assert!(distant(
            Vec3::ZERO,
            building,
            diagonal_ratio_squared(1. / 600.)
        ));
        assert!(!distant(
            Vec3::ZERO,
            building,
            diagonal_ratio_squared(1. / 1200.)
        ));
    }

    #[test]
    fn reduced_range_is_deterministic_and_excludes_authored_lods() {
        let mut mesh = crate::mesh::shapes::ball();
        let simplified = cluster(&mesh).unwrap();
        assert!(simplified.len() < mesh.indices.len() / 2);
        assert!(
            simplified
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len())
        );
        assert!(
            simplified
                .as_chunks::<3>()
                .0
                .iter()
                .all(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0])
        );
        mesh.levels.starts.push(mesh.indices.len() as u32);
        mesh.indices.extend([0, 1, 2]);
        assert_eq!(cluster(&mesh).unwrap(), simplified);
        mesh.indices[0] = u32::MAX;
        assert!(cluster(&mesh).is_none());
    }

    #[test]
    fn retain_both_sides_of_a_flat_wall_without_repeated_faces() {
        let mut wall = super::super::shapes::polyhedron(rook_types::PartShape::Block);
        let face = wall.indices[..3].to_vec();
        let [a, b, c] = [face[0], face[1], face[2]];
        wall.indices = [a, b, c, b, c, a, c, b, a].repeat(24);
        let indices = cluster(&wall).unwrap();
        assert_eq!(indices.len(), 6);
        wall.indices.fill(0);
        assert!(cluster(&wall).is_none());
    }
}
