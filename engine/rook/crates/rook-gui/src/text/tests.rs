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

fn unset(client: bool) -> f64 {
    Density::default().measured(client)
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
        (345.0, 72.0, true)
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
        44.0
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
    assert_eq!(bounds(&mut f, &wrap, (150.0, 200.0)), (136.0, 180.0, true));
    let mut long = source("Supercalifragilistic word", "Legacy", 24.0);
    long.wrapped = true;
    let (w, h, fits) = bounds(&mut f, &long, (60.0, 200.0));
    assert!(w <= 60.0 && h == 180.0 && !fits, "{w} {h} {fits}");
    let nowrap = bounds(&mut f, &source(fox, "Legacy", 24.0), (150.0, 200.0));
    assert!(!nowrap.2);

    let mut hi = source("Hi", "Legacy", 24.0);
    hi.scaled = true;
    assert_eq!(bounds(&mut f, &hi, (200.0, 50.0)), (42.0, 50.0, true));
    assert_eq!(bounds(&mut f, &hi, (600.0, 400.0)), (83.0, 100.0, true));
    // A UITextSizeConstraint holds the TextSize: 20, so 30-pixel lines.
    hi.size_limits = Some((1.0, 20.0));
    assert_eq!(bounds(&mut f, &hi, (200.0, 50.0)).1, 30.0);
    hi.size_limits = None;
    let mut hello = source("Hello, world!", "Legacy", 24.0);
    hello.scaled = true;
    let two = bounds(&mut f, &hello, (100.0, 200.0)).1;
    assert_eq!(two, 84.0);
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
    assert_eq!(raw, 292.0);
    let mut sized = source("A<font size=\"40\">B</font>", "Legacy", 24.0);
    sized.rich = true;
    assert_eq!(bounds(&mut f, &sized, area), (57.0, 60.0, true));
    let mut arial_sized = source("A<font size=\"40\">B</font>", "Arial", 24.0);
    arial_sized.rich = true;
    assert_eq!(bounds(&mut f, &arial_sized, area), (38.0, 40.0, true));
    let mut amp = source("a &amp; b &lt;", "Legacy", 24.0);
    amp.rich = true;
    assert_eq!(bounds(&mut f, &amp, area).0, 101.0);
    let arial_plain = source("a & b <", "Arial", 24.0);
    assert_eq!(bounds(&mut f, &arial_plain, area).0, 68.0);
    let mut arial_rich = source("a &amp; b &lt;", "Arial", 24.0);
    arial_rich.rich = true;
    assert_eq!(bounds(&mut f, &arial_rich, area).0, 68.0);
    let legacy_plain = source("AB", "Legacy", 40.0);
    assert_eq!(bounds(&mut f, &legacy_plain, area).0, 70.0);
    let mut legacy_rich = source("AB", "Legacy", 40.0);
    legacy_rich.rich = true;
    assert_eq!(bounds(&mut f, &legacy_rich, area).0, 70.0);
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

fn label_bounds(
    fonts: &mut Fonts,
    text: &str,
    font: &str,
    size: f32,
    rich: bool,
    client: bool,
    area: (f32, f32),
) -> (f32, f32) {
    let mut s = source(text, font, size);
    s.rich = rich;
    let block = lay_out_gui(fonts, &s, Vec2::new(area.0, area.1), None, unset(client));
    (block.bounds.x, block.bounds.y)
}

/// `TextService` measurement on one host side: `GetTextBoundsAsync`
/// (`get_size` false, fractional sizes floor) or `GetTextSize` (true,
/// fractional sizes round), wrapped to `width` inside a wide frame.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per column of a measured row"
)]
fn service_measure(
    fonts: &mut Fonts,
    text: &str,
    font: &str,
    size: f32,
    rich: bool,
    client: bool,
    get_size: bool,
    width: f32,
) -> (f32, f32) {
    let mut s = source(text, font, size);
    s.rich = rich;
    s.wrapped = true;
    let metrics = if get_size {
        shape::Metrics::get_size(unset(client))
    } else {
        shape::Metrics::bounds(unset(client))
    };
    let area = Vec2::new(width, if get_size { 400.0 } else { 0.0 });
    let wrap = if get_size {
        Some(Some(width))
    } else {
        Some((width > 0.0).then_some(width))
    };
    let block = lay_out_with(fonts, &s, area, wrap, Some(metrics));
    (block.bounds.x, block.bounds.y)
}

