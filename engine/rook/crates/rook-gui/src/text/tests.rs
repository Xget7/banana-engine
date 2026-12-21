use std::sync::Arc;

use rook_content::Resolver;
use rook_types::font_from_enum;

use super::*;

fn fonts() -> Option<Fonts> {
    let mut fonts = Fonts::default();
    fonts.set_resolver(Arc::new(Resolver::new(crate::tests::font_content()?)));
    Some(fonts)
}

fn source(text: &str, font: &str, size: f32) -> Source {
    Source {
        text: text.into(),
        rich: false,
        style: Style {
            font: font_from_enum(font).unwrap(),
            size,
            color: [0.0; 3],
            transparency: 0.0,
            underline: false,
            strike: false,
            stroke: None,
            mark: None,
            case: Case::AsWritten,
        },
        wrapped: false,
        scaled: false,
        size_limits: None,
        align: Vec2::splat(0.5),
        line_height: 1.0,
        visible: None,
        carets: Carets::None,
    }
}

fn bounds(fonts: &mut Fonts, s: &Source, area: (f32, f32)) -> (f32, f32, bool) {
    let b = lay_out(fonts, s, Vec2::new(area.0, area.1), None);
    (b.bounds.x, b.bounds.y, b.fits)
}

macro_rules! need_fonts {
    () => {
        match fonts() {
            Some(f) => f,
            None => return,
        }
    };
}

#[test]
fn rook_widths_and_heights() {
    let mut f = need_fonts!();
    let area = (400.0, 200.0);
    let hello = "Hello, world!";
    assert_eq!(
        bounds(&mut f, &source(hello, "SourceSans", 24.0), area),
        (107.0, 24.0, true)
    );
    assert_eq!(bounds(&mut f, &source(hello, "Arial", 24.0), area).1, 24.0);
    assert_eq!(
        bounds(&mut f, &source(hello, "Legacy", 48.0), (2000.0, 400.0)),
        (354.0, 72.0, true)
    );
    assert_eq!(bounds(&mut f, &source(hello, "Legacy", 24.0), area).1, 36.0);
    assert_eq!(
        bounds(&mut f, &source("Hello", "Legacy", 13.0), area),
        (40.0, 19.0, true)
    );
    assert_eq!(
        bounds(
            &mut f,
            &source(&"H".repeat(10), "SourceSans", 100.0),
            (3000.0, 400.0)
        )
        .0,
        520.0
    );
    // Arial is drawn with Arimo, Gotham with Montserrat.
    assert_eq!(
        bounds(&mut f, &source(hello, "Arial", 100.0), area).0,
        bounds(&mut f, &source(hello, "Arimo", 100.0), area).0
    );
    assert!(bounds(&mut f, &source(hello, "Gotham", 24.0), area).0 > 0.0);
}

#[test]
fn hinted_widths_survive_size_changes() {
    let mut f = need_fonts!();
    for (text, size, expected) in [
        ("A", 24.0, 21.0),
        ("Hello", 13.0, 40.0),
        ("B", 24.0, 22.0),
        ("A", 24.0, 21.0),
    ] {
        let s = source(text, "Legacy", size);
        assert_eq!(
            bounds(&mut f, &s, (expected, 100.0)),
            (expected, (size * 1.5).floor(), true)
        );
        assert!(!bounds(&mut f, &s, (expected - 1.0, 100.0)).2);
    }
}

#[test]
fn gotham_bold_widths_match_cycle19_measurement() {
    let mut f = need_fonts!();
    let area = (1000.0, 100.0);
    let word = source("GLASSWAKE", "GothamBold", 20.0);
    assert_eq!(bounds(&mut f, &word, area), (113.0, 20.0, true));
    assert_eq!(
        bounds(&mut f, &source("G", "GothamBold", 20.0), area),
        (13.0, 20.0, true)
    );
    let narrow = bounds(&mut f, &word, (112.0, 100.0));
    assert_eq!((narrow.0, narrow.2), (113.0, false));
}

#[test]
fn lines() {
    let mut f = need_fonts!();
    let area = (400.0, 200.0);
    assert_eq!(
        bounds(&mut f, &source("", "Legacy", 24.0), area),
        (0.0, 36.0, true)
    );
    assert_eq!(
        bounds(&mut f, &source("a   ", "Legacy", 24.0), area).0,
        45.0
    );
    assert_eq!(
        bounds(&mut f, &source("A\nB", "Legacy", 24.0), area),
        (22.0, 72.0, true)
    );
    assert_eq!(
        bounds(&mut f, &source("A\n", "Legacy", 24.0), area),
        (21.0, 72.0, true)
    );
    let mut tall = source("A\nB", "Legacy", 24.0);
    tall.line_height = 1.5;
    assert_eq!(bounds(&mut f, &tall, area), (22.0, 90.0, true));
}

