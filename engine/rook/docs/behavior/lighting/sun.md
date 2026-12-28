# The sun

Checked against Studio 0.743 on 2026-10-19.

Measured after [tone mapping](tone-mapping.md) (M7 step 3), in the Baseplate under the default curve (no ColorGradingEffect).
Pairs of white and black SmoothPlastic slabs floated 400 studs up, their
faces turned 0° to 120° from the sun in the plane of the sun and the
camera (the camera 60° from the sun, so the highlight peaks at 30°),
with Ambient and OutdoorAmbient black and both environment scales 0.
Pixels were read as light units through the curve's inverse: the white
slab less the black one is the sun's diffuse light, the black slab alone
its highlight.

Studio's surface shaders (`shaders_glsl3.pack`) add the sun as
`Lamp0Color` (a color in light units) times the cosine to the sun
(times the shadow) times the albedo, which is the sRGB color squared,
plus a highlight that takes no albedo:

- **0.5 light units per `Brightness`** on a face square to the sun:
  white minus black over the cosine gave 0.49 to 0.52 at every angle at
  Brightness 0.5 and 1, and 0.50 to 0.58 at 3 (the curve's inverse is
  coarse above 1 unit). Linear in Brightness and in the cosine, as the
  shaders say.
- **The highlight** is the shaders' own distribution, not textbook GGX:
  roughness remapped to r = 0.089 + 0.911 × roughness, a = r⁴,
  F × (a + a²) / (d² × (3 L·H + 0.5) × (0.75 N·H + 0.25)) with
  d = (N·H)² (a − 1) + 1 and Schlick's F on L·H (base 0.04), times the
  sun's light and the cosine. Not scaled by `EnvironmentSpecularScale`.
  On black SmoothPlastic it gave 0.003, 0.012, 0.112, 0.022 and 0.002
  units per Brightness at 0°, 15°, 30°, 45° and 60°; roughness 0.4 fits
  every one within 0.005 (0.002, 0.012, 0.116, 0.025, 0.002). Plastic
  fits 0.65 (0.007, 0.017, 0.034, 0.019, 0.005 measured).
- **`EnvironmentSpecularScale`** scales metalness in these shaders (a
  metal at scale 0 shades as a plastic), and takes F × scale × (1 −
  metalness) of the sun's diffuse light away for the highlight.
