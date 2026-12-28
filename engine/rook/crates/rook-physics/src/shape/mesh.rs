use std::cell::RefCell;

use glam::Vec3;
use rapier3d::parry::transformation::try_convex_hull;
use rapier3d::parry::transformation::vhacd::{VHACD, VHACDParameters};
use rapier3d::prelude::*;
use rook_types::Hull;
use rustc_hash::FxHashMap;

const FLAT: f32 = 1e-4;
const SPLIT_PIECES: usize = 16;
const SHEET_PATCHES: usize = 4;
const CAP_PATCHES: usize = 16;
const KEPT_CUTS: usize = 64;

type CutKey = (MeshHulls, blake3::Hash);

thread_local! {
    static CUTS: RefCell<FxHashMap<CutKey, Vec<Hull>>> = RefCell::default();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeshHulls {
    Whole,
    Approximate,
    Decomposed,
}

pub fn mesh_hulls(triangles: &[[Vec3; 3]], detail: MeshHulls) -> Vec<Hull> {
    let vertices: Vec<u8> = triangles
        .iter()
        .flatten()
        .flat_map(|p| p.to_array().map(f32::to_le_bytes))
        .flatten()
        .collect();
    let key = (detail, blake3::hash(&vertices));
    if let Some(hulls) = CUTS.with_borrow(|cuts| cuts.get(&key).cloned()) {
        return hulls;
    }
    let hulls = cut_hulls(triangles, detail);
    CUTS.with_borrow_mut(|cuts| {
        if cuts.len() >= KEPT_CUTS {
            cuts.clear();
        }
        cuts.insert(key, hulls.clone());
    });
    hulls
}

fn cut_hulls(triangles: &[[Vec3; 3]], detail: MeshHulls) -> Vec<Hull> {
    let points: Vec<Vector> = triangles.iter().flatten().copied().collect();
    let Some(whole) = hull(&points) else {
        return Vec::new();
    };
    let convex = is_convex(triangles, &whole);
    let kept = match detail {
        MeshHulls::Whole => true,
        MeshHulls::Approximate => convex && super::split::is_solid(triangles),
        MeshHulls::Decomposed => convex,
    };
    if kept {
        return vec![whole];
    }
    if convex && detail == MeshHulls::Approximate {
        return sheet_patches(triangles).unwrap_or_else(|| vec![whole]);
    }
    let cut = match detail {
        _ if convex => None,
        MeshHulls::Decomposed => super::split::split_exact(triangles),
        _ => super::split::split(triangles, SPLIT_PIECES),
    };
    if let Some(pieces) = cut {
        return pieces;
    }
    let faces: Vec<[u32; 3]> = (0..triangles.len() as u32)
        .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
        .collect();
    let split = VHACD::decompose(&VHACDParameters::default(), &points, &faces, true);
    let parts = split.compute_primitive_intersections(&points, &faces);
    let pieces: Vec<Hull> = parts.iter().filter_map(|part| hull(part)).collect();
    if pieces.is_empty() {
        vec![whole]
    } else {
        pieces
    }
}

fn sheet_patches(triangles: &[[Vec3; 3]]) -> Option<Vec<Hull>> {
    patch_hulls(triangles, CAP_PATCHES)?;
    patch_hulls(triangles, SHEET_PATCHES)
}

fn patch_hulls(triangles: &[[Vec3; 3]], count: usize) -> Option<Vec<Hull>> {
    let center = |t: &[Vec3; 3]| (t[0] + t[1] + t[2]) / 3.0;
    let spread = |patch: &[[Vec3; 3]]| {
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in patch.iter().map(center) {
            low = low.min(p);
            high = high.max(p);
        }
        high - low
    };
    let mut patches = vec![triangles.to_vec()];
    while patches.len() < count {
        let widest = patches
            .iter()
            .enumerate()
            .filter(|(_, patch)| patch.len() > 1)
            .map(|(i, patch)| (i, spread(patch)))
            .max_by(|a, b| a.1.max_element().total_cmp(&b.1.max_element()));
        let Some((i, size)) = widest else {
            break;
        };
        let axis = size.max_position();
        let patch = &mut patches[i];
        patch.sort_by(|a, b| center(a)[axis].total_cmp(&center(b)[axis]));
        let upper = patch.split_off(patch.len() / 2);
        patches.push(upper);
    }
    patches
        .iter()
        .map(|patch| hull(&patch.iter().flatten().copied().collect::<Vec<_>>()))
        .collect()
}

pub fn box_hull(low: Vec3, high: Vec3) -> Option<Hull> {
    let corners: Vec<Vector> = (0..8)
        .map(|i| {
            Vec3::new(
                if i & 1 == 0 { low.x } else { high.x },
                if i & 2 == 0 { low.y } else { high.y },
                if i & 4 == 0 { low.z } else { high.z },
            )
        })
        .collect();
    hull(&corners)
}

pub(super) fn hull(points: &[Vector]) -> Option<Hull> {
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for &p in points {
        low = low.min(p);
        high = high.max(p);
    }
    let bounds = high - low;
    if !bounds.is_finite() || bounds.min_element() <= FLAT * bounds.max_element() {
        return None;
    }
    let (positions, faces) = try_convex_hull(points).ok()?;
    let volume: f32 = faces
        .iter()
        .map(|f| {
            let [a, b, c] = f.map(|i| positions[i as usize] - low);
            a.dot(b.cross(c)) / 6.0
        })
        .sum();
    (volume.abs() > FLAT * bounds.element_product()).then(|| Hull {
        positions: positions.iter().map(Vec3::to_array).collect(),
        indices: faces.into_iter().flatten().collect(),
    })
}

fn is_convex(triangles: &[[Vec3; 3]], whole: &Hull) -> bool {
    let corners: Vec<Vec3> = whole
        .positions
        .iter()
        .map(|&p| Vec3::from_array(p))
        .collect();
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for &p in &corners {
        low = low.min(p);
        high = high.max(p);
    }
    let slack = FLAT * (high - low).max_element();
    triangles.iter().all(|&[a, b, c]| {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let (mut under, mut over) = (0.0_f32, 0.0_f32);
        for &p in &corners {
            let height = normal.dot(p - a);
            under = under.min(height);
            over = over.max(height);
        }
        under >= -slack || over <= slack
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [[Vec3; 3]; 2] {
        [[a, b, c], [a, c, d]]
    }

    fn prism(outline: &[(f32, f32)], fan: &[[usize; 3]]) -> Vec<[Vec3; 3]> {
        let at = |i: usize, z: f32| Vec3::new(outline[i].0, outline[i].1, z);
        let mut out = Vec::new();
        for &[a, b, c] in fan {
            out.push([at(a, 1.0), at(b, 1.0), at(c, 1.0)]);
            out.push([at(a, -1.0), at(c, -1.0), at(b, -1.0)]);
        }
        for i in 0..outline.len() {
            let j = (i + 1) % outline.len();
            out.extend(quad(at(i, -1.0), at(j, -1.0), at(j, 1.0), at(i, 1.0)));
        }
        out
    }

    fn block() -> Vec<[Vec3; 3]> {
        prism(
            &[(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)],
            &[[0, 1, 2], [0, 2, 3]],
        )
    }

    fn corner() -> Vec<[Vec3; 3]> {
        prism(
            &[
                (0.0, 0.0),
                (6.0, 0.0),
                (6.0, 1.0),
                (1.0, 1.0),
                (1.0, 6.0),
                (0.0, 6.0),
            ],
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
        )
    }

    fn inside(hulls: &[Hull], p: Vec3) -> bool {
        hulls.iter().any(|h| {
            h.indices.as_chunks::<3>().0.iter().all(|f| {
                let [a, b, c] = f.map(|i| Vec3::from_array(h.positions[i as usize]));
                (b - a).cross(c - a).dot(p - a) <= 1e-3
            })
        })
    }

    #[test]
    fn a_convex_mesh_is_one_hull_at_its_own_origin() {
        for detail in [MeshHulls::Whole, MeshHulls::Decomposed] {
            let hulls = mesh_hulls(&block(), detail);
            assert_eq!(hulls.len(), 1);
            assert_eq!(hulls[0].positions.len(), 8);
            assert!(inside(&hulls, Vec3::new(3.9, 1.9, 0.9)));
            assert!(!inside(&hulls, Vec3::new(-0.1, 1.0, 0.0)));
        }
    }

    #[test]
    fn a_curved_open_sheet_is_cut_into_quadrants_and_a_flat_sided_one_is_capped() {
        let ring = |step: usize, turn: usize| {
            let t = std::f32::consts::FRAC_PI_2 * step as f32 / 6.0;
            let a = std::f32::consts::TAU * turn as f32 / 16.0;
            Vec3::new(
                6.0 * t.sin() * a.cos(),
                3.0 - 6.0 * t.cos(),
                6.0 * t.sin() * a.sin(),
            )
        };
        let mut bowl = Vec::new();
        for turn in 0..16 {
            bowl.push([ring(0, 0), ring(1, turn), ring(1, turn + 1)]);
            for step in 1..6 {
                bowl.extend(quad(
                    ring(step, turn),
                    ring(step + 1, turn),
                    ring(step + 1, turn + 1),
                    ring(step, turn + 1),
                ));
            }
        }
        let hulls = mesh_hulls(&bowl, MeshHulls::Approximate);
        assert_eq!(hulls.len(), 4);
        assert!(inside(&hulls, Vec3::new(1.5, -0.1, 1.5)));
        assert!(!inside(&hulls, Vec3::new(1.5, 0.2, 1.5)));

        let open_box: Vec<_> = block()
            .into_iter()
            .filter(|t| !t.iter().all(|p| p.y == 2.0))
            .collect();
        assert_eq!(mesh_hulls(&open_box, MeshHulls::Approximate).len(), 1);

        let mut tiled = Vec::new();
        for triangle in &open_box {
            let [a, b, c] = *triangle;
            let (ab, bc, ca) = ((a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0);
            for [a, b, c] in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                let (ab, bc, ca) = ((a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0);
                tiled.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
        }
        assert_eq!(mesh_hulls(&tiled, MeshHulls::Approximate).len(), 1);
    }

    #[test]
    fn only_decomposition_keeps_a_notch_open() {
        let notch = Vec3::new(2.5, 2.5, 0.0);
        let whole = mesh_hulls(&corner(), MeshHulls::Whole);
        assert_eq!(whole.len(), 1);
        assert!(inside(&whole, notch));
        let split = mesh_hulls(&corner(), MeshHulls::Decomposed);
        assert!(split.len() > 1);
        assert!(!inside(&split, notch));
        assert!(inside(&split, Vec3::new(5.0, 0.5, 0.0)));
        assert!(inside(&split, Vec3::new(0.5, 5.0, 0.0)));
        assert_eq!(split, mesh_hulls(&corner(), MeshHulls::Decomposed));
    }

    #[test]
    fn a_decomposed_prism_collides_on_its_own_surface() {
        let split = mesh_hulls(&corner(), MeshHulls::Decomposed);
        for x in [2.0, 3.0, 5.0] {
            assert!(inside(&split, Vec3::new(x, 0.99, 0.0)), "under {x}");
            assert!(!inside(&split, Vec3::new(x, 1.01, 0.0)), "over {x}");
        }
    }

    fn lathe(profile: &[(f32, f32)], around: u32, turn: f32) -> Vec<[Vec3; 3]> {
        let at = |i: u32, k: usize| {
            let angle = turn + std::f32::consts::TAU * (i % around) as f32 / around as f32;
            let (radius, y) = profile[k];
            Vec3::new(radius * angle.cos(), y, radius * angle.sin())
        };
        (0..around)
            .flat_map(|i| (1..profile.len()).map(move |k| (i, k)))
            .flat_map(|(i, k)| {
                [
                    [at(i, k - 1), at(i, k), at(i + 1, k)],
                    [at(i, k - 1), at(i + 1, k), at(i + 1, k - 1)],
                ]
            })
            .filter(|[a, b, c]| (*b - *a).cross(*c - *a).length() > 1e-4)
            .collect()
    }

    #[test]
    fn a_decomposed_torus_collides_on_its_own_surface() {
        let profile: Vec<(f32, f32)> = (0..=6)
            .map(|i| {
                let t = std::f32::consts::TAU * (i % 6) as f32 / 6.0;
                (5.0 + 1.5 * t.cos(), 1.5 * t.sin())
            })
            .collect();
        let torus = lathe(&profile, 16, 0.0);
        let hulls = mesh_hulls(&torus, MeshHulls::Decomposed);
        for &[a, b, c] in &torus {
            let on = (a + b + c) / 3.0;
            let tube = Vec3::new(on.x, 0.0, on.z).normalize() * 5.0;
            let toward = (tube - on).normalize() * 0.02;
            assert!(inside(&hulls, on + toward), "under {on}");
            assert!(!inside(&hulls, on - toward), "over {on}");
        }
    }

    #[test]
    fn default_fidelity_hollows_an_open_bowl_and_keeps_a_lid_on_an_open_box() {
        let profile: Vec<(f32, f32)> = (0..=6)
            .map(|i| {
                let t = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
                (6.0 * t.sin(), 3.0 - 6.0 * t.cos())
            })
            .collect();
        let bowl = lathe(&profile, 16, 0.0);
        let corner = 4.0 * std::f32::consts::SQRT_2;
        let open_box = lathe(
            &[(0.0, -2.0), (corner, -2.0), (corner, 2.0)],
            4,
            std::f32::consts::FRAC_PI_4,
        );
        for (mesh, detail, filled) in [
            (&bowl, MeshHulls::Approximate, false),
            (&bowl, MeshHulls::Decomposed, true),
            (&open_box, MeshHulls::Approximate, true),
        ] {
            let hulls = mesh_hulls(mesh, detail);
            assert!(hulls.len() <= 16, "{detail:?} {}", hulls.len());
            assert_eq!(
                inside(&hulls, Vec3::new(0.0, 0.5, 0.1)),
                filled,
                "{detail:?}"
            );
        }
    }

    #[test]
    fn a_mesh_without_volume_has_no_hull() {
        assert!(mesh_hulls(&[], MeshHulls::Whole).is_empty());
        let flat = [[Vec3::ZERO, Vec3::X, Vec3::Y]];
        assert!(mesh_hulls(&flat, MeshHulls::Whole).is_empty());
        assert!(mesh_hulls(&flat, MeshHulls::Decomposed).is_empty());
        assert_eq!(box_hull(Vec3::ZERO, Vec3::new(1.0, 1.0, 0.0)), None);
    }
}
