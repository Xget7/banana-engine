use std::sync::{Arc, Mutex, PoisonError};

use glam::{DVec3, IVec2, Vec2};
use rook_physics::TerrainTriangle;
use rustc_hash::FxHashMap;

use super::super::cache;
use super::super::polygons::Polygon;
use super::super::raster::{Area, Grid, Window};
use super::super::regions::Field;
use super::super::{OPEN, TILE};
use super::Sheet;

const GENTLE: f64 = 0.4;
const TOUCHING: f32 = 1e-3;
const CORNER_STEPS: f64 = 10.0;

#[derive(Clone, Copy)]
struct Span {
    bottom: i32,
    top: i32,
    gentle: bool,
    material: &'static str,
}

#[derive(Default)]
pub(super) struct Relief {
    tiles: Mutex<FxHashMap<IVec2, Arc<Vec<Polygon>>>>,
}

fn clip(polygon: &[DVec3], axis: usize, limit: f64, keep: f64) -> Vec<DVec3> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    let ends = polygon.iter().zip(polygon.iter().cycle().skip(1));
    for (&a, &b) in ends {
        let (from, to) = ((a[axis] - limit) * keep, (b[axis] - limit) * keep);
        if from >= 0.0 {
            kept.push(a);
        }
        if from * to < 0.0 {
            kept.push(a + (b - a) * (from / (from - to)));
        }
    }
    kept
}

fn slice(polygon: &[DVec3], axis: usize, cell: i32) -> Vec<DVec3> {
    let low = clip(polygon, axis, f64::from(cell), 1.0);
    clip(&low, axis, f64::from(cell + 1), -1.0)
}

fn stack(spans: &mut Vec<Span>, mut new: Span) {
    let mut i = 0;
    while let Some(&known) = spans.get(i) {
        if known.bottom > new.top {
            break;
        }
        if known.top < new.bottom {
            i += 1;
            continue;
        }
        new.bottom = new.bottom.min(known.bottom);
        new.top = new.top.max(known.top);
        if new.top - known.top <= 1 {
            new.gentle |= known.gentle;
        }
        spans.remove(i);
    }
    spans.insert(i, new);
}

fn rasterise(triangle: &TerrainTriangle, ring: Window, mut put: impl FnMut(IVec2, Span)) {
    let corners = triangle
        .corners
        .map(|corner| (corner.as_dvec3() * CORNER_STEPS).round() / CORNER_STEPS);
    let [a, b, c] = corners;
    let normal = (b - a).cross(c - a).normalize_or_zero();
    if normal == DVec3::ZERO {
        return;
    }
    let cell = |point: DVec3| IVec2::new(point.x.floor() as i32, point.z.floor() as i32);
    let lo = cell(a.min(b).min(c)).max(ring.lo);
    let hi = cell(a.max(b).max(c)).min(ring.hi - 1);
    for z in lo.y..=hi.y {
        let row = slice(&corners, 2, z);
        if row.len() < 3 {
            continue;
        }
        for x in lo.x..=hi.x {
            let piece = slice(&row, 0, x);
            if piece.len() < 3 {
                continue;
            }
            let heights = || piece.iter().map(|point| point.y);
            let bottom = heights().fold(f64::INFINITY, f64::min).floor() as i32;
            let top = heights().fold(f64::NEG_INFINITY, f64::max).ceil() as i32;
            put(
                IVec2::new(x, z),
                Span {
                    bottom,
                    top: top.max(bottom + 1),
                    gentle: normal.y > GENTLE,
                    material: triangle.material,
                },
            );
        }
    }
}

fn polygons(
    sheets: &[Arc<Sheet>],
    tile: IVec2,
    floor: impl Fn(IVec2) -> Option<f32>,
) -> Vec<Polygon> {
    let ring = Window {
        lo: tile * TILE - 1,
        hi: (tile + 1) * TILE + 1,
    };
    let mut spans: Vec<Vec<Span>> = vec![Vec::new(); ring.cells()];
    for triangle in sheets.iter().flat_map(|sheet| &sheet.triangles) {
        rasterise(triangle, ring, |cell, span| {
            if let Some(at) = ring.index(cell) {
                stack(&mut spans[at], span);
            }
        });
    }
    let mut areas = Grid::new(ring);
    let mut heights = Grid::new(ring);
    let mut materials: Vec<&'static str> = Vec::new();
    for (cell, spans) in ring.iter().zip(&spans) {
        let span = match floor(cell) {
            Some(height) => (spans.iter())
                .find(|span| span.bottom as f32 <= height && height <= span.top as f32),
            None => spans.last(),
        };
        let Some(span) = span.filter(|span| span.gentle) else {
            continue;
        };
        let known = materials.iter().position(|&known| known == span.material);
        let zone = known.unwrap_or_else(|| {
            materials.push(span.material);
            materials.len() - 1
        });
        areas.set(
            cell,
            Area {
                clearance: OPEN,
                zone: zone as u8,
            },
        );
        heights.set(cell, span.top);
    }
    let field = Field {
        areas: &areas,
        heights: Some(&heights),
    };
    cache::polygonise(field, tile).map_or_else(Vec::new, |tile| tile.polygons)
}

impl Relief {
    pub(super) fn height(
        &self,
        sheets: &[Arc<Sheet>],
        floor: impl Fn(IVec2) -> Option<f32>,
        point: Vec2,
        surface: f32,
    ) -> Option<f32> {
        let mut tiles = [
            Vec2::new(-TOUCHING, -TOUCHING),
            Vec2::new(TOUCHING, -TOUCHING),
            Vec2::new(-TOUCHING, TOUCHING),
            Vec2::new(TOUCHING, TOUCHING),
        ]
        .map(|step| ((point + step) / TILE as f32).floor().as_ivec2())
        .to_vec();
        tiles.dedup();
        let mut kept = self.tiles.lock().unwrap_or_else(PoisonError::into_inner);
        let mut best: Option<(f32, f32)> = None;
        for tile in tiles {
            let known = kept
                .entry(tile)
                .or_insert_with(|| Arc::new(polygons(sheets, tile, &floor)));
            for polygon in known.iter() {
                let Some(distance) = polygon.meets(point) else {
                    continue;
                };
                let Some(height) = polygon.height_at(point) else {
                    continue;
                };
                let off = distance + (height - surface).abs();
                if best.is_none_or(|(least, _)| off < least) {
                    best = Some((off, height));
                }
            }
        }
        best.map(|(_, height)| height)
    }
}
