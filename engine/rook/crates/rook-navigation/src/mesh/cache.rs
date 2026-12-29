use std::sync::{Arc, Mutex};

use glam::IVec2;
use rook_physics::{TerrainChunk, terrain_slabs, terrain_workers};
use rustc_hash::FxHashMap;

use super::TILE;
pub(super) use super::ground::Sheet;
use super::ground::{Ground, GroundKey, Rastering, Reading};
use super::outline::{self, Rim};
use super::polygons::{self, Joining, Polygon};
use super::raster::{Area, Block, Grid, Window};
use super::regions::{self, Field, Regions};
use super::seams;
use super::storey::Storey;
use super::{Level, MAX_OUTLINE, SMALL_REGION, STEP, TILE_BORDER};
use crate::Agent;

const MAX_TILES: usize = 1024;
const MAX_HELD_CELLS: usize = 1 << 22;
const MAX_STOREY_WEIGHT: usize = 1 << 21;
const MAX_SHEETS: usize = 64;
const MAX_GROUNDS: usize = 32;
const MAX_REBUILDS: usize = 2;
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
pub(crate) struct Pins {
    sheets: Vec<(TerrainChunk, Arc<Sheet>)>,
    grounds: Vec<(GroundKey, Arc<Ground>)>,
    rebuilt: usize,
}

pub(crate) enum Work {
    Sheets {
        chunks: Vec<TerrainChunk>,
        reading: Vec<Reading>,
        next: usize,
    },
    Ground(Box<Rastering>, bool),
}

#[derive(Default)]
struct Store {
    tiles: FxHashMap<TileKey, Held>,
    levels: Vec<(LevelKey, Arc<Level>)>,
    storeys: Vec<Arc<Storey>>,
    sheets: Vec<(TerrainChunk, Arc<Sheet>)>,
    grounds: Vec<(GroundKey, Arc<Ground>)>,
    pins: Pins,
    wanted: Option<Work>,
    round: u64,
    built: usize,
    #[cfg(test)]
    rasters: usize,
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

pub(super) struct Tile {
    patches: Vec<Vec<IVec2>>,
    pub(super) polygons: Vec<Polygon>,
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