#[test]
fn long_runs_take_each_advance_from_the_unrounded_em() {
    let mut f = need_fonts!();
    for (glyph, size, width) in [("i", 19.0, 784.0), ("m", 31.0, 4222.0), ("1", 40.0, 3241.0)] {
        let text = glyph.repeat(200);
        let measured = service_measure(
            &mut f,
            &text,
            "SourceSans",
            size,
            false,
            false,
            false,
            100000.0,
        );
        assert_eq!(measured.0, width, "{glyph} {size}");
    }
}

#[test]
fn text_service_metrics_match_measured_host_scales() {
    let mut f = need_fonts!();
    // Rows from out/relay-coverage/be117-scale-analysis/native1 and
    // out/relay-coverage/world-batches/night1/font-scale-live/studio1.
    for (text, font, size, server, client) in [
        ("HHHHHHHH", "Legacy", 13.0, (101.0, 19.0), (101.0, 20.0)),
        ("HHHHHHHH", "Legacy", 24.0, (186.0, 36.0), (184.0, 36.0)),
        ("HHHHHHHH", "Arial", 32.0, (166.0, 32.0), (164.0, 32.0)),
        ("HHHHHHHH", "SourceSans", 32.0, (137.0, 32.0), (135.0, 32.0)),
        ("AVAVAVAV", "SourceSans", 19.0, (66.0, 19.0), (64.0, 19.0)),
        ("Wg Wg", "SourceSans", 13.25, (31.0, 13.0), (30.0, 13.0)),
        ("HHHHHHHH", "Legacy", 23.75, (176.0, 34.0), (176.0, 35.0)),
    ] {
        assert_eq!(
            service_measure(&mut f, text, font, size, false, false, false, 8000.0),
            server,
            "server bounds {font} {size} {text:?}"
        );
        assert_eq!(
            service_measure(&mut f, text, font, size, false, true, false, 8000.0),
            client,
            "client bounds {font} {size} {text:?}"
        );
    }
    // Frames are not exact multiples of a rounded single-glyph advance:
    // Studio's server width for eight H at Legacy 24 is 186, not 8 * 23.
    let h8 = service_measure(
        &mut f, "HHHHHHHH", "Legacy", 24.0, false, false, false, 8000.0,
    );
    let h1 = service_measure(&mut f, "H", "Legacy", 24.0, false, false, false, 8000.0);
    assert_eq!(h1, (23.0, 36.0));
    assert_ne!(h8.0, h1.0 * 8.0);
    // GetTextSize rounds fractional Size; GetTextBoundsAsync floors it.
    for (text, font, size, bounds_server, bounds_client, size_server, size_client) in [
        (
            "HHHHHHHH",
            "Legacy",
            13.75,
            (101.0, 19.0),
            (101.0, 20.0),
            (111.0, 21.0),
            (108.0, 21.0),
        ),
        (
            "HHHHHHHH",
            "Legacy",
            23.75,
            (176.0, 34.0),
            (176.0, 35.0),
            (186.0, 36.0),
            (184.0, 36.0),
        ),
    ] {
        assert_eq!(
            service_measure(&mut f, text, font, size, false, false, false, 8000.0),
            bounds_server,
            "server bounds fractional {size}"
        );
        assert_eq!(
            service_measure(&mut f, text, font, size, false, true, false, 8000.0),
            bounds_client,
            "client bounds fractional {size}"
        );
        assert_eq!(
            service_measure(&mut f, text, font, size, false, false, true, 8000.0),
            size_server,
            "server GetTextSize fractional {size}"
        );
        assert_eq!(
            service_measure(&mut f, text, font, size, false, true, true, 8000.0),
            size_client,
            "client GetTextSize fractional {size}"
        );
    }
}

