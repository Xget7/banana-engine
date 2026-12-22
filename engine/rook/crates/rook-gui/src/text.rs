//! Text in GUI objects: what TextLabels, TextButtons and TextBoxes show,
//! laid out as Roblox does (`TextBounds`, `TextFits`, wrapping,
//! `TextScaled`, `RichText`), as glyphs to draw. Rules measured in Studio
//! are in docs/behavior/gui/text.md.

mod density;
mod distance;
mod fonts;
mod glyphs;
mod lines;
mod placing;
mod rich;
mod shape;
mod source;

use glam::Vec2;
use rook_dom::{Dom, InstanceId};
use rook_types::Font;

pub(crate) use density::Density;
pub(crate) use distance::FIELD_PX;
#[cfg(test)]
pub(crate) use fonts::FALLBACK_FAMILY;
use fonts::Picked;
pub(crate) use fonts::{FaceId, Fonts};
pub use fonts::{FontError, FontFaceInfo, FontFamilyInfo};
pub(crate) use glyphs::Glyphs;
use placing::*;
pub(crate) use rich::{Case, Stroke, Style};

use lines::{Item, Line, break_lines};

/// Measured: `TextScaled` text grows to at most a 100-pixel line (Legacy's
/// too, though its `TextSize` would then be 66.7).
const MAX_SCALED_PX: u32 = 100;

/// What some text is and how it's set, from a text object's properties
/// (or a Hint's or Message's).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Source {
    pub(crate) text: String,
    pub(crate) rich: bool,
    pub(crate) style: Style,
    pub(crate) wrapped: bool,
    pub(crate) scaled: bool,
    /// A UITextSizeConstraint's `MinTextSize` and `MaxTextSize`, which
    /// hold scaled text's `TextSize` (creator-docs UITextSizeConstraint).
    pub(crate) size_limits: Option<(f32, f32)>,
    /// `TextXAlignment` and `TextYAlignment` as the share of spare room
    /// before the text.
    pub(crate) align: Vec2,
    pub(crate) line_height: f32,
    /// `MaxVisibleGraphemes`, when it limits anything.
    pub(crate) visible: Option<usize>,
    pub(crate) carets: Carets,
}

/// Whether laid-out text keeps where a caret can stand: a TextBox's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carets {
    None,
    Text,
    /// It shows the placeholder, so the caret can only be at its start.
    Placeholder,
}

pub(crate) fn is_text(dom: &Dom, id: InstanceId) -> bool {
    matches!(dom.class_name(id), "TextLabel" | "TextButton" | "TextBox")
}

/// A glyph placed in its object, in pixels from the object's top left
/// before UIScales.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlacedGlyph {
    pub(crate) face: FaceId,
    pub(crate) id: u32,
    /// The line height it's drawn at.
    pub(crate) px: f32,
    /// The pen on the baseline.
    pub(crate) pen: Vec2,
    pub(crate) color: [f32; 4],
    /// Its outline: color and thickness in pixels.
    pub(crate) stroke: Option<([f32; 4], f32)>,
}

/// A rectangle drawn with the text: a highlight behind it, or an
/// underline or strikethrough over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextRect {
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
    pub(crate) color: [f32; 4],
    pub(crate) behind: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TextBlock {
    /// `TextBounds`.
    pub(crate) bounds: Vec2,
    /// `TextFits`.
    pub(crate) fits: bool,
    /// `ContentText`: the text without its markup.
    pub(crate) content: String,
    pub(crate) glyphs: Vec<PlacedGlyph>,
    pub(crate) rects: Vec<TextRect>,
    /// Where a caret can stand, line by line, for a TextBox.
    pub(crate) carets: Vec<CaretLine>,
}

/// The places a caret can stand on one line, in pixels from the object's
/// top left before UIScales.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CaretLine {
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    /// Each place: the character after it, and its x.
    pub(crate) stops: Vec<(usize, f32)>,
}

/// Lay `source` out in a `size` area. `wrap` overrides where it wraps
/// (`None`: by `TextWrapped` at the area's width); AutomaticSize measures
/// with `Some(None)`, unwrapped.
pub(crate) fn lay_out(
    fonts: &mut Fonts,
    source: &Source,
    size: Vec2,
    wrap: Option<Option<f32>>,
) -> TextBlock {
    lay_out_with(fonts, source, size, wrap, None)
}

fn lay_out_with(
    fonts: &mut Fonts,
    source: &Source,
    size: Vec2,
    wrap: Option<Option<f32>>,
    metrics: Option<shape::Metrics>,
) -> TextBlock {
    layout_spans(fonts, source, size, wrap, &spans_for(source), metrics)
}

