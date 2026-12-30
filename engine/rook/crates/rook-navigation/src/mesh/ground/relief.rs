use std::sync::{Arc, Mutex, PoisonError};

use glam::{DVec3, IVec2, Vec2};
use rook_physics::TerrainTriangle;
use rook_terrain::{TerrainMaterial, VOXEL_STUDS};
use rustc_hash::FxHashMap;

use super::super::cache;
use super::super::polygons::{Joining, Polygon};
use super::super::raster::{Area, Block, Grid, Window};
use super::super::regions::Field;
use super::super::{OPEN, TILE};
use super::{FOOTHOLD, Ground, WALKABLE, WATER};

const GENTLE: f64 = 0.4;
const TOUCHING: f32 = 1e-3;
const SEAM: f32 = 0.01;
const CORNER_STEPS: f64 = 10.0;
const HEIGHT_STEPS: f64 = 8.0;

#[derive(Clone, Copy)]
struct Span {
    bottom: i32,
    top: i32,
    surface: i32,
    gentle: bool,
    top_coverage: f64,
    incline_coverage: f64,
    material: &'static str,
}

pub(super) struct Relief {
    blocks: Vec<Block>,
    terrain_min_z: Option<i32>,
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
        if (known.surface, known.material == WATER) > (new.surface, new.material == WATER) {
            new.surface = known.surface;
            new.material = known.material;
        }
        if known.top > new.top {
            new.top_coverage = known.top_coverage;
            new.incline_coverage = known.incline_coverage;
        } else if known.top == new.top {
            new.top_coverage += known.top_coverage;
            new.incline_coverage += known.incline_coverage;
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

fn coverage(piece: &[DVec3]) -> f64 {
    let origin = piece[0];
    piece[1..]
        .windows(2)
        .map(|edge| (edge[0] - origin).cross(edge[1] - origin).y)
        .sum::<f64>()
        .abs()
        * 0.5
}

fn snap(p: DVec3, shifted: bool) -> DVec3 {
    let offset = (p - p.round()).abs();
    if shifted || offset.x.max(offset.z) + offset.y > 0.5 {
        return (p * CORNER_STEPS).round() / CORNER_STEPS;
    }
    let edge = |v: f64| {
        if (v - v.round()).abs() <= 0.5 / CORNER_STEPS {
            v.round()
        } else {
            v
        }
    };
    DVec3::new(
        edge(p.x),
        (p.y * HEIGHT_STEPS).round() / HEIGHT_STEPS,
        edge(p.z),
    )
}

fn rasterise(
    triangle: &TerrainTriangle,
    ring: Window,
    minimum_up: f64,
    mut put: impl FnMut(IVec2, Span),
) {
    let shifted = TerrainMaterial::ALL
        .into_iter()
        .find(|m| m.name() == triangle.material)
        .is_some_and(|m| m.look().shift > 0.0);
    let corners = triangle
        .corners
        .map(|corner| snap(corner.as_dvec3(), shifted));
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
            let peak = heights().fold(f64::NEG_INFINITY, f64::max);
            let top = peak.ceil() as i32;
            let level = top.max(bottom + 1);
            let lip = normal.y < f64::from(WALKABLE) && level.rem_euclid(VOXEL_STUDS as i32) == 1;
            let incline =
                normal.y < std::f64::consts::FRAC_1_SQRT_2 && peak <= f64::from(level) - 0.5;
            let area = if lip || incline {
                coverage(&piece)
            } else {
                1.0
            };
            put(
                IVec2::new(x, z),
                Span {
                    bottom,
                    top: level,
                    surface: top,
                    gentle: normal.y > minimum_up,
                    top_coverage: if lip { area } else { 1.0 },
                    incline_coverage: if incline { area } else { 1.0 },
                    material: triangle.material,
                },
            );
        }
    }
}

fn trim_edge(spans: &mut [Vec<Span>], width: usize) {
    let (outside, inside) = spans.split_at_mut(width);
    for column in outside {
        column.clear();
    }
    for strip in inside[1..width - 1]
        .as_chunks_mut::<{ VOXEL_STUDS as usize }>()
        .0
    {
        let tops: Vec<_> = strip
            .iter()
            .flatten()
            .filter(|span| span.gentle)
            .map(|span| span.top)
            .collect();
        for column in strip {
            column.retain(|span| !tops.contains(&(span.top + 1)));
        }
    }
}

