# GUI text

Checked against Studio 0.751.0.7511598 on 2026-12-20 and 2026-12-21; rules not listed in the 0.751 comparison were last checked in 0.743 on 2026-10-21.

[M8](../../roadmap/m8-gui.md) step 2.
TextLabel is in 550 archive files, TextButton in 456;
Hint in 145 and Message in 26.
First measured in Studio 0.743 on 2026-10-21,
mostly in edit mode on Baseplate, by reading `TextBounds` and `TextFits`
of TextLabels in a ScreenGui under StarterGui.
The conformance case `gui/text` holds two matching Studio 0.751.0.7511598
client captures from 2026-12-21, in a 797 by 661 viewport on a display
measured at 2 pixels to each GUI pixel.

Code: `rook-gui`'s `text` module (fonts, shaping, lines, rich text,
glyph masks and distance fields) and `draw/objects/text.rs`; the glyph atlas in
`rook-render/src/renderer/gui/atlas.rs`; `Font` in Luau in
`rook-lua/src/types/gui/font.rs`; the `Font` and `FontSize` views in
`rook-lua/src/api/properties/text.rs`.

## Fonts

- A text object's font is its `FontFace`: a family file (JSON listing
  faces by weight and style, each a `rbxasset://` file in the install or
  an `rbxassetid://` asset), a weight and a style.
  Rook picks the face
  nearest the weight in the right style by CSS's rules (Inference).
  Install files load at once; asset ids load through the engine's
  content loader, and their text waits in Source Sans until then.
- **`Enum.Font`** items are `FontFace`s: `Font.fromEnum` gave the family,
  weight and style of every item (`rook_types::LEGACY_FONTS`).
  Setting
  `Font` sets `FontFace`; reading it gives the item whose face it is, or
  `Unknown`.
- **Writing a `Font`** (BE-517, Studio 0.751, set `font-fields`, 68 rows): scripts can write `Family`, `Weight`, `Style` and `Bold`.
  `Weight` and `Style` take only items of their enum, never a number or a name.
  `Bold` reads as true from `SemiBold` up.
  Writing true turns a lighter weight into `Bold`, writing false turns a bold one into `Regular`, and neither touches a weight that already agrees.
  An instance keeps its own copy, so a script changes the font of a label by writing `FontFace` again.
- **Stand-ins**: the install has no `Arial.json` or `GothamSSm.json`.
  Arial's `TextBounds` equal Arimo's and Gotham's equal Montserrat's at
  every size tried, so Rook draws them with those.
- **Legacy** (the font of every TextLabel made with `Instance.new`, and
  of old places) is Arimo drawn half as big again: its `TextBounds` at
  `TextSize` 24 are Arial's at 36, at every size from 1 to 100, and a
  line is 1.5 × `TextSize` tall (19 at 13: the height is floored).
- **`TextSize`** is kept within 1 to 100 (500 read 100, −3 read 1).
  The
  default is 8 for a TextLabel, TextButton or TextBox made with
  `Instance.new`.
- **`FontSize`** is a view of `TextSize`: setting `Size36` makes it 36,
  and 13 reads as `Size14`, the smallest item no smaller.
  Files from
  before `TextSize` save only `FontSize`; loading takes `TextSize` from
  it (Inference: newer files save both, agreeing).

## Widths

- A line of text is `TextSize` tall (Legacy: 1.5 ×), and the font is
  scaled so its hhea ascent to descent is that height.
  Source Sans at
  100 is 79.55 pixels to the em, Arimo 89.5.
- Rook shapes each run once with HarfRust and sets it on a display with
  `d` pixels to each GUI pixel, for labels and `TextService` alike.
  Inference: the steps below are fitted to widths of the regular faces of
  Legacy, Arial and Source Sans in Studio 0.751.0.7511598.
  - `Size` floors to a whole number, except that `GetTextSize` rounds it.
  - The line is `L = floor(Size x scale x d)` display pixels tall,
    `scale` being 1.5 for Legacy.
    The height reported is `ceil(L / d)`.
  - The em is `(L + 1) x unitsPerEm / hhea line`.
    A face with an hhea line gap, such as Arimo, rounds it to 1/64 pixel; one without, such as Source Sans, does not.
    Studio's widths of 200 repeated letters fix each advance, and Source Sans fits the unrounded em at all seven sizes tried (measured, set `interface-input/textem`).
    The line gap only tells the two measured fonts apart (Inference): for Arimo neither rounding fits every row.
  - Each advance, and each kerning adjustment, rounds to 1/64 pixel.
  - The pen runs on through the whole text, across line ends.
    A line is `ceil((round(end) - round(start)) / d)` wide.
- The running pen is why `A\nB` at Legacy 24 is 22 wide although a line of
  either letter is 21, and why `A\n` is 21.