pub(crate) fn lay_out_gui(
    fonts: &mut Fonts,
    source: &Source,
    size: Vec2,
    wrap: Option<Option<f32>>,
    density: f64,
) -> TextBlock {
    lay_out_with(
        fonts,
        source,
        size,
        wrap,
        Some(shape::Metrics::bounds(density)),
    )
}

fn spans_for(source: &Source) -> Vec<rich::Span> {
    if source.rich {
        rich::parse(&source.text, &source.style)
            .unwrap_or_else(|| rich::plain(&source.text, &source.style))
    } else {
        rich::plain(&source.text, &source.style)
    }
}

impl super::Gui {
    /// Metadata shares the same family cache as rendered labels.
    pub fn font_family(&mut self, url: &str) -> Result<std::sync::Arc<FontFamilyInfo>, FontError> {
        self.fonts.require_family(url)
    }

    /// Measure without clipping to a viewport. A zero width disables wrapping.
    pub fn text_bounds(
        &mut self,
        text: &str,
        font: Font,
        size: f32,
        width: f32,
        rich: bool,
    ) -> Result<Vec2, FontError> {
        self.text_bounds_with(text, font, size, width, rich, None)
    }

    /// `TextService:GetTextBoundsAsync` on `client` (or server) with
    /// Studio's measured side-specific metrics: fractional sizes floor.
    pub fn text_bounds_on(
        &mut self,
        text: &str,
        font: Font,
        size: f32,
        width: f32,
        rich: bool,
        client: bool,
    ) -> Result<Vec2, FontError> {
        self.text_bounds_with(
            text,
            font,
            size,
            width,
            rich,
            Some(shape::Metrics::bounds(self.density.measured(client))),
        )
    }

    /// `TextService:GetTextSize` on `client` (or server) with Studio's
    /// measured side-specific metrics: fractional sizes round.
    pub fn text_size_on(
        &mut self,
        text: &str,
        font: Font,
        size: f32,
        frame: Vec2,
        client: bool,
    ) -> Vec2 {
        let source = Source::plain(text, font, size);
        lay_out_with(
            &mut self.fonts,
            &source,
            frame,
            Some(Some(frame.x)),
            Some(shape::Metrics::get_size(self.density.measured(client))),
        )
        .bounds
    }

    fn text_bounds_with(
        &mut self,
        text: &str,
        font: Font,
        size: f32,
        width: f32,
        rich: bool,
        metrics: Option<shape::Metrics>,
    ) -> Result<Vec2, FontError> {
        let mut source = Source::plain(text, font, size);
        source.rich = rich;
        let spans = spans_for(&source);
        self.fonts.require_face(&source.style.font)?;
        for span in &spans {
            if span.style.font != source.style.font {
                self.fonts.require_face(&span.style.font)?;
            }
        }
        let wrap = (width > 0.0).then_some(width);
        Ok(layout_spans(
            &mut self.fonts,
            &source,
            Vec2::new(width, 0.0),
            Some(wrap),
            &spans,
            metrics,
        )
        .bounds)
    }
}

fn layout_spans(
    fonts: &mut Fonts,
    source: &Source,
    size: Vec2,
    wrap: Option<Option<f32>>,
    spans: &[rich::Span],
    metrics: Option<shape::Metrics>,
) -> TextBlock {
    let content: String = spans.iter().map(|s| s.text.as_str()).collect();
    let wrap_at = wrap.unwrap_or((source.wrapped || source.scaled).then_some(size.x));
    let shaped = Shaped::new(fonts, source, spans);
    let mut set = if source.scaled {
        scaled(fonts, source, spans, &shaped, size, metrics)
    } else {
        set_lines(fonts, source, spans, &shaped, None, wrap_at, metrics)
    };
    // Measured: unwrapped text taller than the object still fits (21-pixel
    // text in a 120 × 10 button).
    let tall = wrap_at.is_some() && set.size.y > size.y;
    let mut fits = set.size.x <= size.x && !tall;
    if wrap.is_none() && wrap_at.is_some() {
        fits &= !set.keep_fitting(size.y);
    }
    let mut block = TextBlock {
        bounds: Vec2::new(set.size.x, set.size.y.floor()),
        fits,
        content,
        glyphs: Vec::new(),
        rects: Vec::new(),
        carets: Vec::new(),
    };
    place(&mut block, source, spans, &set, size);
    block
}

#[cfg(test)]
mod tests;
