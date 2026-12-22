use glam::IVec2;

use super::TILE;
use super::outline;
use super::polygons::{self, Polygon};
use super::raster::{Area, Window};
use super::regions::{BORDER_REGION, Regions};

fn splits_border(regions: &Regions, tile: Window, corner: IVec2) -> bool {
    let around = [IVec2::ONE, IVec2::Y, IVec2::ZERO, IVec2::X]
        .map(|offset| corner - offset)
        .map(|cell| (regions.label(tile, cell), regions.areas.get(cell)));
    let border = |(region, _): (u32, Area)| region & BORDER_REGION != 0;
    let inner = |(region, _): (u32, Area)| region != 0 && region & BORDER_REGION == 0;
    (0..4).any(|i| {
        border(around[i])
            && around[i] == around[(i + 1) % 4]
            && inner(around[(i + 2) % 4])
            && inner(around[(i + 3) % 4])
            && around[(i + 2) % 4].1 == around[(i + 3) % 4].1
    })
}

fn sides(polygon: &[IVec2]) -> impl Iterator<Item = (IVec2, IVec2)> + '_ {
    let n = polygon.len();
    (0..n).map(move |i| (polygon[(i + n - 1) % n], polygon[i]))
}

fn removable(polygons: &[Polygon], corner: IVec2) -> bool {
    let mut spokes: Vec<(IVec2, usize)> = Vec::new();
    let mut remaining = 0;
    for polygon in polygons
        .iter()
        .map(|polygon| &polygon.corners)
        .filter(|corners| corners.contains(&corner))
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

fn cut(polygons: &mut Vec<Polygon>, corner: IVec2) -> (Vec<(IVec2, IVec2)>, Area) {
    let mut rim = Vec::new();
    let mut area = Area::default();
    let mut i = 0;
    while i < polygons.len() {
        if polygons[i].corners.contains(&corner) {
            let polygon = polygons.swap_remove(i);
            area = polygon.area;
            rim.extend(sides(&polygon.corners).filter(|&(a, b)| a != corner && b != corner));
        } else {
            i += 1;
        }
    }
    (rim, area)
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

pub(super) fn dissolve(
    regions: &Regions,
    tile: Window,
    corners: &[IVec2],
    polygons: &mut Vec<Polygon>,
) {
    for &corner in corners {
        if !splits_border(regions, tile, corner) || !removable(polygons, corner) {
            continue;
        }
        let (rim, area) = cut(polygons, corner);
        let pieces = polygons::merge(&outline::triangulate(&chain(rim)));
        polygons.extend(pieces.into_iter().map(|corners| Polygon {
            tile: tile.lo / TILE,
            corners,
            area,
            born: (i32::MAX, i32::MAX),
        }));
    }
}