fn neighbours(cell: IVec2) -> impl Iterator<Item = IVec2> {
    (-1..=1).flat_map(move |z| (-1..=1).map(move |x| cell + IVec2::new(x, z)))
}

fn on_incline(areas: &Grid<Area>, heights: &Grid<i32>, at: IVec2) -> bool {
    if !areas.get(at).is_floor() {
        return false;
    }
    let run = |step: IVec2, rise: i32| {
        (1..=VOXEL_STUDS as i32)
            .take_while(|&n| {
                let p = at + n * step;
                areas.get(p).is_floor() && heights.get(p) == heights.get(at) + n * rise
            })
            .count()
    };
    [IVec2::X, IVec2::Y].into_iter().any(|axis| {
        [-1, 1]
            .into_iter()
            .any(|rise| run(axis, rise) + run(-axis, -rise) >= VOXEL_STUDS as usize)
    })
}

fn lower_lips(areas: &Grid<Area>, heights: &mut Grid<i32>, lips: &Grid<bool>) {
    let ring = heights.window;
    let sides =
        |cell: IVec2| cell.cmpeq(ring.lo).bitmask() | (cell.cmpeq(ring.hi - 1).bitmask() << 2);
    let mut seen = Grid::<bool>::new(ring);
    let mut run = Vec::new();
    for start in ring.border() {
        let top = heights.get(start);
        if top.rem_euclid(VOXEL_STUDS as i32) != 1 || seen.get(start) {
            continue;
        }
        let edge = sides(start);
        if !neighbours(start)
            .any(|p| sides(p) & edge != 0 && areas.get(p).is_floor() && heights.get(p) == top - 1)
        {
            continue;
        }
        let mut touched = edge;
        run.clear();
        run.push(start);
        seen.set(start, true);
        let mut i = 0;
        while i < run.len() {
            let cell = run[i];
            i += 1;
            touched |= sides(cell);
            for next in neighbours(cell) {
                if !seen.get(next) && heights.get(next) == top {
                    seen.set(next, true);
                    run.push(next);
                }
            }
        }
        if touched.count_ones() == 1 {
            for &cell in &run {
                if lips.get(cell) {
                    heights.set(cell, top - 1);
                }
            }
        }
    }
}

