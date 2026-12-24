//! Shaping runs of text into glyphs with Roblox's pixel advances
//! (docs/behavior/gui/text.md#widths).

use std::sync::Arc;

use harfrust::{ShapeOptions, UnicodeBuffer};
use rustc_hash::FxHashMap;
use skrifa::{
    MetadataProvider,
    instance::{LocationRef, Size},
    outline::{Engine, GlyphStyles, HintingInstance, HintingOptions, pen::NullPen},
};

use super::fonts::{Face, FaceId};

/// How many runs each generation of [`Runs`] keeps.
const RUNS_KEPT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) face: FaceId,
    pub(crate) id: u32,
    /// The line height this glyph's text is set at, in pixels (`TextSize`,
    /// or half as big again for Legacy).
    pub(crate) px: f32,
    pub(crate) advance: f64,
    /// The shaper's nudge from the pen, in pixels (y down).
    pub(crate) offset: [f32; 2],
    /// Above and below the baseline, in pixels.
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    /// Whitespace, where lines may wrap.
    pub(crate) space: bool,
    pub(crate) run: usize,
    pub(crate) index: usize,
}

/// A glyph as the shaper placed it, in font units. Shaping doesn't depend
/// on the size text is set at, so one shaping serves every size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shaped {
    id: u32,
    nominal: i32,
    advance: i32,
    offset: [i32; 2],
    space: bool,
    index: usize,
}

/// Whether a fractional `Size` floors (`GetTextBoundsAsync`) or rounds
/// (`GetTextSize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SizeMode {
    Floor,
    Round,
}

const SUBPIXELS: f64 = 64.0;

fn nearest(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Metrics {
    density: f64,
    size_mode: SizeMode,
}

impl Metrics {
    pub(crate) fn bounds(density: f64) -> Self {
        Self {
            density,
            size_mode: SizeMode::Floor,
        }
    }

    pub(crate) fn get_size(density: f64) -> Self {
        Self {
            density,
            size_mode: SizeMode::Round,
        }
    }

    pub(crate) fn size(self, size: f32) -> f32 {
        match self.size_mode {
            SizeMode::Floor => size.floor(),
            SizeMode::Round => size.round(),
        }
    }

    pub(crate) fn line_height(self, px: f32) -> f32 {
        ((f64::from(px) * self.density).floor() / self.density).ceil() as f32
    }

    fn em(self, face: &Face, px: f32) -> f64 {
        let line = (f64::from(px) * self.density).floor() + 1.0;
        let em = line * f64::from(face.upm) * SUBPIXELS / f64::from(face.line);
        if face.line_gap > 0.0 { nearest(em) } else { em }
    }

    pub(crate) fn measure(self, start: f64, end: f64) -> f32 {
        let pixels = nearest(end * self.density) - nearest(start * self.density);
        (pixels / self.density).ceil() as f32
    }
}

#[derive(Debug, Clone, Copy)]
struct Subpixel {
    per_unit: f64,
    density: f64,
}

impl Subpixel {
    fn advance(self, glyph: &Shaped) -> f64 {
        let nominal = nearest(f64::from(glyph.nominal) * self.per_unit);
        let kerning = nearest(f64::from(glyph.advance - glyph.nominal) * self.per_unit);
        (nominal + kerning) / SUBPIXELS / self.density
    }
}

/// A face set at a line height: what turns font units into pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scale {
    pub(super) face: FaceId,
    px: f32,
    k: f32,
    ascent: f32,
    descent: f32,
    subpixel: Option<Subpixel>,
}

impl Scale {
    /// Measured: the face is scaled so its ascent to descent is `px`.
    pub(crate) fn new(f: &Face, face: FaceId, px: f32, resized: bool) -> Self {
        let line = if resized { f.line - f.line_gap } else { f.line };
        let k = px / line;
        let ascent = f.ascent / f.line * px;
        Self {
            face,
            px,
            k,
            ascent,
            descent: px - ascent,
            subpixel: None,
        }
    }

    pub(crate) fn measured(
        f: &Face,
        face: FaceId,
        px: f32,
        line_px: f32,
        metrics: Metrics,
    ) -> Self {
        let per_unit = metrics.em(f, px) / f64::from(f.upm);
        let ascent = f.ascent / f.line * line_px;
        Self {
            face,
            px: line_px,
            k: (per_unit / SUBPIXELS / metrics.density) as f32,
            ascent,
            descent: line_px - ascent,
            subpixel: Some(Subpixel {
                per_unit,
                density: metrics.density,
            }),
        }
    }
}

#[derive(Default)]
pub(super) struct Hints {
    styles: Option<GlyphStyles>,
    instance: Option<HintingInstance>,
    widths: FxHashMap<(u32, u32), Option<f32>>,
}

