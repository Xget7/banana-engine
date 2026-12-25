//! The surface patterns (studs, the weld/glue lattice, inlets, universal)
//! as layers of one texture array, each tile 2 × 2 studs
//! (`rook_types::SURFACE_TILE_STUDS`): the four colors, then the four
//! normals. Gray 0.5 leaves a part's color as it is, and the normals (X in
//! alpha, Y in green, as Studio's files store them) give the relief its
//! light.
//!
//! The player hands over the user's own `textures/plastic/diffuse.dds` and
//! `normal.dds` when it finds an install ([`from_atlases`]); otherwise Rook
//! draws its own simple patterns ([`rooks_own`]), an Approximation of the
//! same shapes.

use glam::Vec2;
use rook_content::decode::image::{Image, mips};
use rook_types::SurfacePattern;

/// Two layers per pattern, square, each with its mip chain.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Patterns {
    pub size: u32,
    /// The colors by `SurfacePattern` discriminant, then the normals; each
    /// layer's mips, largest first.
    pub layers: Vec<Vec<Vec<u8>>>,
}

/// The patterns from the install's `plastic/diffuse.dds` and `normal.dds`:
/// 128 × 2048 strips of 16 tiles, four variants each of studs, the lattice,
/// inlets and universal (measured); Rook uses each group's first. `None` for
/// any other layout.
pub(crate) fn from_atlases(colors: &Image, normals: &Image) -> Option<Patterns> {
    let size = colors.width;
    if [colors, normals]
        .iter()
        .any(|atlas| atlas.width != size || atlas.height != size * 16)
    {
        return None;
    }
    let tile_bytes = (size * size * 4) as usize;
    let layers = [colors, normals]
        .iter()
        .flat_map(|atlas| {
            SurfacePattern::ALL.iter().map(|&p| {
                let start = p as usize * 4 * tile_bytes;
                mips(
                    atlas.mips[0][start..start + tile_bytes].to_vec(),
                    size,
                    size,
                )
            })
        })
        .collect();
    Some(Patterns { size, layers })
}

const OWN_SIZE: u32 = 64;

/// Rook's own patterns: square studs raised or sunk into each stud cell,
/// and grooves along each cell's diagonals for the lattice.
pub(crate) fn rooks_own() -> Patterns {
    let texels = |texel: fn(SurfacePattern, Vec2) -> [f32; 4], pattern| {
        let cell = OWN_SIZE / 2;
        let along = |i: u32| ((i % cell) as f32 + 0.5) / cell as f32 * 2.0 - 1.0;
        let pixels = (0..OWN_SIZE * OWN_SIZE)
            .flat_map(|i| texel(pattern, Vec2::new(along(i % OWN_SIZE), along(i / OWN_SIZE))))
            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        mips(pixels, OWN_SIZE, OWN_SIZE)
    };
    let colors = SurfacePattern::ALL.iter().map(|&p| texels(color, p));
    let normals = SurfacePattern::ALL.iter().map(|&p| texels(normal, p));
    Patterns {
        size: OWN_SIZE,
        layers: colors.chain(normals).collect(),
    }
}

/// A pattern's gray at `p`, its place in the stud cell (-1..1, Y down).
fn color(pattern: SurfacePattern, p: Vec2) -> [f32; 4] {
    let edge = p.abs().max_element();
    let gray = match pattern {
        SurfacePattern::Lattice => 0.5,
        _ if edge > 0.55 => 0.5,
        _ if edge > 0.4 => 0.45,
        _ => 0.53,
    };
    [gray, gray, gray, 1.0]
}

/// A pattern's normal at `p`, X in alpha and Y (up) in green: a bevel
/// around each stud, and the two sides of each groove.
fn normal(pattern: SurfacePattern, p: Vec2) -> [f32; 4] {
    let edge = p.abs().max_element();
    let outward = if p.x.abs() > p.y.abs() {
        Vec2::new(p.x.signum(), 0.0)
    } else {
        Vec2::new(0.0, p.y.signum())
    };
    let raised = if (0.4..=0.55).contains(&edge) {
        outward * BEVEL
    } else {
        Vec2::ZERO
    };
    let slope = match pattern {
        SurfacePattern::Studs | SurfacePattern::Universal => raised,
        SurfacePattern::Inlet => -raised,
        SurfacePattern::Lattice => [Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0)]
            .into_iter()
            .map(|across| (across, across.dot(p)))
            .find(|(_, from_middle)| from_middle.abs() < 0.12)
            .map_or(Vec2::ZERO, |(across, from_middle)| {
                -across.normalize() * from_middle.signum() * BEVEL
            }),
    };
    [1.0, 0.5 - slope.y / 2.0, 0.5, 0.5 + slope.x / 2.0]
}

/// How far a stud's edge leans, as the sideways part of its normal.
const BEVEL: f32 = 0.7;

#[cfg(test)]
mod tests {
    use super::*;

    /// The install's atlases: tile 4 × group of each pattern, the colors
    /// first.
    #[test]
    fn slices_the_atlases() {
        let atlas = |first: u8, height: u32| {
            let texel = |tile| std::iter::repeat_n([tile, tile, tile, 255], 4).flatten();
            Image {
                width: 2,
                height,
                format: rook_content::decode::image::ImageFormat::Dds,
                encoding: rook_content::decode::image::Encoding::Rgba8,
                mips: vec![(first..first + 16).flat_map(texel).collect()],
                translucent: false,
                gui_size: (2, height),
                stored_values: false,
            }
        };
        let p = from_atlases(&atlas(0, 32), &atlas(100, 32)).unwrap();
        let firsts: Vec<u8> = p.layers.iter().map(|l| l[0][0]).collect();
        assert_eq!(firsts, [0, 4, 8, 12, 100, 104, 108, 112]);
        assert_eq!(from_atlases(&atlas(0, 32), &atlas(100, 16)), None);
    }
}