fn polygons(ground: &Ground, tile: IVec2, joining: Joining) -> Option<cache::Tile> {
    let sheets = &ground.sheets;
    let ring = Window {
        lo: tile * TILE - 1,
        hi: (tile + 1) * TILE + 1,
    };
    if !sheets.iter().any(|sheet| !sheet.triangles.is_empty()) {
        return None;
    }
    let mut spans: Vec<Vec<Span>> = vec![Vec::new(); ring.cells()];
    let overlaps = |sheet: &&Arc<super::Sheet>| {
        sheet.origin.cmplt(ring.hi).all() && (sheet.origin + sheet.size).cmpgt(ring.lo).all()
    };
    let minimum_up = if matches!(joining, Joining::First)
        && !ring
            .iter()
            .any(|cell| ground.level.areas.get(cell).is_barred())
    {
        f64::from(FOOTHOLD)
    } else {
        GENTLE
    };
    for triangle in sheets
        .iter()
        .filter(overlaps)
        .flat_map(|sheet| &sheet.triangles)
    {
        rasterise(triangle, ring, minimum_up, |cell, span| {
            if let Some(at) = ring.index(cell) {
                stack(&mut spans[at], span);
            }
        });
    }
    if ground.relief.terrain_min_z == Some(tile.y * TILE) {
        trim_edge(&mut spans, (ring.hi.x - ring.lo.x) as usize);
    }
    for block in &ground.relief.blocks {
        for cell in block.cells(ring) {
            let span = Span {
                bottom: block.bottom,
                top: block.top,
                surface: block.top,
                gentle: true,
                top_coverage: 1.0,
                incline_coverage: 1.0,
                material: block.material,
            };
            if let Some(at) = ring.index(cell) {
                stack(&mut spans[at], span);
            }
        }
    }
    let mut areas = Grid::new(ring);
    let mut heights = Grid::new(ring);
    let mut lips = Grid::new(ring);
    let mut edges = Vec::new();
    let mut materials: Vec<&'static str> = Vec::new();
    for (cell, spans) in ring.iter().zip(&spans) {
        let surface = ground.level.floor.get(cell).then(|| {
            (
                ground.heights.get(cell),
                ground.names[usize::from(ground.materials.get(cell))],
            )
        });
        let span = match surface {
            Some((height, _)) => (spans.iter())
                .find(|span| span.bottom as f32 <= height && height <= span.top as f32),
            None => spans.last(),
        };
        let Some(span) = span.filter(|span| span.gentle) else {
            continue;
        };
        let material = match surface {
            Some((_, material))
                if ground.painted.contains(&tile)
                    && material != WATER
                    && span.material != WATER =>
            {
                material
            }
            _ => span.material,
        };
        let known = materials.iter().position(|&known| known == material);
        let zone = known.unwrap_or_else(|| {
            materials.push(material);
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
        if span.incline_coverage < 0.75 {
            edges.push(cell);
        }
        if span.top_coverage < 1.0 - 1e-6 {
            lips.set(cell, true);
        }
    }
    if matches!(joining, Joining::Shortest) {
        edges.retain(|&cell| neighbours(cell).any(|p| on_incline(&areas, &heights, p)));
        for cell in edges {
            heights.set(cell, heights.get(cell) - 1);
            lips.set(cell, false);
        }
        lower_lips(&areas, &mut heights, &lips);
    }
    let field = Field {
        areas: &areas,
        heights: Some(&heights),
    };
    let mut built = cache::polygonise(field, tile, joining)?;
    if matches!(joining, Joining::First) {
        for polygon in &mut built.polygons {
            let material = materials[usize::from(polygon.area.zone)];
            if let Some(index) = ground.names.iter().position(|&name| name == material) {
                polygon.area.zone = ground.zones[index];
            } else {
                polygon.area = Area::default();
            }
        }
    }
    Some(built)
}

impl Relief {
    pub(super) fn new(blocks: &[(Block, bool)], terrain_min_z: Option<i32>) -> Self {
        Self {
            terrain_min_z,
            blocks: blocks
                .iter()
                .filter_map(|&(block, known)| known.then_some(block))
                .collect(),
            tiles: Mutex::default(),
        }
    }

    pub(super) fn prepare(ground: &Ground, cache: &cache::MeshCache) {
        if !ground.zones.is_empty() {
            ground.level.mesh.get_or_init(|| {
                cache::MeshCache::build(&ground.level.areas, |tile| {
                    if ground.painted.contains(&tile) {
                        polygons(ground, tile, Joining::First).map(Arc::new)
                    } else {
                        cache.tile(&ground.level.areas, tile)
                    }
                })
            });
        }
    }

    pub(super) fn height(&self, ground: &Ground, point: Vec2, surface: f32) -> Option<f32> {
        if self
            .blocks
            .iter()
            .any(|block| block.surface == surface && block.covers(point.floor().as_ivec2()))
        {
            return None;
        }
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
            let known = kept.entry(tile).or_insert_with(|| {
                Arc::new(
                    polygons(ground, tile, Joining::Shortest)
                        .map_or_else(Vec::new, |tile| tile.polygons),
                )
            });
            for polygon in known.iter() {
                let Some(distance) = polygon.meets(point) else {
                    continue;
                };
                let Some(height) = polygon.height_at(point) else {
                    continue;
                };
                let off = distance + (height - surface).abs();
                if best.is_none_or(|(least, previous)| {
                    if (least - off).abs() < SEAM
                        && self.blocks.iter().any(|block| {
                            block.top as f32 == previous.max(height)
                                && super::corner_cells(point.round().as_ivec2())
                                    .any(|cell| block.covers(cell))
                        })
                    {
                        height > previous
                    } else {
                        off < least
                    }
                }) {
                    best = Some((off, height));
                }
            }
        }
        best.map(|(_, height)| height)
    }
}