- Saved server traces fit `d` = 1 best.
  The `gui/text` client capture was on a display measured at 2 and fits
  `d` = 2.
  The BE-512 client capture of 2026-12-20 fits `d` = 1, and gave 106
  against 104 for `Hello, world!` at Source Sans 24.
  Inference: its display had one pixel to each GUI pixel; it was not recorded.
- Rook sets a server's text at 1, whatever display it is given.
  A client's text is set at the density its host gives `Gui::set_density`,
  and at 2 until a host gives one.
  A new density lays out every label again, and the next `TextService` call
  or property read measures at it.
  `TextBounds` and `AbsoluteSize` fire their changed signals when they move.
  Inference: densities other than 1 and 2 follow the same steps, and Studio
  measures again when its display changes; neither was captured.
- Text over heads, Hints and Messages still use whole-pixel advances from
  skrifa's automatic hinter.

- `TextBounds` of a text object outside a `LayerCollector` is 0, 0 (measured).
- `TextBounds` counts spaces at the end of a line (`"a   "` is 45 wide
  at Legacy 24, 18 for the `a`).

### Studio 0.751 comparison

The column at 2 is the `gui/text` conformance case.
The column at 1 is the BE-512 client capture, its density inferred, and the
0.743 widths are the ones the case held before.

| Text | Studio 0.743 | 0.751 at 1 | 0.751 at 2 |
| --- | ---: | ---: | ---: |
| Source Sans 24 Hello, world! | 107 | 106 | 104 |
| Legacy 48 Hello, world! | 359 | 349 | 347 |
| Legacy 13 Hello | 41 x 19 | 40 x 19 | 40 x 20 |
| Source Sans 100 ten H glyphs | 520 | 524 | 522 |
| Legacy 24 a with three spaces | 45 | 45 | 44 |
| Legacy 24 A with trailing newline | 22 | 21 | 21 |
| Legacy 24 A, newline, B | 22 | 22 | 22 |
| Legacy Hi scaled to 50 and 100 | 43, 85 | 42, 83 | 42, 83 |
| Mixed rich sizes | 58 | 57 | 57 |
| Rich escapes | 104 | 103 | 102 |

Seventeen more client sets of 2026-12-21 (harness `out/relay-coverage/text-display-20261222`) were replayed at densities from 1 to 3.
Inference: they were captured at 2, where 0 to 5 rows of a set differ against 2 to 200 at 1.
Their traces print the 797 by 661 viewport or nothing, and none records a density.

Remaining differences are one pixel, on rows whose sum lands near a half
pixel or carries kerning: 16 of 848 distinct single-line widths.
Inference: Studio rounds kerning down to 1/64 pixel.
For Arimo (Arial and Legacy) the same set shows an em below the exact one, by up to 0.028 pixel: each line height has one em that gives the advances of `H`, `i`, `a` and `m`, but no rule found gives it.
It is not linear in the line height, not a whole number of 1/64 pixels, and not the sum of unrounded advances.
Glasswake in Gotham Bold 20 is one: Studio's client gave 93 and its server 95, and Rook gives 94 at a density of 2 and 96 at 1 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `text_bounds`).
`GetFamilyInfoAsync` with an unknown family raises `Temp read failed.` (measured in the same probe).
Studio's server gave both 58 and 70 for eight H glyphs at Arial 13.25 in
repeated runs; Rook gives 70, the width `GetTextBoundsAsync` returned.
Bold, italic and other families were not compared in 0.751, apart from
Gotham Bold.

## Lines

- A newline starts a line, also at the end (`"A\n"` is two lines tall);
  empty text is one line tall and 0 wide.
- **`LineHeight`**: n lines of height h are h + (n − 1) × h ×
  `LineHeight` tall (`A\nB` at Legacy 24 and 1.5: 90).
- **`TextWrapped`** breaks lines before a word that would pass the
  width.
  A word wider than the label splits between letters.
  Does that split alone make `TextFits` false?
  In two Studio 0.751.0.7511598
  Play runs on 2026-12-21, eight H characters at SourceSans 24 in a
  101-pixel-wide label fit at height 48 and clipped at 47 on both sides.
  The client reported 89 by 48 and the server 91 by 48 at the boundary.
  The Creator Hub TextLabel.TextFits declaration and the paired
  `night1/fits-live` probes informed this check.
  The probes used
  `TextScaled = false`.
  Check scaled text separately.
  Only the lines that fit the object's height
  count: a word split over seven lines in a label five lines tall reports
  five lines' bounds.
  Without wrapping, text runs past the object and
  `TextFits` is false when it's too wide, but not when it's too tall
  (21-pixel text in a 120 × 10 button fits; checked in Studio 0.744).
