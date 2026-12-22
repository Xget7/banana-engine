use std::sync::Arc;

use super::*;
use crate::mesh::MeshData;
use crate::mesh::files::from_file;
use glam::Mat3;

const WELD: f32 = 1e4;
const SMOOTH: f32 = 0.985;
const FLAT: f32 = 0.9995;
const FOLD: f32 = 0.5;
const BUDGET: Budget = Budget {
    corners: 2_000_000,
    edges: 1_000_000,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    pub corners: usize,
    pub edges: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlueprintLook {
    pub lines: f32,
    pub faces: f32,
    pub opacity: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Face {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tone: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Edge {
    pub from: [f32; 3],
    pub crease: f32,
    pub to: [f32; 3],
    pub strength: f32,
    pub left: [f32; 3],
    pub start: f32,
    pub right: [f32; 3],
    pub unused: f32,
}

#[derive(Debug, Default)]
pub(crate) struct Geometry {
    pub faces: Vec<Face>,
    pub indices: Vec<u32>,
    pub edges: Vec<Edge>,
}

impl Geometry {
    pub(crate) fn of(parts: &[PartInstance], meshes: &FxHashMap<MeshHash, Arc<Mesh>>) -> Self {
        Self::within(BUDGET, parts, meshes)
    }

    pub(crate) fn within(
        budget: Budget,
        parts: &[PartInstance],
        meshes: &FxHashMap<MeshHash, Arc<Mesh>>,
    ) -> Self {
        let mut out = Self::default();
        let mut shapes: FxHashMap<DrawShape, Outline> = FxHashMap::default();
        let block = Outline::of(mesh::build(DrawShape::Part(PartShape::Block)));
        for part in parts {
            let shape = shapes.entry(part.shape).or_insert_with(|| {
                Outline::of(match part.shape {
                    DrawShape::File(hash) => {
                        meshes.get(&hash).map(|m| from_file(m)).unwrap_or_default()
                    }
                    built => mesh::build(built),
                })
            });
            if out.faces.len() + shape.data.vertices.len() <= budget.corners
                && out.edges.len() + shape.sides.len() <= budget.edges
            {
                out.add(part, shape);
            } else {
                let (lo, hi) = shape.data.bounds();
                let boxed = PartInstance {
                    position: part.position + part.rotation * ((lo + hi) / 2.0 * part.size),
                    size: (hi - lo) * part.size,
                    ..*part
                };
                out.add(&boxed, &block);
            }
        }
        out.stagger();
        out
    }

    fn add(&mut self, part: &PartInstance, shape: &Outline) {
        let size = part.size;
        let turned = Mat3::from_cols(
            part.rotation.x_axis * size.x,
            part.rotation.y_axis * size.y,
            part.rotation.z_axis * size.z,
        );
        let place = |p: Vec3| part.position + turned * p;
        let (lo, hi) = shape.data.bounds();
        let extent = ((hi - lo) * size).abs().max_element();
        let tone = Vec3::from(part.color).dot(Vec3::new(0.299, 0.587, 0.114));
        let base = self.faces.len() as u32;
        self.faces.extend(shape.data.vertices.iter().map(|v| {
            Face {
                position: place(v.position.into()).to_array(),
                normal: (part.rotation * (Vec3::from(v.normal) / size))
                    .normalize_or_zero()
                    .to_array(),
                tone,
            }
        }));
        self.indices
            .extend(shape.triangles.iter().flatten().map(|i| base + i));
        let normal = |triangle: u32| {
            let [a, b, c] = shape.triangles[triangle as usize].map(|i| turned * shape.position(i));
            (b - a).cross(c - a).normalize_or_zero()
        };
        for side in &shape.sides {
            let (left, right) = (normal(side.left), normal(side.right));
            let bend = left.dot(right);
            let open = side.left == side.right;
            if !open && bend > FLAT {
                continue;
            }
            let crease = open || !side.smooth || bend < FOLD;
            let sharp = if open || !crease {
                1.0
            } else {
                ((1.0 - bend) / 0.2).clamp(0.35, 1.0)
            };
            let broad = ((extent - 20.0) / 60.0).clamp(0.0, 1.0);
            self.edges.push(Edge {
                from: place(side.from).to_array(),
                crease: f32::from(u8::from(crease)),
                to: place(side.to).to_array(),
                strength: sharp * (1.0 - 0.45 * broad),
                left: left.to_array(),
                start: 0.0,
                right: right.to_array(),
                unused: 0.0,
            });
        }
    }

    fn stagger(&mut self) {
        let Some((lo, hi)) = mesh::bounds_of(self.edges.iter().map(|e| e.from)) else {
            return;
        };
        let reach = (hi - lo).max(Vec3::splat(1.0));
        for edge in &mut self.edges {
            let at = (Vec3::from(edge.from) - lo) / reach;
            if edge.from[1] > edge.to[1] {
                std::mem::swap(&mut edge.from, &mut edge.to);
            }
            edge.start = (at.y * 0.6 + (at.x + at.z) * 0.2).clamp(0.0, 1.0);
        }
    }
}

#[derive(Debug)]
struct Side {
    from: Vec3,
    to: Vec3,
    left: u32,
    right: u32,
    smooth: bool,
}

#[derive(Debug)]
struct Outline {
    data: MeshData,
    triangles: Vec<[u32; 3]>,
    sides: Vec<Side>,
}

impl Outline {
    fn of(data: MeshData) -> Self {
        let full = data
            .levels
            .starts
            .first()
            .map_or(data.indices.len(), |&n| n as usize);
        let at = |i: u32| Vec3::from(data.vertices[i as usize].position);
        let (lo, hi) = data.bounds();
        let grid = WELD / (hi - lo).max_element().max(1e-6);
        let weld = |i: u32| ((at(i) - lo) * grid).round().as_ivec3().to_array();
        let triangles: Vec<_> = data.indices[..full.min(data.indices.len())]
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .filter(|t| {
                t.iter()
                    .all(|&i| (i as usize) < data.vertices.len() && at(i).is_finite())
                    && (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])) != Vec3::ZERO
            })
            .collect();
        type Seen = (u32, [u32; 2]);
        let mut shared: FxHashMap<[[i32; 3]; 2], Vec<Seen>> = FxHashMap::default();
        let mut order = Vec::new();
        for (n, t) in triangles.iter().enumerate() {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (ka, kb) = (weld(a), weld(b));
                if ka == kb {
                    continue;
                }
                let (key, ends) = if ka < kb {
                    ([ka, kb], [a, b])
                } else {
                    ([kb, ka], [b, a])
                };
                let seen = shared.entry(key).or_default();
                if seen.is_empty() {
                    order.push(key);
                }
                seen.push((n as u32, ends));
            }
        }
        let shade = |i: u32| Vec3::from(data.vertices[i as usize].normal).normalize_or_zero();
        let sides = order
            .iter()
            .map(|key| {
                let seen = &shared[key];
                let (left, ends) = seen[0];
                let (right, others) = seen[seen.len() - 1];
                Side {
                    from: at(ends[0]),
                    to: at(ends[1]),
                    left,
                    right,
                    smooth: seen.len() == 2
                        && (0..2).all(|i| shade(ends[i]).dot(shade(others[i])) > SMOOTH),
                }
            })
            .collect();
        Self {
            triangles,
            sides,
            data,
        }
    }

    fn position(&self, i: u32) -> Vec3 {
        self.data.vertices[i as usize].position.into()
    }
}