#[test]
fn rook_wrapping_and_scaling() {
    let mut f = need_fonts!();
    let fox = "The quick brown fox jumps over the lazy dog";
    let mut wrap = source(fox, "Legacy", 24.0);
    wrap.wrapped = true;
    assert_eq!(bounds(&mut f, &wrap, (150.0, 200.0)), (139.0, 180.0, true));
    let mut long = source("Supercalifragilistic word", "Legacy", 24.0);
    long.wrapped = true;
    let (w, h, fits) = bounds(&mut f, &long, (60.0, 200.0));
    assert!(w <= 60.0 && h == 180.0 && !fits, "{w} {h} {fits}");
    let nowrap = bounds(&mut f, &source(fox, "Legacy", 24.0), (150.0, 200.0));
    assert!(!nowrap.2);

    let mut hi = source("Hi", "Legacy", 24.0);
    hi.scaled = true;
    assert_eq!(bounds(&mut f, &hi, (200.0, 50.0)), (43.0, 50.0, true));
    assert_eq!(bounds(&mut f, &hi, (600.0, 400.0)), (84.0, 100.0, true));
    // A UITextSizeConstraint holds the TextSize: 20, so 30-pixel lines.
    hi.size_limits = Some((1.0, 20.0));
    assert_eq!(bounds(&mut f, &hi, (200.0, 50.0)).1, 30.0);
    hi.size_limits = None;
    let mut hello = source("Hello, world!", "Legacy", 24.0);
    hello.scaled = true;
    let two = bounds(&mut f, &hello, (100.0, 200.0)).1;
    assert!(two == 80.0 || two == 82.0, "{two}");
}

/// TextScaled tries sizes until its text fits but shapes it once: each
/// size only sets the shaped glyphs again and breaks the lines.
#[test]
fn scaled_text_shapes_once() {
    let mut f = need_fonts!();
    let mut hello = source("Hello, world!", "Legacy", 24.0);
    hello.scaled = true;
    let shapings = || shape::SHAPINGS.with(std::cell::Cell::get);
    let before = shapings();
    lay_out(&mut f, &hello, Vec2::new(100.0, 200.0), None);
    assert_eq!(shapings() - before, 1);
}

/// A run shaped once isn't shaped again, at the same size or another,
/// and lays out as it did the first time.
#[test]
fn runs_are_shaped_once() {
    let mut f = need_fonts!();
    let shapings = || shape::SHAPINGS.with(std::cell::Cell::get);
    let area = Vec2::new(200.0, 50.0);
    let small = source(
        "Workspace
Lighting",
        "Legacy",
        14.0,
    );
    let big = source("Workspace", "Legacy", 24.0);
    let before = shapings();
    let first = lay_out(&mut f, &small, area, None);
    let once = shapings() - before;
    assert_eq!(lay_out(&mut f, &small, area, None), first);
    let kept = lay_out(&mut f, &big, area, None);
    assert_eq!(shapings() - before, once);
    assert_eq!(lay_out(&mut need_fonts!(), &big, area, None), kept);
}

#[test]
fn rook_rich_text() {
    let mut f = need_fonts!();
    let area = (400.0, 200.0);
    let mut rich = source("<b>Hello</b>, world!", "Legacy", 24.0);
    rich.rich = true;
    let plain = bounds(&mut f, &source("Hello, world!", "Legacy", 24.0), area).0;
    let bold = bounds(&mut f, &rich, area).0;
    assert!(bold > plain && bold < plain + 10.0, "{bold} vs {plain}");
    rich.rich = false;
    let raw = bounds(&mut f, &rich, area).0;
    assert_eq!(raw, 294.0);
    let mut sized = source("A<font size=\"40\">B</font>", "Legacy", 24.0);
    sized.rich = true;
    assert_eq!(bounds(&mut f, &sized, area), (57.0, 60.0, true));
    let mut amp = source("a &amp; b &lt;", "Legacy", 24.0);
    amp.rich = true;
    assert_eq!(bounds(&mut f, &amp, area).0, 103.0);
}

/// A TextBox's caret stops: before each character, at each line's end,
/// and at the start of a line after a newline.
#[test]
fn caret_stops() {
    let mut f = need_fonts!();
    let s = Source {
        align: Vec2::ZERO,
        carets: Carets::Text,
        ..source("ab\ncd", "SourceSans", 20.0)
    };
    let b = lay_out(&mut f, &s, Vec2::new(200.0, 100.0), None);
    let (start, height) = b.caret(0).unwrap();
    assert_eq!((start, height), (Vec2::ZERO, 20.0));
    let end_of_first = b.caret(2).unwrap().0;
    assert!(end_of_first.x > 0.0 && end_of_first.y == 0.0);
    assert_eq!(b.caret(3).unwrap().0, Vec2::new(0.0, 20.0));
    assert_eq!(b.index_at(Vec2::new(-5.0, 25.0)), Some(3));
    assert_eq!(b.index_at(Vec2::new(500.0, 25.0)), Some(5));
    // An empty box shows its placeholder; the caret can only be at 0.
    let empty = Source {
        carets: Carets::Placeholder,
        ..s
    };
    let b = lay_out(&mut f, &empty, Vec2::new(200.0, 100.0), None);
    assert_eq!(b.index_at(Vec2::new(500.0, 5.0)), Some(0));
}