#[test]
fn client_label_metrics_match_measured_captures() {
    let mut f = need_fonts!();
    let area = (3000.0, 400.0);
    for (font, size, rows) in [
        (
            "Legacy",
            24.0,
            [
                ("literal-plain", "a & b <", false, (102.0, 36.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (200.0, 36.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (102.0, 36.0)),
                ("rich-plain", "AB", false, (43.0, 36.0)),
                ("rich-marks", "AB", true, (43.0, 36.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (57.0, 60.0),
                ),
            ],
        ),
        (
            "Legacy",
            40.0,
            [
                ("literal-plain", "a & b <", false, (168.0, 60.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (331.0, 60.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (168.0, 60.0)),
                ("rich-plain", "AB", false, (70.0, 60.0)),
                ("rich-marks", "AB", true, (70.0, 60.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (70.0, 60.0),
                ),
            ],
        ),
        (
            "Arial",
            24.0,
            [
                ("literal-plain", "a & b <", false, (68.0, 24.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (134.0, 24.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (68.0, 24.0)),
                ("rich-plain", "AB", false, (29.0, 24.0)),
                ("rich-marks", "AB", true, (29.0, 24.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (38.0, 40.0),
                ),
            ],
        ),
        (
            "Arial",
            40.0,
            [
                ("literal-plain", "a & b <", false, (113.0, 40.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (221.0, 40.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (113.0, 40.0)),
                ("rich-plain", "AB", false, (47.0, 40.0)),
                ("rich-marks", "AB", true, (47.0, 40.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (47.0, 40.0),
                ),
            ],
        ),
        (
            "SourceSans",
            24.0,
            [
                ("literal-plain", "a & b <", false, (54.0, 24.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (115.0, 24.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (54.0, 24.0)),
                ("rich-plain", "AB", false, (22.0, 24.0)),
                ("rich-marks", "AB", true, (22.0, 24.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (30.0, 40.0),
                ),
            ],
        ),
        (
            "SourceSans",
            40.0,
            [
                ("literal-plain", "a & b <", false, (89.0, 40.0)),
                ("escaped-plain", "a &amp; b &lt;", false, (189.0, 40.0)),
                ("escaped-rich", "a &amp; b &lt;", true, (89.0, 40.0)),
                ("rich-plain", "AB", false, (37.0, 40.0)),
                ("rich-marks", "AB", true, (37.0, 40.0)),
                (
                    "size-rich",
                    "A<font size=\"40\">B</font>",
                    true,
                    (37.0, 40.0),
                ),
            ],
        ),
    ] {
        for (tag, text, rich, expected) in rows {
            let got = label_bounds(&mut f, text, font, size, rich, true, area);
            assert_eq!(got, expected, "client label {font} {size} {tag}");
            assert_eq!(
                got,
                service_measure(&mut f, text, font, size, rich, true, false, area.0),
                "label equals GetTextBoundsAsync {font} {size} {tag}"
            );
        }
    }
    let parity_area = (8000.0, 400.0);
    for (font, plain, rich_text, expected) in [
        ("Legacy", "x > y & z", "x &gt; y &amp; z", (88.0, 26.0)),
        ("Arial", "x > y & z", "x &gt; y &amp; z", (59.0, 17.0)),
        ("SourceSans", "x > y & z", "x &gt; y &amp; z", (45.0, 17.0)),
    ] {
        assert_eq!(
            label_bounds(&mut f, plain, font, 17.0, false, true, parity_area),
            expected,
            "client label parity lit {font}"
        );
        assert_eq!(
            label_bounds(&mut f, rich_text, font, 17.0, true, true, parity_area),
            expected,
            "client label parity rich {font}"
        );
    }
}

#[test]
fn client_label_metrics_preserve_rich_wrap_and_negative_controls() {
    let mut f = need_fonts!();
    let area = (3000.0, 400.0);
    for (font, size, plain, escaped_plain, rich_plain, rich_marks) in [
        (
            "Legacy",
            24.0,
            (102.0, 36.0),
            (200.0, 36.0),
            (43.0, 36.0),
            (43.0, 36.0),
        ),
        (
            "Legacy",
            40.0,
            (168.0, 60.0),
            (331.0, 60.0),
            (70.0, 60.0),
            (70.0, 60.0),
        ),
        (
            "Arial",
            24.0,
            (68.0, 24.0),
            (134.0, 24.0),
            (29.0, 24.0),
            (29.0, 24.0),
        ),
        (
            "Arial",
            40.0,
            (113.0, 40.0),
            (221.0, 40.0),
            (47.0, 40.0),
            (47.0, 40.0),
        ),
        (
            "SourceSans",
            24.0,
            (54.0, 24.0),
            (115.0, 24.0),
            (22.0, 24.0),
            (22.0, 24.0),
        ),
        (
            "SourceSans",
            40.0,
            (89.0, 40.0),
            (189.0, 40.0),
            (37.0, 40.0),
            (37.0, 40.0),
        ),
    ] {
        assert_eq!(
            label_bounds(&mut f, "a & b <", font, size, false, true, area),
            plain,
            "literal {font} {size}"
        );
        assert_eq!(
            label_bounds(&mut f, "a &amp; b &lt;", font, size, false, true, area),
            escaped_plain,
            "escaped plain {font} {size}"
        );
        assert_ne!(
            escaped_plain, plain,
            "markup stays literal when RichText is off {font} {size}"
        );
        assert_eq!(
            label_bounds(&mut f, "a &amp; b &lt;", font, size, true, true, area),
            plain,
            "escaped rich equals plain {font} {size}"
        );
        assert_eq!(
            label_bounds(&mut f, "AB", font, size, true, true, area),
            rich_plain,
            "rich marks keep size {font} {size}"
        );
        assert_eq!(
            label_bounds(&mut f, "AB", font, size, false, true, area),
            rich_marks,
            "plain AB {font} {size}"
        );
    }

    let mut wrapped = source("HHHHHHHH", "SourceSans", 24.0);
    wrapped.wrapped = true;
    let at = |fonts: &mut Fonts, area: (f32, f32), s: &Source| {
        let block = lay_out_gui(fonts, s, Vec2::new(area.0, area.1), None, 2.0);
        (block.bounds.x, block.bounds.y, block.fits)
    };
    assert_eq!(at(&mut f, (102.0, 400.0), &wrapped), (102.0, 24.0, true));
    assert_eq!(at(&mut f, (101.0, 400.0), &wrapped), (89.0, 48.0, true));
    assert_eq!(at(&mut f, (101.0, 48.0), &wrapped), (89.0, 48.0, true));
    assert_eq!(at(&mut f, (101.0, 47.0), &wrapped), (89.0, 24.0, false));
    assert_eq!(at(&mut f, (103.0, 400.0), &wrapped), (102.0, 24.0, true));
    let unwrapped = source("HHHHHHHH", "SourceSans", 24.0);
    assert_eq!(at(&mut f, (101.0, 24.0), &unwrapped), (102.0, 24.0, false));

    let mut rich = source("a &amp; b &lt;", "Legacy", 24.0);
    rich.rich = true;
    let server = lay_out_gui(&mut f, &rich, Vec2::new(area.0, area.1), None, 1.0);
    assert_eq!((server.bounds.x, server.bounds.y), (103.0, 36.0));
    let client = lay_out_gui(&mut f, &rich, Vec2::new(area.0, area.1), None, 2.0);
    assert_eq!((client.bounds.x, client.bounds.y), (102.0, 36.0));

    let mut hi = source("Hi", "Legacy", 24.0);
    hi.scaled = true;
    let scaled = |fonts: &mut Fonts, s: &Source, area: (f32, f32)| {
        let block = lay_out_gui(fonts, s, Vec2::new(area.0, area.1), None, 2.0);
        (block.bounds.x, block.bounds.y, block.fits)
    };
    assert_eq!(scaled(&mut f, &hi, (200.0, 50.0)), (42.0, 50.0, true));
    assert_eq!(scaled(&mut f, &hi, (600.0, 400.0)), (83.0, 100.0, true));
    let mut hello = source("Hello, world!", "Legacy", 24.0);
    hello.scaled = true;
    assert_eq!(scaled(&mut f, &hello, (100.0, 200.0)).1, 84.0);
}

/// Measured in Studio 0.751 (spans-fixed and metrics-restored): the
/// side-specific line scale keeps rich escapes equivalent to plain text,
/// mixed sizes floor per span, wrap thresholds use the measured line
/// width, and width modes agree with GetTextSize.
#[test]
fn text_service_metrics_preserve_rich_and_wrap_controls() {
    let mut f = need_fonts!();
    for (client, plain, escaped_plain, escaped_rich) in [
        (false, (103.0, 36.0), (202.0, 36.0), (103.0, 36.0)),
        (true, (102.0, 36.0), (200.0, 36.0), (102.0, 36.0)),
    ] {
        let literal = |text, rich, f: &mut Fonts| {
            service_measure(f, text, "Legacy", 24.0, rich, client, false, 8000.0)
        };
        assert_eq!(literal("a & b <", false, &mut f), plain);
        assert_eq!(literal("a &amp; b &lt;", false, &mut f), escaped_plain);
        assert_eq!(literal("a &amp; b &lt;", true, &mut f), escaped_rich);
        assert_eq!(escaped_rich, plain);
        assert_eq!(
            service_measure(
                &mut f,
                "a &amp; b &lt;",
                "Legacy",
                24.0,
                false,
                client,
                true,
                8000.0
            ),
            escaped_plain
        );
    }
    for (font, expected) in [
        ("Legacy", (57.0, 60.0)),
        ("Arial", (38.0, 40.0)),
        ("SourceSans", (30.0, 40.0)),
    ] {
        for client in [false, true] {
            assert_eq!(
                service_measure(
                    &mut f,
                    "A<font size=\"40\">B</font>",
                    font,
                    24.0,
                    true,
                    client,
                    false,
                    8000.0
                ),
                expected,
                "size-rich {font} client={client}"
            );
        }
    }
    for (client, cases) in [
        (
            false,
            [
                ("Legacy", (186.0, 36.0), (163.0, 72.0)),
                ("Arial", (126.0, 24.0), (110.0, 48.0)),
                ("SourceSans", (104.0, 24.0), (91.0, 48.0)),
            ],
        ),
        (
            true,
            [
                ("Legacy", (184.0, 36.0), (161.0, 72.0)),
                ("Arial", (123.0, 24.0), (108.0, 48.0)),
                ("SourceSans", (102.0, 24.0), (89.0, 48.0)),
            ],
        ),
    ] {
        for (font, base, wrapped) in cases {
            let at = |width, f: &mut Fonts| {
                service_measure(f, "HHHHHHHH", font, 24.0, false, client, false, width)
            };
            assert_eq!(at(8000.0, &mut f), base, "base {font} client={client}");
            assert_eq!(
                at(base.0 - 1.0, &mut f),
                wrapped,
                "base - 1 {font} client={client}"
            );
            assert_eq!(
                at(base.0 + 1.0, &mut f),
                base,
                "base + 1 {font} client={client}"
            );
            assert_eq!(
                service_measure(&mut f, "HHHHHHHH", font, 24.0, false, client, true, 8000.0),
                base,
                "GetTextSize {font} client={client}"
            );
            let text = "Wg Wg Wg Wg";
            let size = service_measure(&mut f, text, font, 24.0, false, client, true, 8000.0);
            for width in [0.0, 1000.0, 8000.0] {
                assert_eq!(
                    service_measure(&mut f, text, font, 24.0, false, client, false, width),
                    size,
                    "width mode {width} {font} client={client}"
                );
            }
        }
    }
}

#[test]
fn label_lines_round_the_pen_across_the_whole_text() {
    let mut f = need_fonts!();
    for client in [false, true] {
        for (text, line_height, expected) in [
            ("A\n", 1.0, (21.0, 72.0)),
            ("A\nB", 1.0, (22.0, 72.0)),
            ("A\nB", 1.5, (22.0, 90.0)),
        ] {
            let mut s = source(text, "Legacy", 24.0);
            s.line_height = line_height;
            let b = lay_out_gui(&mut f, &s, Vec2::new(400.0, 200.0), None, unset(client)).bounds;
            assert_eq!((b.x, b.y), expected, "{text:?} client={client}");
        }
    }
    let mut fox = source(
        "The quick brown fox jumps over the lazy dog",
        "Legacy",
        24.0,
    );
    fox.wrapped = true;
    for (client, expected) in [(false, (140.0, 180.0)), (true, (138.0, 180.0))] {
        let b = lay_out_gui(&mut f, &fox, Vec2::new(150.0, 200.0), None, unset(client));
        assert_eq!(
            (b.bounds.x, b.bounds.y, b.fits),
            (expected.0, expected.1, true)
        );
    }
}

#[test]
fn server_labels_match_measured_captures() {
    let mut f = need_fonts!();
    let wide = (8000.0, 400.0);
    for (font, size, expected) in [
        ("Legacy", 13.25, (101.0, 19.0)),
        ("Legacy", 13.75, (101.0, 19.0)),
        ("Legacy", 23.75, (176.0, 34.0)),
        ("Arial", 13.75, (70.0, 13.0)),
        ("Arial", 23.75, (121.0, 23.0)),
        ("SourceSans", 13.25, (58.0, 13.0)),
        ("SourceSans", 13.75, (58.0, 13.0)),
        ("SourceSans", 23.75, (100.0, 23.0)),
    ] {
        assert_eq!(
            label_bounds(&mut f, "HHHHHHHH", font, size, false, false, wide),
            expected,
            "{font} {size}"
        );
    }
    for (font, small, big, hello) in [
        ("Legacy", (42.0, 50.0), (83.0, 100.0), (100.0, 84.0)),
        ("Arial", (42.0, 50.0), (83.0, 100.0), (100.0, 84.0)),
        ("SourceSans", (36.0, 50.0), (72.0, 100.0), (98.0, 90.0)),
    ] {
        for (text, area, expected) in [
            ("Hi", Vec2::new(200.0, 50.0), small),
            ("Hi", Vec2::new(600.0, 400.0), big),
            ("Hello, world!", Vec2::new(100.0, 200.0), hello),
        ] {
            let mut s = source(text, font, 24.0);
            s.scaled = true;
            let b = lay_out_gui(&mut f, &s, area, None, 1.0);
            assert_eq!(
                (b.bounds.x, b.bounds.y, b.fits),
                (expected.0, expected.1, true)
            );
        }
    }
    let mut split = source("Supercalifragilistic word", "Legacy", 24.0);
    split.wrapped = true;
    for (height, expected) in [(200.0, (57.0, 180.0)), (179.0, (57.0, 144.0))] {
        let b = lay_out_gui(&mut f, &split, Vec2::new(60.0, height), None, 1.0);
        assert_eq!(
            (b.bounds.x, b.bounds.y, b.fits),
            (expected.0, expected.1, false)
        );
    }
}

#[test]
fn single_density_layout_matches_the_be_512_client_capture() {
    let mut f = need_fonts!();
    let ten = "H".repeat(10);
    for (text, font, size, rich, scaled, area, expected) in [
        (
            "Hello, world!",
            "SourceSans",
            24.0,
            false,
            false,
            (400.0, 200.0),
            (106.0, 24.0),
        ),
        (
            "Hello, world!",
            "Legacy",
            48.0,
            false,
            false,
            (2000.0, 400.0),
            (349.0, 72.0),
        ),
        (
            "Hello",
            "Legacy",
            13.0,
            false,
            false,
            (400.0, 200.0),
            (40.0, 19.0),
        ),
        (
            &ten,
            "SourceSans",
            100.0,
            false,
            false,
            (3000.0, 400.0),
            (524.0, 100.0),
        ),
        (
            "",
            "Legacy",
            24.0,
            false,
            false,
            (400.0, 200.0),
            (0.0, 36.0),
        ),
        (
            "a   ",
            "Legacy",
            24.0,
            false,
            false,
            (400.0, 200.0),
            (45.0, 36.0),
        ),
        (
            "A\nB",
            "Legacy",
            24.0,
            false,
            false,
            (400.0, 200.0),
            (22.0, 72.0),
        ),
        (
            "A\n",
            "Legacy",
            24.0,
            false,
            false,
            (400.0, 200.0),
            (21.0, 72.0),
        ),
        (
            "Hi",
            "Legacy",
            24.0,
            false,
            true,
            (200.0, 50.0),
            (42.0, 50.0),
        ),
        (
            "Hi",
            "Legacy",
            24.0,
            false,
            true,
            (600.0, 400.0),
            (83.0, 100.0),
        ),
        (
            "A<font size=\"40\">B</font>",
            "Legacy",
            24.0,
            true,
            false,
            (400.0, 200.0),
            (57.0, 60.0),
        ),
        (
            "a &amp; b &lt;",
            "Legacy",
            24.0,
            true,
            false,
            (400.0, 200.0),
            (103.0, 36.0),
        ),
    ] {
        let mut s = source(text, font, size);
        s.rich = rich;
        s.scaled = scaled;
        let area = Vec2::new(area.0, area.1);
        let metrics = Some(shape::Metrics::bounds(1.0));
        let b = lay_out_with(&mut f, &s, area, None, metrics);
        assert_eq!(
            (b.bounds.x, b.bounds.y, b.fits),
            (expected.0, expected.1, true),
            "{text:?}"
        );
    }
}
