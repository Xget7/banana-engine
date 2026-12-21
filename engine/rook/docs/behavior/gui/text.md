# GUI text

Checked against Studio 0.743 on 2026-10-21 and 0.751.0.7511598 on 2026-12-20.

[M8](../../roadmap/m8-gui.md) step 2.
TextLabel is in 550 archive files, TextButton in 456;
Hint in 145 and Message in 26.
Measured in Studio 0.743 on 2026-10-21,
mostly in edit mode on Baseplate, by reading `TextBounds` and `TextFits`
of TextLabels in a ScreenGui under StarterGui.
The historical conformance case
`gui/text` retains the 0.743 values.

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
- Rook shapes each run once with HarfRust.
  At each size, skrifa's automatic
  hinter supplies a pixel advance.
  Rook rounds the hinted advance to whole pixels
  instead of adding a scaled shaped-advance difference.
  The cache stores advances by face, glyph and
  scale.
  If hinting fails, Rook rounds the scaled shaped advance.
- Studio 0.751 distinguishes Legacy A and B at size 24.
  They share the
  same Arimo design advance.
  The hinted advances explain the observed
  21 pixels for A followed by a newline and 22 for A followed by a newline
  and B. Whole-pixel advances cannot explain the measured 524 pixels for
  ten identical H glyphs.

- `TextBounds` counts spaces at the end of a line (`"a   "` is 45 wide
  at Legacy 24, 18 for the `a`).

### December client measurements

BE-512 recorded the same 25 immediate client observations on two fresh
Studio launches.
Rook matched 15 before hinting and 19 afterward.
The Rust unit tests pin local Rook widths.
The strict differential retains
the original Studio values.
Compared with the historical 0.743 fixture,
six rows now differ.
All six moved closer to the BE-512 capture.

| Text | Studio 0.751 | Rook before | Rook after |
| --- | ---: | ---: | ---: |
| Source Sans 24 Hello, world! and automatic width | 106 | 107 | 107 |
| Legacy 48 Hello, world! | 349 | 359 | 354 |
| Legacy 13 Hello | 40 | 41 | 40 |
| Source Sans 100 ten H glyphs | 524 | 520 | 520 |
| Legacy 24 A with trailing newline | 21 | 22 | 21 |
| Legacy Hi scaled to 50 | 42 | 43 | 43 |
| Legacy Hi scaled to 100 | 83 | 85 | 84 |
| Mixed rich sizes | 57 | 58 | 57 |
| Rich escapes | 103 | 104 | 103 |

A separate client run on the same Studio build reused a visible label and
waited for RenderStepped.
Source Sans 24, Legacy 48 and ten H glyphs gave
104, 347 and 522 respectively.
Raw markup gave 293 and the wrapped fox
sentence gave 138 by 180.
Rook returned 294 and 139 by 180 respectively.
The shared widths also agreed with GetTextSize
in edit mode.
A repeat with the BE-512 label inputs returned the same
104, 347 and 522 before and after a frame.
Legacy 13 gave 40 by 20,
trailing spaces 44 by 36 and rich escapes 102 by 36.
The source of the
difference between these sessions remains unverified.
The next comparison
should hold viewport and Studio settings constant across both scenes.

Cycle 19 recorded `TextService:GetTextSize` in Studio 0.751.0.7511598:
`GLASSWAKE` in GothamBold at 20 was 113 by 20 and `G` was 13 by 20.
The hinted advances sum to 113 and 13.
Adding the shaped-advance difference had reduced W to 18.377 pixels
and the rounded line to 112.

## Lines

- A newline starts a line, also at the end (`"A\n"` is two lines tall);
  empty text is one line tall and 0 wide.
- **`LineHeight`**: n lines of height h are h + (n − 1) × h ×
  `LineHeight` tall (`A\nB` at Legacy 24 and 1.5: 90).
- **`TextWrapped`** breaks lines before a word that would pass the
  width; a word wider than the whole width is split between letters, and
  then `TextFits` is false.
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
on ("Hello, world!" in 100 × 200 is two 41-pixel lines; Rook's rounding
makes "world!" two pixels too wide there and picks 40).

A UITextSizeConstraint child holds the scaled `TextSize` between its
`MinTextSize` and `MaxTextSize` (Confirmed: creator-docs
UITextSizeConstraint), the least even when the text then doesn't fit.
Roblox's top bar menu caps its scaled labels this way.

## AutomaticSize

A text object grows to its `TextBounds` inside its padding, along with
its children: "Hello, world!" at Source Sans 24 with `AutomaticSize` XY
and no size is 107 × 24.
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
Legacy 24: 58 × 60), escapes measure as their character, and with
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
