# The sky over the day

Checked against Studio 0.745 on 2026-11-05.

How Studio darkens and tints the sky at dawn and dusk, and how that
reaches what the sky lights and what reflects it. Measured in
`version-fee454b8e2094ba9`.

## The tint

From 6:30 to 17:30 the skybox draws the same at every time (the default sky still differs from its images, [below](#the-default-sky)).
Before and after, it is multiplied by a tint that goes by `ClockTime` alone: captures at
`GeographicLatitude` 0 and 60 (a different sun height at each time) came
out the same, and a capture 1 s and 6 s after a change were identical, so
it doesn't fade in. The tint is about the same overhead, 30 degrees up and
at the horizon (within 0.05), so one color per time describes it.

Shares of the noon sky, per channel, read as light units (each pixel
through the inverse of the default tone curve, [tone
mapping](tone-mapping.md)), averaged over the three heights, on the
default sky:

| ClockTime | Tint (R, G, B) |
|---|---|
| 6.0 and before | 0 (the night sky) |
| 6.1 | 0.14, 0.11, 0.09 |
| 6.2 | 0.28, 0.24, 0.22 |
| 6.29 | 0.45, 0.41, 0.39 |
| 6.38 | 0.65, 0.63, 0.61 |
| 6.44 | 0.82, 0.80, 0.78 |
| 6.5 to 17.5 | 1 (byte-identical to noon) |
| 17.62 | 0.72, 0.66, 0.60 |
| 17.71 | 0.55, 0.45, 0.37 |
| 17.8 | 0.40, 0.29, 0.21 |
| 17.9 | 0.25, 0.15, 0.08 |
| 18.0 | 0.14, 0.06, 0.01 |
| 18.3 and after | 0 (the night sky) |

Dawn stays gray; dusk turns orange as it darkens. After about 18.3 and
before about 6.0 the clouds are gone and only a dark night gradient shows,
with a purple glow along the horizon and stars.

Read as squared pixels instead, the zenith and the horizon seemed to take
different shares; that was the tone curve's toe, not the tint.

## The default sky

The default sky without an Atmosphere does not draw as its images.
By day each drawn pixel's sRGB value squared is a line of the image's squared value, per channel, whose slope and offset change with the height of the view direction.
Studio's sky shader (`AdvSkyFS` in `shaders_glsl3.pack`) has that form: it blends a horizon color with the squared skybox by a factor of the direction's height, tints the skybox by a color that also goes by height, and adds a glow around the sun.
The colors and constants reach it from the program, so Rook takes the slope and offset at nine heights from −0.6 to 1, linear between them, fitted to pictures of the empty sky at ClockTime 14, level and straight up (2026-12-23, Fitted).
Against Studio the sky is within 0.9 to 1.0 levels out of 255 on average at ClockTime 7, 10, 14 and 17.5, looking level (1.6 straight up, at 14 only), and 0.7 to 1.1 on the four arena cameras, where it was 6 to 10 without.
These are the measured hours.
At ClockTime 18.2 Studio draws its night sky, which Rook does not have, and the fit was 0.6 to 1.0 levels worse there than the plain images.
So Rook uses the fit from 6.5 to 17.5 and fades it out by 18.2 in the evening, and by 5.8 in the morning (Approximation: nothing was measured between these hours, or before 7).
No sun glow showed.
Rook applies it to the drawn sky when the place has no Atmosphere and no Sky images of its own (`sky_haze` in `crates/rook-scene/src/lighting/sky.rs`, which also holds the hours).
A default sky under an Atmosphere is not measured and draws as before (Approximation).
The sky's diffuse light and its reflections still come from the images.

## A place's own Sky

Studio draws a place's own skybox images as light, each texel's sRGB value squared, through the tone curve like any surface (Confirmed, 2026-12-24).
In a place with its own Sky, `Brightness` 3 and an Atmosphere of density 0.3 and no `Haze`, texels of 31, 62, 187, 229 and 243 drew 12, 44, 188, 212 and 219, where the curve gives 12, 45, 189, 213 and 220.
The same pixels came out without the Atmosphere.
Rook does the same (`own_sky` in `Lighting`); ours lands within 2 levels on the five pictures' sky.
The moon and the stars are not drawn yet.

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

`sky_tint` in `crates/rook-scene/src/lighting/sky.rs` holds the table and
interpolates linearly between the measured times (`Lighting::sky_tint`).
The renderer multiplies the drawn sky by it (`sky.wgsl`), the sky's diffuse
light and the covered gray by it (`sky_light`, `sky_covered` in
`lighting.wgsl`), and every reflection of the sky by its square
(`sky_reflection_tint`: parts through `sky_reflected`, water in
`water_surface`). It replaced a fitted guess that dimmed the sky by the
sun's height.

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

## Not done

- The night sky: the dark gradient, its purple horizon glow and the stars
  (M13 step 1). Rook draws black there.
- 18.0 to 18.3 wasn't sampled between its ends.
