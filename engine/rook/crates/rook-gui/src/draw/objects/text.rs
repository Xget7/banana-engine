//! Text drawn as glyph quads over its object: highlights, outlines, the
//! glyphs, then underlines and strikethroughs.

use glam::Vec2;
use rook_types::{GuiQuad, Paint};

use crate::draw::Text;
use crate::layout::Placed;
use crate::text::{FIELD_PX, PlacedGlyph, TextBlock};

/// Screen text this big or bigger, in the display's pixels as drawn, is
/// drawn from distance fields; smaller text from masks at its size.
/// Inference from Roblox's flags (docs/behavior/gui/text.md#drawing): SDF
/// fonts are on, with a bitmap fallback threshold of 34.
const FIELDS_FROM: f32 = 34.0;

/// Glyphs are drawn from distance fields, which stay sharp at any size,
/// when `world` or [`FIELDS_FROM`] says so; otherwise from masks at the
/// size they're drawn on the display. A UIStroke's `outline` (color,
/// width) takes the place of the text's own stroke.
pub(in crate::draw) fn emit(
    block: &TextBlock,
    (p, clip): (Placed, [f32; 4]),
    world: bool,
    outline: Option<([f32; 4], f32)>,
    text: &mut Text<'_>,
    out: &mut Vec<GuiQuad>,
) {
    let fields =
        |g: &PlacedGlyph, text: &Text<'_>| world || g.px * p.scale * text.density >= FIELDS_FROM;
    let glyph = |g: &PlacedGlyph, nudge, color, text: &mut Text<'_>, out: &mut Vec<GuiQuad>| {
        let quad = if fields(g, text) {
            field_glyph(g, p, nudge, color, clip, text)
        } else {
            glyph(g, p, nudge, color, clip, text)
        };
        out.extend(quad);
    };
    let rect = |min: Vec2, max: Vec2, color: [f32; 4]| GuiQuad {
        center: p.screen_point((min + max) * 0.5),
        size: (max - min) * p.scale,
        rotation: p.rotation.to_radians(),
        color,
        clip,
        paint: Paint::Solid,
        shape: None,
        gradient: None,
    };
    for r in block.rects.iter().filter(|r| r.behind && r.color[3] > 0.0) {
        out.push(rect(r.min, r.max, r.color));
    }
    for g in &block.glyphs {
        // Inference: a UIStroke's outline fades with the text, as its own
        // stroke does.
        let stroke = match outline {
            Some((c, width)) => Some(([c[0], c[1], c[2], c[3] * g.color[3]], width)),
            None => g.stroke,
        };
        // Measured on the names over heads: the outline is one layer at
        // its transparency, the glyph's field grown by its thickness, not
        // copies that darken where they overlap.
        if let Some((color, thickness)) = stroke.filter(|(c, _)| c[3] > 0.0) {
            // Under a mask glyph, on the whole display pixel that glyph
            // sits on.
            let masked = !fields(g, text) && p.rotation == 0.0;
            let pen = p.screen_point(g.pen);
            let snap = if masked {
                on_pixels(pen, text.density) - pen
            } else {
                Vec2::ZERO
            };
            out.extend(field_glyph(g, p, snap, color, clip, text).map(|q| GuiQuad {
                paint: match q.paint {
                    Paint::Glyph(mask) => Paint::Outline(mask, thickness),
                    other => other,
                },
                ..q
            }));
        }
    }
    for g in block.glyphs.iter().filter(|g| g.color[3] > 0.0) {
        glyph(g, Vec2::ZERO, g.color, text, out);
    }
    for r in block.rects.iter().filter(|r| !r.behind && r.color[3] > 0.0) {
        out.push(rect(r.min, r.max, r.color));
    }
}

/// `at`, in GUI pixels, moved to the nearest whole pixel of a display
/// with `density` of them to each GUI pixel.
fn on_pixels(at: Vec2, density: f32) -> Vec2 {
    (at * density).round() / density
}

/// One glyph, its pen moved `nudge` screen pixels, from a mask made at
/// the display's pixels: one mask pixel to each of them. Unturned text
/// sits on whole display pixels, as Roblox's does (Inference: it looks
/// crisp in Studio).
fn glyph(
    g: &PlacedGlyph,
    p: Placed,
    nudge: Vec2,
    color: [f32; 4],
    clip: [f32; 4],
    text: &mut Text<'_>,
) -> Option<GuiQuad> {
    let d = text.density;
    let raster = text
        .glyphs
        .get(text.fonts, g.face, g.id, g.px * p.scale * d)?;
    let size = Vec2::new(raster.mask.width as f32, raster.mask.height as f32) / d;
    let corner = Vec2::new(raster.left, raster.top) / d;
    let center = if p.rotation == 0.0 {
        let pen = on_pixels(p.screen_point(g.pen) + nudge, d);
        pen + corner + size * 0.5
    } else {
        let local = g.pen + (corner + size * 0.5 + nudge) / p.scale;
        p.screen_point(local)
    };
    Some(GuiQuad {
        center,
        size,
        rotation: p.rotation.to_radians(),
        color,
        clip,
        paint: Paint::Glyph(raster.mask),
        shape: None,
        gradient: None,
    })
}

/// One glyph from its distance field, stretched to its size, its pen moved
/// `nudge` pixels.
fn field_glyph(
    g: &PlacedGlyph,
    p: Placed,
    nudge: Vec2,
    color: [f32; 4],
    clip: [f32; 4],
    text: &mut Text<'_>,
) -> Option<GuiQuad> {
    let raster = text.glyphs.field(text.fonts, g.face, g.id)?;
    let k = g.px * p.scale / FIELD_PX;
    let size = Vec2::new(raster.mask.width as f32, raster.mask.height as f32) * k;
    let corner = Vec2::new(raster.left, raster.top) * k;
    let local = g.pen + (corner + size * 0.5 + nudge) / p.scale;
    Some(GuiQuad {
        center: p.screen_point(local),
        size,
        rotation: p.rotation.to_radians(),
        color,
        clip,
        paint: Paint::Glyph(raster.mask),
        shape: None,
        gradient: None,
    })
}
