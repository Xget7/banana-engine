use glam::{DVec3, Vec3};
use rook_content::decode::mesh::union::physics;
use rook_physics::{MeshHulls, mesh_hulls};
use rook_types::{Hull, SavedCollision};

use super::{
    HULLS_START, Plane, Polygon, SolidPiece, bounds, push_hull, signed_volume, split_cell,
};

const CONCAVITY: f64 = 0.05;
const MAX_DEPTH: u32 = 10;

impl SolidPiece {
    pub fn approximate(&mut self) {
        let Ok(SavedCollision::Hulls { hulls, .. }) = physics::decode(&self.collision) else {
            return;
        };
        let cells: Vec<Vec<Polygon>> = hulls.iter().filter_map(cell).collect();
        let Some(whole) = enclosing(&cells) else {
            return;
        };
        let mut leaves = Vec::new();
        cut(&cells, volume(&whole) * CONCAVITY, 0, &mut leaves);
        if leaves.is_empty() {
            return;
        }
        self.collision.truncate(HULLS_START);
        for hull in &leaves {
            push_hull(&mut self.collision, hull);
        }
    }
}

fn point(position: [f32; 3]) -> DVec3 {
    Vec3::from(position).as_dvec3()
}

fn cell(hull: &Hull) -> Option<Vec<Polygon>> {
    let polygons: Vec<Polygon> = (hull.indices.as_chunks::<3>().0.iter())
        .filter_map(|triangle| {
            let corners = triangle.map(|i| hull.positions.get(i as usize).copied());
            let [a, b, c] = corners;
            Polygon::new(&[point(a?), point(b?), point(c?)], 1, [255; 4])
        })
        .collect();
    (polygons.len() >= 4).then_some(polygons)
}

fn enclosing(cells: &[Vec<Polygon>]) -> Option<Hull> {
    let corners: Vec<Vec3> = (cells.iter().flatten())
        .flat_map(|polygon| polygon.vertices.iter().map(|v| v.as_vec3()))
        .collect();
    let triangles: Vec<[Vec3; 3]> = (corners.chunks(3))
        .map(|c| [c[0], c[c.len() / 2], c[c.len() - 1]])
        .collect();
    mesh_hulls(&triangles, MeshHulls::Whole).into_iter().next()
}

fn volume(hull: &Hull) -> f64 {
    let polygons = cell(hull).unwrap_or_default();
    signed_volume(&polygons).abs()
}

fn cut(cells: &[Vec<Polygon>], allowed: f64, depth: u32, leaves: &mut Vec<Hull>) {
    let Some(hull) = enclosing(cells) else {
        return;
    };
    let solid: f64 = cells.iter().map(|c| signed_volume(c).abs()).sum();
    if depth >= MAX_DEPTH || volume(&hull) - solid <= allowed {
        leaves.push(hull);
        return;
    }
    let (min, max) = (cells.iter()).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), c| {
            let (low, high) = bounds(c);
            (min.min(low), max.max(high))
        },
    );
    let size = max - min;
    let longest = size.max_element() * (1.0 - 1e-6);
    let axis = (0..3).find(|&i| size[i] >= longest).unwrap_or(0);
    let mut normal = DVec3::ZERO;
    normal[axis] = 1.0;
    let plane = Plane {
        normal,
        w: (min[axis] + max[axis]) * 0.5,
    };
    let (mut front, mut back) = (Vec::new(), Vec::new());
    for cell in cells {
        let (above, below) = split_cell(cell, plane);
        front.extend(above);
        back.extend(below);
    }
    cut(&front, allowed, depth + 1, leaves);
    cut(&back, allowed, depth + 1, leaves);
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rook_content::decode::mesh::union::physics;
    use rook_types::{CFrame, PartShape, SavedCollision};

    use super::volume;
    use crate::{BooleanKind, InputSolid};

    fn block(size: Vec3) -> InputSolid {
        InputSolid {
            shape: PartShape::Block,
            frame: CFrame::IDENTITY,
            size,
            color: [255; 4],
            faces: None,
        }
    }

    #[test]
    fn an_opening_shrinks_to_what_the_mid_plane_pieces_leave() {
        for (side, opening, depth, expected) in [
            (6.0, 2.0, 2.0, 68.0),
            (6.0, 2.0, 8.0, 288.0),
            (24.0, 6.8, 4.0, 2304.0),
            (24.0, 7.6, 4.0, 2304.0 - 7.6 * 7.6 * 2.0),
        ] {
            let solids = [
                block(Vec3::new(side, side, depth)),
                block(Vec3::new(opening, opening, depth * 3.0)),
            ];
            let mut piece = BooleanKind::Subtract.run(&solids, false).unwrap().remove(0);
            piece.approximate();
            let Ok(SavedCollision::Hulls { hulls, .. }) = physics::decode(&piece.collision) else {
                panic!("no hulls");
            };
            let total: f64 = hulls.iter().map(volume).sum();
            assert!(
                (total - expected).abs() < 1e-2,
                "{side} {opening} {depth}: {total} not {expected}"
            );
        }
    }
}
