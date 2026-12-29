use glam::DVec3;
use rook_types::Hull;
use rustc_hash::{FxHashMap, FxHashSet};

use super::split::{
    Cell, Face, Plane, box_cell, clip, closed_surface, halve, hull_volume, thickness,
};

const SLACK: f64 = 0.003;
const MOST_PIECES: usize = 200;
const MOST_FACES: usize = 4096;
const BALANCE: f64 = 0.1;
const SLIP: f64 = 1e-4;
const INSIDE: f64 = 0.1;
const SMALLER: f64 = 1.0 - 1e-6;

struct Solid {
    triangles: Vec<[DVec3; 3]>,
    eps: f64,
    known: FxHashMap<[i64; 3], bool>,
}

impl Solid {
    fn holds(&mut self, point: DVec3) -> bool {
        let key = point.to_array().map(|x| (x / self.eps).round() as i64);
        if let Some(&held) = self.known.get(&key) {
            return held;
        }
        let turns: f64 = self
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|p| p - point);
                let (la, lb, lc) = (a.length(), b.length(), c.length());
                let under = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
                2.0 * a.dot(b.cross(c)).atan2(under)
            })
            .sum();
        let held = turns.abs() / (4.0 * std::f64::consts::PI) > INSIDE;
        self.known.insert(key, held);
        held
    }
}

struct Part {
    faces: Vec<Face>,
    cell: Cell,
    hull: Hull,
    excess: f64,
    volume: f64,
    deepest: Option<(DVec3, DVec3)>,
}

impl Part {
    fn new(faces: Vec<Face>, cell: Cell, solid: &mut Solid) -> Option<Self> {
        let corners = cell.iter().flatten().filter(|&&p| solid.holds(p));
        let mut seen = FxHashSet::default();
        let points: Vec<_> = (faces.iter().flat_map(|f| &f.corners).chain(corners))
            .map(|p| p.as_vec3())
            .filter(|p| seen.insert(p.to_array().map(f32::to_bits)))
            .collect();
        let hull = super::mesh::hull(&points)?;
        Some(Self {
            faces,
            cell,
            volume: hull_volume(&hull),
            hull,
            excess: 0.0,
            deepest: None,
        })
    }

    fn measured(mut self, slack: f64) -> Self {
        let sides = planes(&self.hull);
        let mut worst = slack;
        for face in &self.faces {
            let middle = face.corners.iter().sum::<DVec3>() / face.corners.len() as f64;
            let normal = face.plane.normal;
            let mut depth = f64::INFINITY;
            for side in &sides {
                let along = side.normal.dot(normal);
                if along > 1e-6 {
                    depth = depth.min((-side.height(middle)).max(0.0) / along);
                    if depth <= slack {
                        break;
                    }
                }
            }
            if depth <= slack || !depth.is_finite() {
                continue;
            }
            self.excess += (depth - slack) * area(&face.corners);
            if depth > worst {
                (worst, self.deepest) = (depth, Some((middle, normal)));
            }
        }
        self
    }

    fn cuts(&self, slack: f64) -> Vec<Plane> {
        let Some((spot, normal)) = self.deepest else {
            return Vec::new();
        };
        let corners = self.cell.iter().flatten();
        let (low, high) = corners.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(l, h), &p| {
            (l.min(p), h.max(p))
        });
        let middle = (low + high) / 2.0;
        let mut out = vec![Plane {
            normal,
            offset: normal.dot(spot) + slack,
        }];
        for normal in DVec3::AXES {
            for at in [spot, middle] {
                out.push(Plane {
                    normal,
                    offset: normal.dot(at),
                });
            }
        }
        out
    }

    fn halves(&self, plane: Plane, eps: f64, solid: &mut Solid) -> Vec<Self> {
        [1.0, -1.0]
            .into_iter()
            .filter_map(|side| {
                let faces = (self.faces.iter())
                    .filter_map(|face| {
                        let (front, back) = plane.sides(&face.corners, eps);
                        let corners = match (front, back) {
                            (true, true) => clip(&face.corners, plane, side, eps).0,
                            (false, false) if face.plane.normal.dot(plane.normal) * side > 0.0 => {
                                return None;
                            }
                            (true, false) if side < 0.0 => return None,
                            (false, true) if side > 0.0 => return None,
                            _ => face.corners.clone(),
                        };
                        (corners.len() >= 3).then_some(Face {
                            corners,
                            plane: face.plane,
                        })
                    })
                    .collect();
                Self::new(faces, halve(&self.cell, plane, side, eps), solid)
            })
            .collect()
    }
}

fn planes(hull: &Hull) -> Vec<Plane> {
    let corners: Vec<DVec3> = (hull.positions.iter())
        .map(|&p| glam::Vec3::from_array(p).as_dvec3())
        .collect();
    let reach = corners.iter().map(|p| p.distance(corners[0]));
    let slip = SLIP * reach.fold(0.0, f64::max);
    (hull.indices.as_chunks::<3>().0.iter())
        .filter_map(|side| {
            let [a, b, c] = side.map(|i| corners[i as usize]);
            let normal = (b - a).cross(c - a).try_normalize()?;
            let offset = normal.dot(a);
            let plane = Plane { normal, offset };
            let bounds = corners.iter().all(|&p| plane.height(p) < slip);
            bounds.then_some(plane)
        })
        .collect()
}

