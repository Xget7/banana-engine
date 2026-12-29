use glam::IVec2;
use rustc_hash::FxHashMap;

use super::outline::{self, Rim};
use super::polygons::{self, Joining, Polygon};
use super::raster::Area;

fn sides(polygon: &[IVec2]) -> impl Iterator<Item = (IVec2, IVec2)> + '_ {
    let n = polygon.len();
    (0..n).map(move |i| (polygon[(i + n - 1) % n], polygon[i]))
}

fn holds(polygon: &Polygon, rim: Rim) -> bool {
    (polygon.corners.iter().zip(&polygon.heights))
        .any(|(&at, &height)| (at, height) == (rim.at, rim.height))
}

fn removable(polygons: &[Polygon], rim: Rim) -> bool {
    let corner = rim.at;
    let mut spokes: Vec<(IVec2, usize)> = Vec::new();
    let mut remaining = 0;
    for polygon in polygons
        .iter()
        .filter(|polygon| holds(polygon, rim))
        .map(|polygon| &polygon.corners)
    {
        remaining += polygon.len() - 2;
        for (a, b) in sides(polygon) {
            let other = match (a == corner, b == corner) {
                (true, _) => b,
                (_, true) => a,
                _ => continue,
            };
            match spokes.iter_mut().find(|(end, _)| *end == other) {
                Some((_, uses)) => *uses += 1,
                None => spokes.push((other, 1)),
            }
        }
    }
    remaining > 2 && spokes.iter().filter(|(_, uses)| *uses < 2).count() <= 2
}

struct Hole {
    rim: Vec<(IVec2, IVec2)>,
    heights: FxHashMap<IVec2, i32>,
    area: Area,
}

fn cut(polygons: &mut Vec<Polygon>, center: Rim) -> Hole {
    let corner = center.at;
    let mut rim = Vec::new();
    let mut heights = FxHashMap::default();
    let mut area = Area::default();
    let mut i = 0;
    while i < polygons.len() {
        if holds(&polygons[i], center) {
            let polygon = polygons.swap_remove(i);
            area = polygon.area;
            for (&at, &height) in polygon.corners.iter().zip(&polygon.heights) {
                heights.entry(at).or_insert(height);
            }
            rim.extend(sides(&polygon.corners).filter(|&(a, b)| a != corner && b != corner));
        } else {
            i += 1;
        }
    }
    Hole { rim, heights, area }
}

fn chain(mut rim: Vec<(IVec2, IVec2)>) -> Vec<IVec2> {
    let mut hole: Vec<IVec2> = rim.first().map(|&(a, _)| a).into_iter().collect();
    loop {
        let before = rim.len();
        let mut i = 0;
        while let Some(&(a, b)) = rim.get(i) {
            if hole.first() == Some(&b) {
                hole.insert(0, a);
            } else if hole.last() == Some(&a) {
                hole.push(b);
            } else {
                i += 1;
                continue;
            }
            rim.swap_remove(i);
        }
        if rim.len() == before {
            return hole;
        }
    }
}

pub(super) fn dissolve(tile: IVec2, rims: &[Rim], joining: Joining, polygons: &mut Vec<Polygon>) {
    for &rim in rims {
        if !rim.splits || !removable(polygons, rim) {
            continue;
        }
        let hole = cut(polygons, rim);
        let pieces = polygons::merge(&outline::triangulate(&chain(hole.rim)), joining);
        polygons.extend(pieces.into_iter().map(|corners| Polygon {
            tile,
            heights: corners.iter().map(|at| hole.heights[at]).collect(),
            corners,
            area: hole.area,
            born: (i32::MAX, i32::MAX),
        }));
    }
}