    #[cfg(test)]
    pub(crate) fn rasters(&self) -> usize {
        self.store().rasters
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

    pub(crate) fn attempt<T>(
        &self,
        pins: &mut Pins,
        search: impl FnOnce() -> T,
    ) -> Result<T, Work> {
        {
            let mut store = self.store();
            store.wanted = None;
            store.pins = std::mem::take(pins);
        }
        let found = search();
        let mut store = self.store();
        *pins = std::mem::take(&mut store.pins);
        store.wanted.take().map_or(Ok(found), Err)
    }

    pub(super) fn sheets(&self, chunks: &[&TerrainChunk]) -> Option<Vec<Arc<Sheet>>> {
        let mut store = self.store();
        let mut sheets = Vec::with_capacity(chunks.len());
        let mut missing = Vec::new();
        for &chunk in chunks {
            let mut kept = store.pins.sheets.iter().chain(&store.sheets);
            match kept.find(|(known, _)| known == chunk) {
                Some((_, sheet)) => sheets.push(sheet.clone()),
                None => missing.push(chunk.clone()),
            }
        }
        if missing.is_empty() {
            return Some(sheets);
        }
        store.wanted.get_or_insert_with(|| Work::Sheets {
            reading: missing.iter().map(|_| Reading::default()).collect(),
            chunks: missing,
            next: 0,
        });
        None
    }

    pub(super) fn ground(
        &self,
        key: GroundKey,
        sheets: Vec<Arc<Sheet>>,
        agent: &Agent,
    ) -> Option<Arc<Ground>> {
        let mut store = self.store();
        let pins = &store.pins;
        let mut known = pins.grounds.iter().chain(&store.grounds);
        if let Some((_, ground)) = known.find(|(known, _)| *known == key) {
            return Some(ground.clone());
        }
        let mut counted = false;
        let mut pinned = pins.grounds.iter().rev();
        if let Some((_, ground)) = pinned.find(|(known, _)| known.covers(&key)) {
            if pins.rebuilt >= MAX_REBUILDS {
                return Some(ground.clone());
            }
            if store.wanted.is_none() {
                store.pins.rebuilt += 1;
                counted = true;
            }
        }
        store.wanted.get_or_insert_with(|| {
            Work::Ground(Box::new(Rastering::new(key, sheets, agent)), counted)
        });
        None
    }

    fn take_held(
        &self,
        chunks: &mut Vec<TerrainChunk>,
        reading: &mut Vec<Reading>,
        next: usize,
        pins: &mut Pins,
    ) {
        let store = self.store();
        let mut at = next.div_ceil(TerrainChunk::SLABS);
        while at < chunks.len() {
            let mut kept = store.sheets.iter();
            match kept.find(|(known, _)| *known == chunks[at]) {
                Some((_, sheet)) => {
                    pins.sheets.push((chunks.remove(at), sheet.clone()));
                    reading.remove(at);
                }
                None => at += 1,
            }
        }
    }

    fn take_built(&self, key: &GroundKey, pins: &mut Pins) -> bool {
        let store = self.store();
        let held = store.grounds.iter().find(|(known, _)| known == key);
        pins.grounds.extend(held.cloned());
        held.is_some()
    }

    pub(crate) fn advance(&self, work: &mut Work, pins: &mut Pins) -> (bool, bool) {
        match work {
            Work::Sheets {
                chunks,
                reading,
                next,
            } => {
                self.take_held(chunks, reading, *next, pins);
                let total = chunks.len() * TerrainChunk::SLABS;
                let batch: Vec<usize> = (*next..total).take(terrain_workers()).collect();
                *next += batch.len();
                let slabs: Vec<(&TerrainChunk, usize)> = batch
                    .iter()
                    .map(|&at| (&chunks[at / TerrainChunk::SLABS], at % TerrainChunk::SLABS))
                    .collect();
                for (&at, triangles) in batch.iter().zip(terrain_slabs(&slabs)) {
                    let chunk = at / TerrainChunk::SLABS;
                    reading[chunk].add(&triangles);
                    if at % TerrainChunk::SLABS == TerrainChunk::SLABS - 1 {
                        let sheet = Arc::new(std::mem::take(&mut reading[chunk]).finish());
                        let mut store = self.store();
                        pins.sheets.push((chunks[chunk].clone(), sheet.clone()));
                        if !store
                            .sheets
                            .iter()
                            .any(|(known, _)| *known == chunks[chunk])
                        {
                            store.sheets.push((chunks[chunk].clone(), sheet));
                        }
                        let spare = store.sheets.len().saturating_sub(MAX_SHEETS);
                        store.sheets.drain(..spare);
                    }
                }
                (*next == total, !batch.is_empty())
            }
            Work::Ground(rastering, counted) => {
                if self.take_built(&rastering.key, pins) {
                    pins.rebuilt -= usize::from(*counted);
                    return (true, false);
                }
                if !rastering.advance() {
                    return (false, true);
                }
                if let Some((key, ground)) = rastering.finish() {
                    let ground = Arc::new(ground);
                    let mut store = self.store();
                    #[cfg(test)]
                    {
                        store.rasters += 1;
                    }
                    pins.grounds.push((key.clone(), ground.clone()));
                    if !store.grounds.iter().any(|(known, _)| *known == key) {
                        if store.grounds.len() >= MAX_GROUNDS {
                            store.grounds.remove(0);
                        }
                        store.grounds.push((key, ground));
                    }
                }
                (true, true)
            }
        }
    }

    pub(super) fn storey(
        &self,
        level: &Arc<Level>,
        others: &[(i32, Arc<Level>)],
    ) -> Option<Arc<Storey>> {
        {
            let mut store = self.store();
            let known = (store.storeys.iter()).position(|storey| storey.of(level, others));
            if let Some(at) = known {
                let storey = store.storeys.remove(at);
                store.storeys.push(storey.clone());
                return Some(storey);
            }
        }
        let storey = Arc::new(Storey::new(self, level.clone(), others)?);
        if storey.weight() > MAX_STOREY_WEIGHT {
            return Some(storey);
        }
        let mut store = self.store();
        store.storeys.push(storey.clone());
        let mut held: usize = store.storeys.iter().map(|storey| storey.weight()).sum();
        while held > MAX_STOREY_WEIGHT {
            held -= store.storeys.remove(0).weight();
        }
        Some(storey)
    }

    pub(super) fn built<'a>(&self, level: &'a Level) -> Option<&'a Built> {
        level
            .mesh
            .get_or_init(|| Self::build(&level.areas, |tile| self.tile(&level.areas, tile)))
            .as_ref()
    }