- **Time of day** colors the light ([below](#the-light-by-the-hour)).
- **`ColorShift_Top`** tints the sun (below).

Rook (`sun_light` and `shade_pbr` in `shaders/lighting.wgsl`;
`light_at` in `rook-scene/src/lighting/sun.rs`) adds the sun and
its highlight in light units as above: `Lighting::sun_color` is
the hour's color times `Brightness` ([below](#the-light-by-the-hour)). Albedos are the sRGB
color squared (`albedo_units` in `shaders/tone.wgsl`). SmoothPlastic and
Plastic take the fitted roughness. The sky's reflection is Studio's (see
[materials](../rendering/materials.md#reflections)).

Against Studio: the same rig in white, red (196, 40, 28), gray 128, blue
(13, 105, 172) and black, at Ambient 70, OutdoorAmbient 128, Brightness
2, ClockTime 14, latitude 0, both environment scales 1, the default sky
(`rook-player --screenshot --script` on the Baseplate, from the same
camera). 40 faces, 120 channel values: before, Rook was off by 14 levels
on average (sunlit faces 10 to 28 too bright, the gray 13 too dark); now
by 3.4. Sunlit faces of white and gray land within 5, red and blue
within 5 in their bright channels. Left: the dim channels of red read 5
to 7 high (15 high in blue on the face square to the sun), and black
faces away from the highlight 5 to 10 high, from the sky's reflection.

## The light by the hour

Measured in Studio on 2026-12-24 with white and black SmoothPlastic cubes 2,000 studs up, a face square to the light, every ambient at 0, `Brightness` 1 to 20 (Confirmed by 151 pictures).

- One lamp lights the place, and **its color depends on the hour alone**.
  Latitudes 0, 42 and 50 gave the same pixels at 6:12, 6:20, 17:36, 17:40 and 0:00, and `LightingStyle` Soft gave the same as Realistic.
- Its square root runs in straight lines between these hours, as the sky's colors do.
  The square times 0.5 is the light in units per `Brightness`.

| Hour | Red | Green | Blue |
| --- | --- | --- | --- |
| 0:00 | 0.27 | 0.27 | 0.27 |
| 3:00 | 0.187 | 0.187 | 0.187 |
| 5:00 | 0.135 | 0.135 | 0.135 |
| 6:00 | 0 | 0 | 0 |
| 6:07:30 | 0.8 | 0.8 | 0 |
| 6:30 to 17:30 | 1 | 1 | 1 |
| 17:45 | 0.133 | 0.137 | 0.1 |
| 18:00 | 0.133 | 0.068 | 0.066 |
| 18:30 | 0.134 | 0.134 | 0.134 |

- **It comes from the sun until the sun is 0.3 below the horizon** (the sine of its height), and from the moon past that, with no step in brightness.
  At latitude 42 that is 19:12 to 19:15 and 4:45 to 4:48; at latitude 80 it still came from the sun at 20:00.
- **From below the horizon, the shadow map lets the ground stop it**: with Realistic a cube on a slab drew black at 18:48.
  With Soft the slab let it through and the cube was fully lit.
- **`EnvironmentDiffuseScale` keeps it from getting darker than the night sky**: each channel's square root is at least 0.48 times the scale (Fitted on 2026-12-28 at 17:36 to 6:07, and at scales 0.6 to 1 at midnight, within 0.02).
  The table above is with the scale at 0.
- The second lamp ([below](#faces-turned-away-from-the-sun)) dims and colors with it at 6:12 to 6:31 and 17:29 to 17:42.

**Rook** (`light_at` and `light_direction` in `rook-scene/src/lighting/sun.rs`) uses that table and that height.
Whether `ColorShift_Top` tints the light after sunset is not measured; Rook stops it at the horizon.

## Faces turned away from the sun

**Studio lights them with a second lamp through the light voxels.**
Its surface shaders (`DefaultUnifiedPlasticFS` in `shaders_glsl3.pack`) add
`Lamp1Color` times the sun's cosine negated, after the cosine is multiplied by
the sun's shadow, on the albedo and with no highlight.
Both lamps' colors are values the program passes in, so they were measured
from a white cube with all ambient at 0 (Studio 0.750, 2026-12-23, Inference):

- The second lamp gives 0.19 to 0.20 units per `Brightness` on a face square
  to it, 0.4 of the sun's 0.5, at `Brightness` 1 and 3, 14:00 and 17:30.
  With `LightingStyle` Realistic the face turned from the sun drew black.
- `ColorShift_Top` tints the sun alone and `ColorShift_Bottom` the second
  lamp alone, both by (s² + 0.2) / (Y(s²) + 0.2) per channel, with s the
  shift's channel and Y the 0.299, 0.587, 0.114 luma (measured with red
  shifts, within 0.2 of a factor of 2.4 and 0.05 of 0.4; checked against an
  earlier orange shift, within 0.15).

Far away the second lamp shows with Realistic too (Observed on 2026-12-28): a wall 860 studs from the camera, edge on to the sun, gained 0.08 units per `Brightness` times 1 − `EnvironmentDiffuseScale`, and one 460 studs away gained nothing.
Rook doesn't draw that.

**Rook** (`fill_light` in `rook-scene/src/lighting/sun.rs` and in
`shaders/lighting.wgsl`) gives the second lamp 0.4 of the light's color by the
hour before its own tint.

## Shadows

Checked against Studio 0.744 on 2026-10-26, in the Baseplate (LightingStyle
Soft), by `screen_capture` with `PrioritizeLightingQuality` set from a
script each way. Studio no longer has `Lighting.Technology`: a file's saved
value only decides how [opening it](opening.md) changes the place.

**`PrioritizeLightingQuality` picks how the sun shadows** (Observed):

- **On: a shadow map.** Sharp shadows: a slab's square, a post's long
  thin shadow. A 2048-stud deck 286 studs up shaded the ground out to
  about 580 studs from a camera 40 studs up, and lit it beyond: the ring.
- **Off: the light voxels.** No sharp shadow at all. Shadows are soft,
  blocky blobs from the same 1024 × 256 × 1024-stud grid of 4-stud voxels
  the local lights use ([local lights](local-lights.md#how-far-the-grid-reaches)),
  so they reach only as far as the grid. The deck 286 studs up cast
  nothing (it's above the grid); moved down to 60 it cast a soft shadow
  that leaked light at the seams between its plates. From 200 studs up,
  looking down, nothing on the ground cast anything (the grid followed
  the camera's focus up, off the floor).
- **A voxel stops as much as the parts' ground share of it** (measured in
  Studio 0.750 on 2026-12-23, `LightingStyle` Soft,
  `PrioritizeLightingQuality` off, ClockTime 14, latitude 23.5, on the
  floor under a station of thin slabs, a wall, a small figure and poles).
  The parts' thickness changes little, and poles and small limbs that
  cover little of a 4-stud square leave next to nothing.
- **A full voxel shadow keeps a little of the sun** (same setup). With
  the sun off (`Brightness` 0) the floor drew 55 everywhere, under the
  slabs and in the open; with the shadow map (`PrioritizeLightingQuality`
  on) the floor under a 64-stud slab drew 55 too. Through the voxels it
  drew 74 under slabs 64, 96, 128 and 160 studs wide alike, and 65 at
  `Brightness` 1.5 (open floor 198): the voxels never block all of it.
- **Terrain shadows the sun too** (measured in Studio 0.747 on
  2026-11-14, `PrioritizeLightingQuality` off, ClockTime 14.5, latitude
  0, looking down from 140 studs: 16 × 4 × 16 slabs of Rock one voxel
  thick, 20 studs over a white floor, each at one occupancy). Under a
  full slab the floor drew 180 to 186 (231 in the open), and stayed
  that dark down to 0.35 occupancy; below
  that it fades: 205 at 0.25, 220 at 0.15, 224 at 0.1, 228 at 0.05, and
  nothing at the least occupancy. A slab of water casts nothing.
- **Unsaved, it's off** (Observed by the user: an archive place showed
  no ring and no shadow from the deck until they turned it on). Studio's
  Baseplate template saves it on.

**Rook** (`sweep` in `shaders/voxels/light_volume.wgsl`, `voxel_sun_visibility`
in `shaders/lighting.wgsl`; Approximation, fitted): with `LightingStyle`
Realistic or `PrioritizeLightingQuality` on, three 2048² shadow map cascades
out to 600 studs, fading from 480.
[Opening a place](opening.md) settles both properties from what the file saved.
The filter is `0.15 + 0.5 * sqrt(ShadowSoftness)` studs wide, held to 1 to 5
texels of the cascade.
At `ShadowSoftness` 0.2, Studio's pictures of 2026-12-24 show the same edges as Rook's: 18 and 16 pixels across the spawn plate's shadow on the Baseplate, 13 and 17 on its far side, and 2 on a leg's shadow on the plate (Confirmed at this one setting).
With both off, no
shadow pass: the light volume also holds how much of the sun reaches
each voxel, swept a layer at a time from the top and along each row away
from the sun.
Each face of a voxel lets through what opaque `CastShadow` parts leave of
it: their share of that face times the share of their thickness along it,
4 studs at most, that the voxel holds, as [local lights](local-lights.md#shadows) do
(over the 40 points below the error fell from 0.049 to 0.035 of the sun); terrain covers every face by how full the voxel is (`SOIL_SUN`, fitted
to the terrain slabs above), and the larger of the two counts.
A voxel takes light from the voxel above it through its top and from the
two voxels towards the sun through its sides, weighted by each axis of
the sun direction to the power 1.5.
The voxel stores that light raised to the power 1.65 (`SUN_CURVE`); both
powers are fitted to Studio.
A wedge's shares follow its slope; a corner wedge counts as its box.
Outside the volume nothing blocks.
Surfaces read the result 6 studs out along their normal, like the local
lights, and even a full shadow keeps 0.03 of the sun (`SUN_SHADOWED`,
fitted: under the 64-stud slab Rook draws 10 and 19 levels above its
sunless floor at `Brightness` 1.5 and 3, as Studio does).
The voxels take the sun again when it turns more than about half a degree.
Terrain is marked into the same voxels (`lighting/local/terrain.rs`), each
voxel by how full of solid terrain it is (air and water count as empty).

Against Studio on the station's floor at ClockTime 14, 15.5, 16.33 and
17.25 (sun height 0.87, 0.61, 0.42 and 0.20; Studio 0.750, 2026-12-23),
the browser build is off by 4.1, 3.3, 2.6 and 2.4 levels RMS, and by
1.4 at 14:00 and 16.33 when only the shadow's depth is compared (shot
with shadows less shot without), and the test
`voxel_sun_shadows_match_studios_on_the_ground` holds the spots it reads
to 0.08 of the full shadow at the two highest suns, 0.12 at the third and
0.15 at the lowest, where the whole shadow is only 38 levels and Rook's is darker
than Studio's just past low casters.
Rotated parts, corner wedges and shadows on walls are not compared.

The deck 286 studs up casts nothing in either.

Left: Studio loses thin casters and fades low ones with distance, widens a
shadow's edge with the caster's height and keeps a faint shadow near 590
studs; Rook does none of these.
Rook's sunless
floor is 2 levels brighter than Studio's (57 against 55), so its full
voxel shadow is too (76 against 74).