impl Hints {
    fn advance(&mut self, face: &Face, glyph: &Shaped, k: f32) -> f32 {
        let raw = glyph.advance as f32;
        if raw == 0.0 {
            return 0.0;
        }
        let key = (k.to_bits(), glyph.id);
        if self.widths.len() >= 16384 {
            self.widths.clear();
        }
        let hinted = *self.widths.entry(key).or_insert_with(|| {
            let font = face.font();
            let outlines = font.outline_glyphs();
            let size = Size::new(k * face.upm);
            if self
                .instance
                .as_ref()
                .is_none_or(|hint| hint.size() != size)
            {
                let styles = self
                    .styles
                    .get_or_insert_with(|| GlyphStyles::new(&outlines));
                self.instance = HintingInstance::new(
                    &outlines,
                    size,
                    LocationRef::default(),
                    HintingOptions {
                        engine: Engine::Auto(Some(styles.clone())),
                        ..Default::default()
                    },
                )
                .ok();
            }
            let id = glyph.id.into();
            self.instance.as_ref().and_then(|hint| {
                outlines
                    .get(id)?
                    .draw(hint, &mut NullPen)
                    .ok()?
                    .advance_width
            })
        });
        hinted.unwrap_or(raw * k).round().max(0.0)
    }
}

impl Shaped {
    /// The glyph set at `scale`, as part of run `run`.
    pub(crate) fn at(&self, scale: &Scale, run: usize, face: &Face) -> Glyph {
        let k = scale.k;
        let advance = match scale.subpixel {
            Some(subpixel) => subpixel.advance(self),
            None => f64::from(face.hints.lock().unwrap().advance(face, self, k)),
        };
        Glyph {
            face: scale.face,
            id: self.id,
            px: scale.px,
            advance,
            offset: [self.offset[0] as f32 * k, -(self.offset[1] as f32) * k],
            ascent: scale.ascent,
            descent: scale.descent,
            space: self.space,
            run,
            index: self.index,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many times text was shaped on this thread, for tests that bound it.
    pub(crate) static SHAPINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Runs of text shaped before, by face: shaping is the costly part of
/// laying text out, and doesn't depend on the size text is set at, so a
/// label set to text it showed before (a list's rows as it scrolls, a
/// counter's digits) isn't shaped again, as browsers keep a word cache.
/// Runs used since the last generation turned stay; the generation turns
/// when it holds [`RUNS_KEPT`], dropping what it didn't use.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    fresh: FxHashMap<FaceId, FxHashMap<Box<str>, Arc<[Shaped]>>>,
    old: FxHashMap<FaceId, FxHashMap<Box<str>, Arc<[Shaped]>>>,
    kept: usize,
}

impl Runs {
    /// `text` (no line breaks) shaped in `face`, its first character
    /// character `first` of the whole text.
    pub(crate) fn shape(
        &mut self,
        f: &Face,
        face: FaceId,
        text: &str,
        first: usize,
    ) -> Vec<Shaped> {
        if text.is_empty() {
            return Vec::new();
        }
        let shaped = match self.fresh.get(&face).and_then(|runs| runs.get(text)) {
            Some(shaped) => shaped.clone(),
            None => {
                let kept = self.old.get_mut(&face).and_then(|runs| runs.remove(text));
                let shaped = kept.unwrap_or_else(|| shape(f, text).into());
                if self.kept >= RUNS_KEPT {
                    self.old = std::mem::take(&mut self.fresh);
                    self.kept = 0;
                }
                let runs = self.fresh.entry(face).or_default();
                runs.insert(text.into(), shaped.clone());
                self.kept += 1;
                shaped
            }
        };
        (shaped.iter())
            .map(|g| Shaped {
                index: g.index + first,
                ..*g
            })
            .collect()
    }
}

/// Shape `text` (no line breaks) in face `f`, its characters counted from
/// its start.
fn shape(f: &Face, text: &str) -> Vec<Shaped> {
    #[cfg(test)]
    SHAPINGS.with(|n| n.set(n.get() + 1));
    let font = f.font();
    let shaper = f.shaper.shaper(&font).build();
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = shaper.shape(buffer, ShapeOptions::new());
    let widths = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    shaped
        .glyph_infos()
        .iter()
        .zip(shaped.glyph_positions())
        .map(|(info, pos)| {
            let cluster = info.cluster as usize;
            let ch = text[cluster..].chars().next().unwrap_or(' ');
            Shaped {
                id: info.glyph_id,
                nominal: (widths.advance_width(info.glyph_id.into()))
                    .map_or(pos.x_advance, |width| width as i32),
                advance: pos.x_advance,
                offset: [pos.x_offset, pos.y_offset],
                space: ch.is_whitespace(),
                index: text[..cluster].chars().count(),
            }
        })
        .collect()
}