fn area(corners: &[DVec3]) -> f64 {
    let around = corners[1..]
        .windows(2)
        .map(|p| (p[0] - corners[0]).cross(p[1] - corners[0]))
        .sum::<DVec3>();
    around.length() / 2.0
}

pub(super) fn split_close(triangles: &[[glam::Vec3; 3]]) -> Option<Vec<Hull>> {
    if triangles.len() > MOST_FACES {
        return None;
    }
    let surface = closed_surface(triangles)?;
    let extent = (surface.high - surface.low).max_element();
    let (eps, slack) = (thickness(extent), SLACK * extent);
    let mut solid = Solid {
        triangles: (triangles.iter())
            .map(|t| t.map(glam::Vec3::as_dvec3))
            .collect(),
        eps,
        known: FxHashMap::default(),
    };
    let bounds = box_cell(surface.low, surface.high);
    let mut parts = vec![Part::new(surface.faces, bounds, &mut solid)?.measured(slack)];
    while parts.len() < MOST_PIECES {
        let Some(at) = (0..parts.len())
            .filter(|&i| parts[i].deepest.is_some())
            .max_by(|&a, &b| parts[a].excess.total_cmp(&parts[b].excess))
        else {
            break;
        };
        let part = parts.swap_remove(at);
        let score = |halves: &Vec<Part>| {
            let sizes = halves.iter().map(|p| p.volume);
            let largest = sizes.clone().fold(0.0, f64::max);
            sizes.sum::<f64>() + BALANCE * (2.0 * largest - part.volume)
        };
        let best = (part.cuts(slack).into_iter())
            .map(|plane| part.halves(plane, eps, &mut solid))
            .filter(|halves| !halves.is_empty())
            .min_by(|a, b| score(a).total_cmp(&score(b)));
        match best {
            Some(halves) if halves.len() > 1 || halves[0].volume < part.volume * SMALLER => {
                parts.extend(halves.into_iter().map(|p| p.measured(slack)))
            }
            _ => parts.push(Part {
                deepest: None,
                ..part
            }),
        }
    }
    Some(super::split::merged(
        parts.into_iter().map(|p| p.hull).collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use std::f32::consts::{PI, TAU};

    fn lathe(profile: &[(f32, f32)], around: usize, closed: bool) -> Vec<[Vec3; 3]> {
        let at = |i: usize, j: usize| {
            let (r, y) = profile[i % profile.len()];
            let a = TAU * (j % around) as f32 / around as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        };
        let mut out = Vec::new();
        for i in 0..profile.len() - usize::from(!closed) {
            for j in 0..around {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                for t in [[a, b, c], [a, c, d]] {
                    if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                        out.push(t);
                    }
                }
            }
        }
        out
    }

    fn bowl(around: usize, steps: usize) -> Vec<[Vec3; 3]> {
        let turn = |i: usize| PI / 2.0 * i as f32 / steps as f32;
        let ring = |i: usize, r: f32| {
            let x = if i == 0 { 0.0 } else { r * turn(i).sin() };
            (x, 3.0 - r * turn(i).cos())
        };
        let outer = (0..=steps).map(|i| ring(i, 6.0));
        let inner = (0..=steps).rev().map(|i| ring(i, 5.0));
        lathe(&outer.chain(inner).collect::<Vec<_>>(), around, false)
    }

    fn torus(around: usize, section: usize) -> Vec<[Vec3; 3]> {
        let turn = |i: usize| TAU * i as f32 / section as f32;
        let ring = |i: usize| (5.0 + 1.5 * turn(i).cos(), 1.5 * turn(i).sin());
        lathe(&(0..section).map(ring).collect::<Vec<_>>(), around, true)
    }

    #[test]
    fn a_curved_mesh_with_many_faces_keeps_close_to_its_surface() {
        for (name, mesh) in [
            ("bowl of 768", bowl(24, 8)),
            ("bowl of 2048", bowl(32, 16)),
            ("torus of 768", torus(32, 12)),
            ("torus of 2000", torus(40, 25)),
        ] {
            let hulls = split_close(&mesh).unwrap();
            assert!(hulls.len() <= MOST_PIECES, "{name}: {} pieces", hulls.len());
            let sides: Vec<_> = hulls.iter().map(planes).collect();
            let buried = |t: &[Vec3; 3]| {
                let middle = (t[0] + t[1] + t[2]).as_dvec3() / 3.0;
                let under = |sides: &Vec<Plane>| {
                    let depths = sides.iter().map(|p| -p.height(middle));
                    depths.fold(f64::INFINITY, f64::min)
                };
                sides.iter().map(under).fold(f64::NEG_INFINITY, f64::max)
            };
            for depth in mesh.iter().map(buried) {
                assert!(depth.abs() < 0.1, "{name}: a face is {depth} studs off");
            }
        }
    }
}