- Inference: alignment puts lines on whole pixels, and spaces where a
  line wrapped don't count to its width.

## TextScaled

The text gets the biggest whole-pixel line height up to 100 at which it,
wrapped to the object's width, fits without splitting a word: "Hi" in a
200 × 50 Legacy label is 50 tall, in 600 × 400 it stops at 100 (Legacy's
`TextSize` would then be 66.7).
It wraps whether or not `TextWrapped` is
on ("Hello, world!" in a 100 × 200 Legacy label is two 42-pixel lines in
0.751).

A UITextSizeConstraint child holds the scaled `TextSize` between its
`MinTextSize` and `MaxTextSize` (Confirmed: creator-docs
UITextSizeConstraint), the least even when the text then doesn't fit.
Roblox's top bar menu caps its scaled labels this way.

## AutomaticSize

A text object grows to its `TextBounds` inside its padding, along with
its children: "Hello, world!" at Source Sans 24 with `AutomaticSize` XY
and no size is 104 × 24 in the 2026-12-21 client capture.
Wrapped text growing on Y wraps at the object's
width (150 wide, five Legacy lines: 150 × 180).
Inference: growing on X
lays text out unwrapped.

## RichText

The tags of creator-docs' rich text page: `b`, `i`, `u`, `s`, `font`
(`color` as `#RRGGBB` or `rgb()`, `size`, `face`, `family`, `weight`,
`transparency`), `stroke`, `mark`, `br`, `uppercase`/`uc`,
`smallcaps`/`sc`, comments, and the escapes `&lt;` `&gt;` `&quot;`
`&apos;` `&amp;`.
Measured: `<b>` widens the run, `<font size>` makes
its line as tall as its biggest text (`A<font size="40">B</font>` at
Legacy 24: 57 × 60 in 0.751), escapes measure as their character, and with
`RichText` off the tags measure as text. `ContentText` is the text
without its markup.
Inference: markup that doesn't parse shows as it is;
small caps are drawn as capitals (Approximation).

## Drawing

- **SDF or bitmap**: Studio's flags (`StudioAppSettings.json`, 0.743)
  turn signed distance field fonts on (`FFlagUseSDFForFonts3`,
  `DFFlagEnableSDFFontUsage2`, `DFFlagSDFTextSurfaceGui`) with
  `DFIntSDFBitmapFallbackThreshold` 34, `DFIntSDFSpread` 25, two field
  sizes (`DFFlagTwoSDFBuckets`) and a deny list of RobotoMono at weight
  100; its UI pixel shader has a bitmap mode and a distance field mode
  ([world GUI](world.md#drawing)).
  Inference: screen text 34 pixels or
  bigger is drawn from distance fields, smaller from bitmaps.
  Rook does
  so, by the size drawn on the display (UIScales count, and so does a
  display with more pixels to each GUI pixel, `Gui::set_density`);
  world GUI text always uses fields.
  Not yet: the deny list.
- Bitmap glyphs are drawn from their outlines (unhinted) into an 8-bit
  atlas at their size on the display, on whole display pixels unless
  the object is turned;
  field glyphs are stretched from one field per glyph.
  Either is drawn
  over the object's background and clipped with it, in `TextColor3` at
  `TextTransparency`.
- `TextStrokeTransparency` below 1 outlines each glyph a pixel wide in
  `TextStrokeColor3`, fading with the text: one layer at that
  transparency, its edge soft over about a pixel each side, so it's no
  darker where letters' outlines overlap (measured on the names over
  heads, which outline this way; Rook grows the glyph's distance field,
  so the outline is drawn as a field at any text size); underlines and strikethroughs are a
  sixteenth of the line thick, at least a pixel.
- Inference: an empty TextBox shows `PlaceholderText` in
  `PlaceholderColor3`.

## Hint and Message

`screen_capture` and `CaptureService` both leave these out, and the
engine draws them itself (nothing in CoreGui holds their text); they are
measured from captures of the Studio window in Play mode
(`PrintWindow`).
A Hint is an opaque black bar 20 pixels tall across the
top of the window, ignoring the GUI inset; an empty Hint still shows its
bar.
A Message in Workspace or the local player covers the window in
gray 128 at half transparency; one with no text shows nothing, not even
its gray.
Both write their text in white Arial 18 on one line centered
on the bar or window, never wrapped: a long line runs off both sides,
and a Hint's descenders reach below its bar uncut.
A Message's text has
a 1-pixel black outline; a Hint's has none.
They overlap by when they
were made, the newest on top, and every ScreenGui draws over them, the
top bar's buttons and a ScreenGui at DisplayOrder -1000 alike.

## Not yet

`TextTruncate`, `TextDirection`, `OpenTypeFeatures`, localization, and
fonts' own fallbacks for characters a face lacks (emoji, CJK).
