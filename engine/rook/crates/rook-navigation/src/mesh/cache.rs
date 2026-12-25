use std::sync::{Arc, Mutex};

use glam::IVec2;
use rook_physics::{TerrainChunk, map_terrain};
use rustc_hash::FxHashMap;

use super::TILE;
use super::ground::{Ground, GroundKey, Sheet};
use super::outline;
use super::polygons::{self, Polygon};
use super::raster::{Area, Block, Grid, Window};
use super::regions::{self, Regions};
use super::seams;
use super::storey::Storey;
use super::{Level, MAX_OUTLINE, SMALL_REGION, TILE_BORDER};

const MAX_TILES: usize = 1024;
const MAX_HELD_CELLS: usize = 1 << 22;
const MAX_STOREYS: usize = 16;
const MAX_SHEETS: usize = 64;
const MAX_GROUNDS: usize = 32;
const ELSEWHERE: u32 = regions::BORDER_REGION - 1;

#[derive(PartialEq)]
pub(super) struct LevelKey {
    pub(super) window: Window,
    pub(super) top: i32,
    pub(super) height: u32,
    pub(super) tallest: u32,
    pub(super) painted: bool,
    pub(super) blocks: Vec<(Block, u8)>,
    pub(super) zones: Vec<(Block, bool, u8)>,
}

#[derive(Default)]
pub(crate) struct MeshCache {
    store: Mutex<Store>,
}

impl std::fmt::Debug for MeshCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MeshCache")
    }
}

#[derive(Default)]
struct Store {
    tiles: FxHashMap<TileKey, Held>,
    levels: Vec<(LevelKey, Arc<Level>)>,
    storeys: Vec<Arc<Storey>>,
    sheets: Vec<(TerrainChunk, Arc<Sheet>)>,
    grounds: Vec<(GroundKey, Arc<Ground>)>,
    round: u64,
    built: usize,
}

#[derive(PartialEq, Eq, Hash)]
struct TileKey {
    tile: IVec2,
    areas: Vec<u16>,
}

struct Held {
    tile: Option<Arc<Tile>>,
    round: u64,
}

struct Tile {
    patches: Vec<Vec<IVec2>>,
    polygons: Vec<Polygon>,
}

pub(super) type Built = (Grid<u32>, Vec<Polygon>);

impl MeshCache {
    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn built_tiles(&self) -> usize {
        self.store().built
    }

    pub(super) fn begin(&self) {
        self.store().round += 1;
    }

    pub(super) fn level(&self, key: LevelKey, raster: impl FnOnce() -> Level) -> Arc<Level> {
        let mut store = self.store();
        if let Some(at) = store.levels.iter().position(|(known, _)| *known == key) {
            let held = store.levels.remove(at);
            let level = held.1.clone();
            store.levels.push(held);
            return level;
        }
        let level = Arc::new(raster());
        let mut held = key.window.cells();
        store.levels.push((key, level.clone()));
        let mut keep = store.levels.len() - 1;
        while keep > 0 {
            held += store.levels[keep - 1].0.window.cells();
            if held > MAX_HELD_CELLS {
                break;
            }
            keep -= 1;
        }
        store.levels.drain(..keep);
        level
    }

    pub(super) fn sheets(&self, chunks: &[&TerrainChunk]) -> Vec<Arc<Sheet>> {
        let mut store = self.store();
        let kept = |store: &Store, chunk: &TerrainChunk| {
            let found = store.sheets.iter().find(|(known, _)| known == chunk);
            found.map(|(_, sheet)| sheet.clone())
        };
        let missing: Vec<&TerrainChunk> = chunks
            .iter()
            .copied()
            .filter(|chunk| kept(&store, chunk).is_none())
            .collect();
        let read = map_terrain(&missing, |chunk| Arc::new(Sheet::read(chunk)));
        let mut read = missing.into_iter().zip(read);
        let sheets = chunks
            .iter()
            .filter_map(|&chunk| {
                kept(&store, chunk).or_else(|| {
                    let (chunk, sheet) = read.next()?;
                    store.sheets.push((chunk.clone(), sheet.clone()));
                    Some(sheet)
                })
            })
            .collect();
        let spare = store.sheets.len().saturating_sub(MAX_SHEETS);
        store.sheets.drain(..spare);
        sheets
    }

    pub(super) fn ground(
        &self,
        key: GroundKey,
        raster: impl FnOnce(&GroundKey) -> Option<Ground>,
    ) -> Option<Arc<Ground>> {
        let mut store = self.store();
        if let Some((_, ground)) = store.grounds.iter().find(|(known, _)| *known == key) {
            return Some(ground.clone());
        }
        let ground = Arc::new(raster(&key)?);
        if store.grounds.len() >= MAX_GROUNDS {
            store.grounds.remove(0);
        }
        store.grounds.push((key, ground.clone()));
        Some(ground)
    }

