# The sky over the day

Checked against Studio 0.751 on 2026-12-24.

How Studio darkens and tints the sky over the day, its moon and its stars, and how that reaches what the sky lights and what reflects it.
What the sky reaches was measured in `version-fee454b8e2094ba9` (Studio 0.745, 2026-11-05).

## The tint

Studio multiplies the skybox by a tint of two colors, one low and one high (Confirmed).
With six black images the sky is black at every hour, and with six white ones it is the tint itself.
The default sky keeps the same share of its noon look as the white one, within 0.01.

- The tint goes by `ClockTime` alone: captures at `GeographicLatitude` 0 and 60 came out the same.
- At a view direction of height `y` it is `mix(low, high, clamp(0.966 y + 0.304))`, in light units (Fitted, within 0.013 of the frame's value over twelve hours).
- The square root of each color is linear between the hours below (Fitted to 62 hours, within 0.02).

| ClockTime | Low (square root, R G B) | High (square root, R G B) |
|---|---|---|
| 0 | 0.095 | 0.195 |
| 3 | 0.2 | 0.126 |
| 4 | 0.21, 0.214, 0.28 | 0.1, 0.1, 0.095 |
| 5 | 0.336, 0.27, 0.293 | 0.17, 0.173, 0.202 |
| 5.5 | 0.4, 0.3, 0.295 | 0.302, 0.253, 0.11 |
| 6 | 0.3, 0.2, 0.298 | 0.298, 0.249, 0.105 |
| 6.5 to 17.5 | 1 | 1 |
| 18 | 0.4, 0.3, 0.202 | 0.498, 0.298, 0.152 |
| 18.333 | 0.298, 0.2, 0.298 | 0.1, 0.105, 0.1 |
| 20 | 0.298, 0.2, 0.298 | 0.13 |
| 21 | 0.2 | between 20 and 24 |

Those are the colors with `EnvironmentDiffuseScale` at 1.
At 0 the sky is black from 21:00 to 3:00, and in the dusk and the dawn its high color loses about 0.1 (Fitted to 16 hours on 2026-12-28).
Between them the square root goes linearly with the scale (measured at 0.25, 0.5, 0.6, 0.75 and 0.9 at midnight, and 0.5 at 18:00).
By day the scale changes nothing in the drawn sky.

## The moon

- It is drawn at `GetMoonDirection()`, at every hour, over the sky and under the world (Observed).
- Studio adds `factor × texel` to the frame, texel as stored, whatever is behind (Confirmed over a black, a white and the default sky).
- The texture covers a square `MoonAngularSize` degrees across, 11 by default, mirrored left to right (Confirmed).
- The factor by hour, linear between (Fitted): 0.445 at 0, 0.481 at 3, 0.46 at 5, 0.42 from 5.5 to 6, 0.05 from 6.5 to 17.5, 0.494 at 18.333.

## The stars

- `Sky.StarCount` stars, 3000 without a Sky, lie evenly over the whole sphere, below the horizon too (Observed).
- Their places are drawn at random each time Studio opens a place, and hold still in the world after that (Observed).
- Each is a square of 2 by 2 pixels on a display of density 2 and one pixel at density 1, where Rook draws 2 by 2 on both, near white, laid over the sky by its opacity (Observed; blending over is an Inference from how much less they add to a bright sky).
- Half of them have an opacity under 0.18 and the brightest 0.45 (Fitted).
- They are at full strength from about 18.8 to 5.2, at 0.37 of it from 17.65 to 6.35, at about 0.25 until 16.5 and from 7.5, and gone between (Fitted; the last two hours are between two captures an hour apart).

Rook scatters its stars by a fixed hash, so they are the same every time.
`CelestialBodiesShown` false hides the sun, the moon and the stars.
How an Atmosphere changes the moon and the stars is not measured, and Rook draws them the same under one.

Against Studio, the night sky with its moon and stars is within 2 levels of 255 on average on eight views at ClockTime 17, 17.667, 18.3, 19, 0 and 5.7.

## The default sky

Under the Default curve the default sky does not draw as its images.
By day each drawn pixel's sRGB value squared is a line of the image's squared value, per channel, whose slope and offset change with the height of the view direction.
Studio's sky shader (`AdvSkyFS` in `shaders_glsl3.pack`) has that form: it blends a horizon color with the squared skybox by a factor of the direction's height, tints the skybox by a color that also goes by height, and adds a glow around the sun.
The colors and constants reach it from the program, so Rook takes the slope and offset at nine heights from −0.6 to 1, linear between them, fitted to pictures of the empty sky at ClockTime 14, level and straight up (2026-12-23, Fitted).
Against Studio the sky is within 0.9 to 1.0 levels out of 255 on average at ClockTime 7, 10, 14 and 17.5, looking level (1.6 straight up, at 14 only), and 0.7 to 1.1 on the four arena cameras, where it was 6 to 10 without.
Without a tone curve (Retro) the drawn pixel is the image itself, times 1.0065, 1.0422 and 1.0282 in light units towards the low end of the tint's height ramp and 0.9868, 1.002 and 1.0275 towards the high end (Fitted on 2026-12-28 to ten Studio pictures at ClockTime 14.5, within a level).
So the slopes and offsets above stand for what Studio's curve and the color matrix after it do to that light, and Rook uses them only under the Default curve.
The same look times the tint is the default sky at every other hour, so Rook applies it all day.
No sun glow showed.
Rook applies it to the drawn sky when the place has no Sky images of its own (`has_plain_default_sky` in `crates/rook-scene/src/lighting/sky.rs`).
An Atmosphere with `Haze` 0 does not change the drawn sky: at `Density` 0.4, 0.6, 0.8 and 1 it is within 1 level of the sky without one (Observed, Studio 0.751.0.7511605, 2026-12-27, Retro curve, ClockTime 14.5).
With `Haze` above 0, Rook lays the haze over the same sky (Inference).
The sky's diffuse light and its reflections still come from the images.

## A place's own Sky

Studio draws a place's own skybox images as light, each texel's sRGB value squared, through the tone curve like any surface (Confirmed, 2026-12-24).
In a place with its own Sky, `Brightness` 3 and an Atmosphere of density 0.3 and no `Haze`, texels of 31, 62, 187, 229 and 243 drew 12, 44, 188, 212 and 219, where the curve gives 12, 45, 189, 213 and 220.
The same pixels came out without the Atmosphere.
Rook does the same (`own_sky` in `Lighting`); ours lands within 2 levels on the five pictures' sky.

## The sun disc

Measured in Studio on 2026-12-24, camera towards the sun, `SunAngularSize` 11 and no Sky.

- Studio adds `factor × texel × alpha` to the frame (which holds `sqrt(light / 4)`), texel as stored (Confirmed: the added value follows the texture's alpha across the whole soft edge).
- The factor is 0.395 without an Atmosphere and 0.38 without a Sky, and about 2.75 with an Atmosphere, where the middle saturates to white and the disc looks wider (Inference: the engine sets the color; `AdvSun` in `shaders_glsl3.pack` only multiplies by it).
- The texture covers a square `SunAngularSize` degrees across, seen from the camera (Confirmed by the profile at 11 and at the default 21).
- A place with no Sky draws `rbxasset://sky/sun.jpg` at 21.

Rook draws it so while the sun is up, unless `CelestialBodiesShown` is false, with 0.395 also without a Sky.
An Atmosphere's `Density` and `Haze` don't change the factor in Rook (not measured).

## What it reaches

- **The sky's diffuse light** (`EnvironmentDiffuseScale`) takes the tint
  once: a white SmoothPlastic part lit only by it (Brightness 0, Ambient
  and OutdoorAmbient black) kept (0.49, 0.43, 0.35) of its noon light at
  6.29.
- **Reflections of the sky** take it twice. Black opaque water lit by
  nothing but its reflection kept 0.41 at 6.38 and 0.17 to 0.20 at 6.29,
  the square of the sky's 0.65 and 0.43 there; a Reflectance 1
  SmoothPlastic part kept (0.18, 0.11, 0.06) at 6.29. Studio's water and
  surface shaders (`shaders_glsl3.pack`) multiply the reflection cube's
  sky by `mix(SkyGradientBottom, SkyGradientTop, clamp(R.y × 1.588))`;
  the cube itself holds the sky as drawn, so the tint comes in once with
  it and once with the gradient.
- **The water's reflection** is also scaled by the light grid's sky
  visibility at the surface, with a tenth of the local lights' light added
  (the same shaders).
- `Brightness` doesn't change the sky or its reflection: at noon, black
  opaque water reflects the sky as strongly at Brightness 0 as at 3. Water
  that is see-through looks darker at Brightness 0 only because the unlit
  ground under it shows through.

## How Rook does it

`sky_tint` in `crates/rook-scene/src/lighting/sky.rs` holds the table (`Lighting::sky_tint`).
The renderer multiplies the drawn sky by it at the view direction's height (`sky_gradient` in `common.wgsl`), the sky's diffuse light by it at the normal's height, the covered gray by it at the horizon, and every reflection of the sky by its square at the reflected direction's height.
A white part lit by nothing but the sky at ClockTime 18, 19 and 0 is within 3 levels of Studio on both visible faces.

The drawn sky also takes `ExposureCompensation` in light units, as Studio's
shaders scale everything; scaling it before the light units made bright
sky channels jump past the curve's top, a saturated blue at exposure 0.5.
The water's sky is in light units as the reflection cube holds it (the
image's sRGB color squared), not through the curve's inverse.

Against Studio at 6.29, exposure 0.5, Brightness 0 (a pool beside a
wall): the sky lands within 9 levels at the horizon, and overhead within
4 in red and green but 22 too blue. The water was brighter than Studio's
(11, 26, 35 against 7, 12, 16) until see-through water let through what
Studio's does and only its nearest surface drew ([water](../terrain/water.md),
2026-11-05): black see-through water seen low over black ground now
lands within 2 levels far off and 10 to 30% above Studio's light near the
camera.

## A sky that won't load

Measured in Studio 0.745 on 2026-11-06, Baseplate, ClockTime 14. A Sky with
five good night images and `SkyboxFt` set to an id that isn't an image
(`rbxassetid://1`) drew the default sky on every side, including the sides
with good images. Setting that one image to a good id drew the Sky's night
images on every side, so a Sky is all or nothing. Rook draws the default
sky without a Sky, until all six of a Sky's images are there, and when one
won't load. Its own plain sky is left for having no default sky at all: no
Roblox packages or install.

A Sky with an empty image is not settled: one captured after the images had
loaded before showed no hole, which may be Studio's cache. Rook treats it as
an image that won't load (Inference). Studio's sky while images load isn't
measured; that it's the default sky follows from the failed case (Inference).