    pub(super) fn build(
        areas: &Grid<Area>,
        get: impl Fn(IVec2) -> Option<Arc<Tile>>,
    ) -> Option<Built> {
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
            let built = get(tile)?;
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

    pub(super) fn tile(&self, areas: &Grid<Area>, tile: IVec2) -> Option<Arc<Tile>> {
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
        let built = polygonise(
            Field {
                areas,
                heights: None,
            },
            tile,
            Joining::First,
        )
        .map(Arc::new);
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

fn share(rims: &mut Vec<Rim>, rim: Rim) -> i32 {
    let known = (rims.iter_mut().rev())
        .find(|known| known.at == rim.at && (known.height - rim.height).abs() <= STEP);
    match known {
        Some(known) => {
            known.splits |= rim.splits;
            known.height
        }
        None => {
            rims.push(rim);
            rim.height
        }
    }
}

pub(super) fn polygonise(field: Field, tile: IVec2, joining: Joining) -> Option<Tile> {
    let areas = field.areas;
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
    let mut regions = Regions { ids, field };
    let swept = regions::sweep(field, bounds);
    let patches = regions::absorb(field, bounds, swept, SMALL_REGION);
    for (id, cells) in (1..).zip(&patches) {
        for &cell in cells {
            regions.ids.set(cell, id);
        }
    }
    let mut rims: Vec<Rim> = Vec::new();
    let mut pieces = Vec::new();
    for cells in &patches {
        let (outline, traced) =
            outline::outlines(&regions, cells, bounds, bounds.lo - TILE_BORDER)?;
        if outline.len() > MAX_OUTLINE {
            return None;
        }
        let mut found = FxHashMap::<IVec2, Rim>::default();
        for rim in traced {
            found.entry(rim.at).or_insert(rim);
        }
        let mut heights = FxHashMap::<IVec2, i32>::default();
        for at in &outline {
            if !heights.contains_key(at) {
                heights.insert(*at, share(&mut rims, *found.get(at)?));
            }
        }
        let first = *cells.first()?;
        let area = areas.get(first);
        let merged = polygons::merge(&outline::triangulate(&outline), joining);
        pieces.extend(merged.into_iter().map(|corners| Polygon {
            tile,
            heights: corners.iter().map(|at| heights[at]).collect(),
            corners,
            area,
            born: (first.y, first.x),
        }));
    }
    seams::dissolve(tile, &rims, joining, &mut pieces);
    Some(Tile {
        patches,
        polygons: pieces,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use glam::{IVec3, Vec3};
    use rook_dom::Dom;
    use rook_physics::Physics;
    use rook_terrain::{TerrainMaterial, Voxel};
    use rook_types::{BinaryString, Value};

    use super::*;

    fn floored() -> Arc<Level> {
        let window = Window {
            lo: IVec2::ZERO,
            hi: IVec2::splat(512),
        };
        let (mut areas, mut floor) = (Grid::new(window), Grid::new(window));
        for cell in window.iter() {
            areas.set(
                cell,
                Area {
                    clearance: 8,
                    zone: 0,
                },
            );
            floor.set(cell, true);
        }
        Arc::new(Level {
            top: 0,
            areas,
            floor,
            walls: Grid::new(window),
            mesh: OnceLock::new(),
        })
    }

    #[test]
    fn kept_storeys_stay_within_their_budget_and_drop_the_least_used() {
        let cache = MeshCache::default();
        let levels: Vec<Arc<Level>> = (0..8).map(|_| floored()).collect();
        let storey = |at: usize| cache.storey(&levels[at], &[]).expect("a storey");
        let kept: Vec<Arc<Storey>> = (0..7).map(&storey).collect();
        assert!(Arc::ptr_eq(&kept[0], &storey(0)));
        storey(7);
        let held: usize = cache.store().storeys.iter().map(|s| s.weight()).sum();
        assert!(held <= MAX_STOREY_WEIGHT, "{held}");
        assert!(Arc::ptr_eq(&kept[0], &storey(0)), "used last, dropped");
        assert!(!Arc::ptr_eq(&kept[1], &storey(1)), "least used, kept");
    }

    #[test]
    fn a_pinned_ground_is_rebuilt_when_parts_change_but_not_forever() {
        let cache = MeshCache::default();
        let agent = Agent::default();
        let window = Window {
            lo: IVec2::ZERO,
            hi: IVec2::splat(4),
        };
        let key = |parts: i32| GroundKey::of_parts(window, parts);
        let mut pins = Pins::default();
        for (parts, rebuilt) in [(0, true), (0, false), (1, true), (2, true), (3, false)] {
            let asked = cache.attempt(&mut pins, || cache.ground(key(parts), Vec::new(), &agent));
            assert_eq!(asked.is_err(), rebuilt, "{parts}");
            if let Err(mut work) = asked {
                while !cache.advance(&mut work, &mut pins).0 {}
            }
        }
    }

    #[test]
    fn a_mesh_asked_for_twice_is_built_once_and_again_after_an_edit() {
        let mut dom = Dom::new();
        let workspace = dom.get_service("Workspace").unwrap();
        let terrain = dom.create_by_name("Terrain").unwrap();
        dom.set_parent(terrain, Some(workspace)).unwrap();
        let mut physics = Physics::new();
        let cache = MeshCache::default();
        let mut voxels = rook_terrain::Grid::new();
        let mut chunks = |dom: &mut Dom, x| {
            let grass = Voxel::new(TerrainMaterial::Grass, 255);
            voxels.set(IVec3::new(x, 0, 0), grass);
            let bytes = Value::BinaryString(BinaryString::from(voxels.encode()));
            dom.set_property_by_name(terrain, "SmoothGrid", bytes)
                .unwrap();
            physics.terrain_chunks(dom, Vec3::splat(-64.0), Vec3::splat(64.0))
        };
        let ask = |chunks: &[TerrainChunk]| {
            let mut pins = Pins::default();
            let asked: Vec<_> = chunks.iter().collect();
            let work = cache.attempt(&mut pins, || cache.sheets(&asked).map(drop));
            (work.err(), pins)
        };
        let finish = |(work, mut pins): (Option<Work>, Pins)| {
            let mut work = work.expect("meshes to build");
            while !cache.advance(&mut work, &mut pins).0 {}
            pins.sheets.len()
        };

        let before = chunks(&mut dom, 1);
        let (first, second) = (ask(&before), ask(&before));
        assert_eq!(finish(first), before.len());
        assert_eq!(finish(second), before.len());
        assert_eq!(cache.store().sheets.len(), before.len());

        let after = chunks(&mut dom, 2);
        assert_eq!(finish(ask(&after)), after.len());
        assert!(cache.store().sheets.len() > before.len());
    }

    #[test]
    fn a_raster_asked_for_twice_is_built_once_and_again_for_a_moved_wall() {
        let cache = MeshCache::default();
        let agent = Agent::default();
        let window = Window {
            lo: IVec2::ZERO,
            hi: IVec2::splat(64),
        };
        let ask = |pins: &mut Pins, parts| {
            let key = GroundKey::of_parts(window, parts);
            let asked = cache.attempt(pins, || cache.ground(key, Vec::new(), &agent).map(drop));
            asked.err()
        };
        let finish = |pins: &mut Pins, work: Option<Work>| {
            let mut work = work.expect("a raster to build");
            while !cache.advance(&mut work, pins).0 {}
        };
        let counts = |parts| {
            let key = GroundKey::of_parts(window, parts);
            let store = cache.store();
            let held = store.grounds.iter().filter(|(known, _)| *known == key);
            (store.rasters, held.count())
        };
        let (mut first, mut second) = (Pins::default(), Pins::default());

        let one = ask(&mut first, 1);
        let two = ask(&mut second, 1);
        finish(&mut first, one);
        finish(&mut second, two);
        assert_eq!(counts(1), (1, 1));
        assert!(ask(&mut second, 1).is_none());

        let moved = ask(&mut first, 2);
        assert_eq!(first.rebuilt, 1);
        let other = ask(&mut Pins::default(), 2);
        finish(&mut Pins::default(), other);
        finish(&mut first, moved);
        assert_eq!(counts(2), (2, 1));
        assert_eq!(first.rebuilt, 0);
        assert!(ask(&mut first, 2).is_none());
    }
}