    pub(super) fn storey(
        &self,
        level: &Arc<Level>,
        others: &[(i32, Arc<Level>)],
    ) -> Option<Arc<Storey>> {
        let known = self
            .store()
            .storeys
            .iter()
            .find(|storey| storey.of(level, others))
            .cloned();
        if let Some(storey) = known {
            return Some(storey);
        }
        let storey = Arc::new(Storey::new(self, level.clone(), others)?);
        let mut store = self.store();
        if store.storeys.len() >= MAX_STOREYS {
            store.storeys.remove(0);
        }
        store.storeys.push(storey.clone());
        Some(storey)
    }

    pub(super) fn built<'a>(&self, level: &'a Level) -> Option<&'a Built> {
        level.mesh.get_or_init(|| self.build(&level.areas)).as_ref()
    }

    fn build(&self, areas: &Grid<Area>) -> Option<Built> {
        let window = areas.window;
        let mut ids = Grid::new(window);
        let mut polygons = Vec::new();
        let mut next = 0;
        let tiles = Window {
            lo: window.lo / TILE,
            hi: window.hi / TILE,
        };
        for tile in tiles.iter() {
            let floored = (tile.y * TILE..(tile.y + 1) * TILE).any(|z| {
                areas
                    .row(z, tile.x * TILE, (tile.x + 1) * TILE)
                    .iter()
                    .any(|area| area.is_floor())
            });
            if !floored {
                continue;
            }
            let built = self.tile(areas, tile)?;
            for cells in &built.patches {
                next += 1;
                for &cell in cells {
                    ids.set(cell, next);
                }
            }
            polygons.extend(built.polygons.iter().cloned());
        }
        Some((ids, polygons))
    }

    fn tile(&self, areas: &Grid<Area>, tile: IVec2) -> Option<Arc<Tile>> {
        let ring = Window {
            lo: tile * TILE - 1,
            hi: (tile + 1) * TILE + 1,
        };
        let key = TileKey {
            tile,
            areas: packed(areas, ring),
        };
        let mut store = self.store();
        let round = store.round;
        if let Some(held) = store.tiles.get_mut(&key) {
            held.round = round;
            return held.tile.clone();
        }
        let built = polygonise(areas, tile).map(Arc::new);
        store.built += 1;
        if store.tiles.len() >= MAX_TILES {
            store.tiles.retain(|_, held| held.round == round);
        }
        store.tiles.insert(
            key,
            Held {
                tile: built.clone(),
                round,
            },
        );
        built
    }
}

fn packed(areas: &Grid<Area>, ring: Window) -> Vec<u16> {
    let width = (ring.hi.x - ring.lo.x).max(0) as usize;
    let mut packed = vec![0; ring.cells()];
    let skipped = (areas.window.lo.x - ring.lo.x).max(0) as usize;
    for (z, out) in (ring.lo.y..).zip(packed.chunks_mut(width.max(1))) {
        let row = areas.row(z, ring.lo.x, ring.hi.x);
        for (slot, area) in out.iter_mut().skip(skipped).zip(row) {
            *slot = u16::from_le_bytes([area.clearance, area.zone]);
        }
    }
    packed
}

fn polygonise(areas: &Grid<Area>, tile: IVec2) -> Option<Tile> {
    let bounds = Window {
        lo: tile * TILE,
        hi: (tile + 1) * TILE,
    };
    let ring = Window {
        lo: bounds.lo - 1,
        hi: bounds.hi + 1,
    };
    let mut ids = Grid::new(ring);
    for cell in ring.iter() {
        if bounds.index(cell).is_none() && areas.get(cell).is_floor() {
            ids.set(cell, ELSEWHERE);
        }
    }
    let mut regions = Regions { ids, areas };
    let swept = regions::sweep(areas, bounds);
    let patches = regions::absorb(areas, bounds, swept, SMALL_REGION);
    for (id, cells) in (1..).zip(&patches) {
        for &cell in cells {
            regions.ids.set(cell, id);
        }
    }
    let mut corners: Vec<IVec2> = Vec::new();
    let mut pieces = Vec::new();
    for cells in &patches {
        let outline = outline::outlines(&regions, cells, bounds, bounds.lo - TILE_BORDER)?;
        if outline.len() > MAX_OUTLINE {
            return None;
        }
        let first = *cells.first()?;
        let area = areas.get(first);
        let merged = polygons::merge(&outline::triangulate(&outline));
        pieces.extend(merged.into_iter().map(|corners| Polygon {
            tile,
            corners,
            area,
            born: (first.y, first.x),
        }));
        for corner in outline {
            if !corners.contains(&corner) {
                corners.push(corner);
            }
        }
    }
    seams::dissolve(&regions, bounds, &corners, &mut pieces);
    Some(Tile {
        patches,
        polygons: pieces,
    })
}
