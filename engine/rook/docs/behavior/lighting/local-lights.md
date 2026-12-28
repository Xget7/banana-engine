# Local lights

Checked against Studio 0.742 on 2026-10-18.

PointLight, SpotLight and SurfaceLight (M7 step 1). Measured in a fresh Studio on a test place saved
without `Lighting.Technology`, as archive places are (old files don't save
it; newer ones mostly save Voxel). Scripts can't read `Technology`, so
the measurements stand for "what an archive place gets".

## How Studio draws them

**Voxels in a place without `Technology`** (Confirmed: Studio's shaders and
screenshots; `LightingStyle = Realistic` is [per pixel](#realistic-lamps-per-pixel)). Studio's D3D11 shaders have two paths for local lights: a
forward path (froxel light lists, `LightRenderGPU`, a smooth
`110 / (d² + 110)` falloff with a smoothstep to the range) for lights near
the camera, and a voxel light grid (`LightMapTexture`, 4-stud voxels filled
on the CPU) for the rest. In a place without `Technology`, every light
came from the grid, even with the camera 6 studs away: pools are blocky,
reach past `Range`, and don't depend on which way a surface faces.

Studio's surface shaders read the grid at **the point 6 studs out along
the surface's normal** (`(position + normal × 6) × LightConfig`, in every
part and terrain vertex shader), trilinearly between voxel centers, and
add it to Ambient before the tone curve. There is no N·L: a wall lit from
behind is lit if the voxels in front of it are.

**What one light writes into a voxel** (measured on a white SmoothPlastic
floor, top-down, reading floor points whose sample lands exactly on a
voxel center; voxels are centered at 4k + 2):

| Range | Value at the light | Reaches 0 at | Loses per stud |
|---|---|---|---|
| 8 | 0.854 × Brightness | 12 studs | 0.071 |
| 16 | Brightness (flat out to about 6 studs) | 18.3 | 0.085 |
| 32 | Brightness (flat out to about 20) | 31 | 0.095 |
| 60 | Brightness (flat out to about 42) | 53.4 | 0.08 |

Rook's fit: `Brightness × Color² × clamp((0.8 × Range + 5.5 − d) × s, 0, 1)`
with `s = 1 / (12 + max(0, 16 − Range) / 4)`, d from the light to the voxel
center (Inference that d is 3D: a light 4 studs above the sample plane
matched within the measurement noise).

- **Brightness is linear** (measured: Brightness 1 is 3.9 to 4.5 times
  Brightness 0.25 at every distance, in light units) and isn't capped at
  1: Brightness 4 draws 253 where 1 draws 224.
- **Color is squared**, as Ambient is: Color (0.5, 0.5, 1) at Brightness 1
  drew (136, 136, 224); 0.5² of the blue channel's light is 136.
- **The tone curve** (measured with Ambient alone, light units = Ambient
  squared): Ambient 32, 64, 96, 128, 160, 192, 255 gray drew 14, 47, 91,
  134, 166, 193, 224 on white; brighter lights reach 248 at 2.24 units and
  253 at 3.5. Rook applies this curve to the local lights' sum on top of
  Ambient (`studio_light` in `shaders/tone.wgsl`), so a dark scene
  draws Studio's pixels. Every light now goes through it, once, at the
  end of the frame ([tone mapping](tone-mapping.md)).

**SpotLight** (Range 32, Angle 60, Brightness 0.25, from an 8-stud part
facing +Z): it shines from the part's center, not its face. Unlike a
point light it is dim near its origin and brightens along its axis (0.10
of Brightness 4 studs out, 0.77 at 20), then falls off as a point light
does; nothing behind it. Its edge is soft and follows distance off the
axis more than angle: 4 studs off the axis it keeps 0.73 to 0.85 at any
distance from 12 to 24 studs. Rook's fit (Approximation): the point
falloff × `clamp((d − 2) / (0.7 × Range))` × `clamp(1 − off / (along ×
tan(Angle / 2) + 4))`.

**SurfaceLight** (Range 16, Angle 90, Brightness 0.25, from the bottom of
an 8 × 1 × 8 part 5.5 studs above the sample plane): Rook's fit
(Approximation) treats it as a light at the face's center whose cone fades
by the cosine out to 45° past half its Angle. Studio's forward path
measures from the nearest point of the face (`axisU`/`axisV` in
`LightRenderGPU`), but in the voxel grid that fitted worse than the
center.

## Realistic lamps, per pixel

Measured against Studio on 2026-12-24 on a house with a pendant PointLight (Brightness 0.7, Range 18) and two porch lanterns (Brightness 0.6, Range 9), all with `Shadows` off, four views in Soft and in Realistic.

A place is Realistic when its `LightingStyle` is Realistic, which [opening it](opening.md) settles from what the file saved.
In such a place every light with `Shadows` off leaves the voxels and is lit in the surface shader, and so are the nearest lights with `Shadows` on (below).
Soft keeps the voxel grid, and its pictures are the same to the pixel as before this path existed.

What Studio's Realistic pictures show and Soft's don't (Observed):

- A highlight of each lamp on the floor boards, ceiling, beams and porch ceiling.
- Faces turned away from a lamp are much darker: the far side of a figure, chair backs, beam sides.
- Dark lines at the joints between floor boards.
The boards there are separate parts 0.03 studs apart, and the lines are the side faces in the gaps, which face away from the lamp.
No separate term draws them.

The GLSL shader pack (`shaders_glsl3.pack`) has no per-pixel local light: its part shaders read only the voxel grid.
The D3D11 path's `110 / (d² + 110)` falloff, described above, did not match these pictures.
Rook's model is therefore **fitted** to the pictures, in `lamps_at` (`shaders/lighting.wgsl`):

- Light = Color² × Brightness × max(N·L, 0) × (1 − smoothstep(0.7, 1, d / Range)), added to the diffuse light with a scale of 1.
The falloff, its 0.7 start and the scale are fitted.
- The highlight is the sun's, from Studio's sun formula in that shader pack, times the light above (Inference for lamps).
- The diffuse light keeps the same share as under the sun, what the metal and the Fresnel reflection don't take (Inference for lamps).
- A SpotLight is a PointLight of the same Brightness times c², where c = (cos θ − cos(Angle / 2)) / (1 − cos(Angle / 2)) and θ is the angle off its axis.
Measured on 2026-12-28 on a bare floor without a tone curve at Angle 45, 90, 135 and 180: within a level of 255 from the axis to the edge.
- A SurfaceLight has the same c², measured from the nearest point of its face for its distance, its angle to the surface and θ.
Measured at the same four angles on a 1-stud face and at Angle 90 on an 8 by 4 face.
The face itself is lit as on its axis.

The two curves these replace were fitted on 2026-12-24 through the default tone curve and drew 1.55 and 3 times too much light on the axis.

With no lamps in the place, the fit's mean error over the four views was 31 levels of 255, and with the model above 3.6 offline.

Not confirmed by any Studio picture (Inference):

- A SpotLight whose part is bigger than a stud: both pictures' lamps are 1-stud invisible parts.
- A SurfaceLight on a part that isn't a box: the face is taken as a rectangle of the part's size.

The sixteen pictures of one lamp in a dark room (2026-12-24, Studio 0.751, both environment scales 0), against the model above:

- On the wall, which a PointLight meets nearly head on, its falloff matches within 0.05 of the light.
On the floor past 0.85 of Range, which it grazes, Studio draws up to 0.1 more, on SmoothPlastic, Metal and WoodPlanks alike (not explained).
- Within about 10 studs of a PointLight, Studio's SmoothPlastic floor draws much more light than Rook's, the same from both cameras, and its Metal and WoodPlanks floors don't (not explained).
- A stronger or sharper highlight brought some pixels closer and the whole views further, so the highlight is unchanged for every material.

Not done:

- A pixel reads at most 64 lights from its cell's bucket.

Under the porch roof, what differed between the two pictures were the lamps: with this model the porch floor, ceiling and step match (Observed).

## Realistic lamps with Shadows

Studio's Realistic picture of a PointLight with `Shadows` beside a post draws a shadow with a hard edge, on the floor and up the wall (Observed, `point-shadows`, 2026-12-24).
Rook lights such a lamp per pixel as above and shadows it with a map: six square faces of 256 texels around the lamp, each pixel a filter 5 texels wide.
With it, the mean error on the two views of that scene fell from 50.2 to 4.7 and from 32.5 to 2.0 levels of 255.

Studio's shader pack says nothing about these maps, so the number of maps and their size are not Studio's.
Studio lights and shadows every lamp in view per pixel in a town of 21 shadowed lamps, near and far, with soft shadow edges (Observed, 2026-12-24, three views).
With 8 maps the far lamps there had no highlight and lit through walls; with 32 maps and the filter, the mean error on the three views fell from 9, 12 and 11 levels of 255 to 7, 10 and 7.
A filter 3 texels wide still showed steps on those edges, 5 does not.
The following are Rook's own choices:

- At most 32 lamps have a map, those nearest the camera first.
A lamp that holds a map counts as a tenth nearer, so that two lamps at nearly one distance don't trade it back and forth.
- A lamp past the 32 is lit by the voxels, as in Soft: a soft shadow and no highlight.
A lamp that gains or loses its map changes over 0.25 seconds, its light moving between the voxels and the pixels.
A place shows its first frame with the maps already in.
- A map's face is drawn again when the lamp moves, turns or changes shape, or when a caster the face sees moves, appears or goes.
A mesh that arrives draws every face again.
- Casters are the parts in Workspace that cast shadows and are not transparent at all.
Terrain casts none, as Studio's voxel shadows of these lamps have none (measured below, in the voxels).
- A face turned away from the lamp casts nothing, so a lamp inside its part still shines, as measured below for the voxels.
A lamp inside a `DoubleSided` mesh is shut in.
- The samples are taken 1.5 texels off the surface along its normal, and the pass slopes its depth as the sun's does.

The maps take about 50 MB of GPU memory, and only while a Realistic place has a lamp with `Shadows`.

Not confirmed by any Studio picture (Inference): a shadowed SpotLight or SurfaceLight, a SurfaceLight's shadow cast from its face's center, and a caster that is partly transparent.

## Shadows

Measured in Studio 0.742 on 2026-10-18, by the Method below (a fresh
Studio, no `Technology`), with a Range 60, Brightness 0.25 PointLight at
(2, 6, 2), seen from 120 studs up.

- **`Shadows` off, light goes through parts** (Observed): behind a
  4 × 30 × 80 wall 12 studs from a Range 32 light, the floor drew 143
  with `Shadows` off and 2 with it on.
- **Parts that don't cast shadows don't block** (Observed): a post with
  `CastShadow` off casts nothing. `Lighting.GlobalShadows` makes no
  difference.
- **A one-voxel post leaves about half** (measured, in light units over
  the unshadowed floor): behind a 4 × 10 × 4 post 12 studs from the
  light, the darkest strip keeps 0.54 at 20 studs out and 0.6 further;
  with the post on the light's other side, 0.6. The shadow is soft, about
  three voxels wide, and grows no wider with distance.
- **It leans one way** (Observed): with the post at +X of the light the
  shadow spreads far to −Z (0.68 to 0.76 at 20 to 30 studs off the
  axis) and hardly to +Z; with it at −X it is narrow on both sides. A
  light inside a 12 × 4 × 12 part lights three quarters of its pool fully
  and the fourth (−X, −Z) at about half.
- **A light inside its own part still shines** (Observed): in a 3-stud
  opaque part, all of its pool; in a 12 × 4 × 12 one, as above.
- **Terrain doesn't block them** (measured in Studio 0.747 on
  2026-11-14): behind a one-voxel Rock wall 16 studs tall, full, half or
  0.3 full, a Range 20 light with `Shadows` 4 studs from it lights the
  floor 12 studs past the wall as it lights the same spot on its own
  side (223 to 225 against 226 to 227); a part wall in its place leaves
  5.

Roblox's patent on its voxel lighting (US9245376) carries light from
cell to cell away from the light, each cell
taking its upstream face neighbors weighted by the light's direction,
less the cell's occupancy. That explains the softness and the lean (an
off-center start), but fitting it to the two posts left 0.13 of error
on one of them, so Rook doesn't use it.

**What a voxel stops** (measured in Studio 0.751 on 2026-12-24, `LightingStyle` Soft, a Range 24, Brightness 1 PointLight 6 studs over a floor, walls 10 studs tall and 60 long with their middle 8 to 11.5 studs away, posts as tall at 8 studs; the light at 16 to 20 studs with the part over without it):

| Part | Studio | Rook |
| --- | --- | --- |
| Wall 0.25, 0.5 or 1 stud thick, inside one voxel | 0.16 | 0.34 to 0.29 |
| Wall 1 stud thick, half in each of two voxels | 0.50 | 0.49 |
| Wall 4 studs thick, half in each of two voxels | 0.35 | 0.41 |
| Post 4 × 4, on the corner of four voxels | 0.82 | 0.71 |
| Post 2 × 2, there | 0.93 | 0.86 |
| Post 1 × 1, there | 0.97 | 0.94 |
| Post 0.6 × 2 × 0.6 under a lamp at 2.5 studs | 1 | 1 |

- **A wall's thickness hardly counts, its place among the voxels does** (Observed): 0.25 and 4 studs inside one voxel stop the same, and one that two voxels share lets half through.
- **What stands in the lamp's own voxel stops nothing** (Observed): the low post darkens no floor.

**Rook's fit** (Approximation): each voxel stops, on each axis, the share of its face that the part covers times the share of the part's thickness it holds (of 4 studs at most).
The sun's shadow uses the same shares ([sun](sun.md#shadows)).
For each light with `Shadows`, each voxel it reaches casts nine rays to it, from the voxel and from the voxels around it across the ray, weighted 1-2-1 each way.
A ray loses what each voxel it enters stops, the light's own voxel and part aside, and the voxel keeps the square root of what is left.
What blocks is what blocks the sky's light ([materials](../rendering/materials.md#the-skys-diffuse-light)): opaque parts casting shadows, balls and meshes as boxes; terrain isn't among them, as in Studio.
Over six scenes with one part each, the mean error against Studio is 6 to 7 levels of 255, where taking each voxel for solid or empty gave 11 to 39.
The lean isn't reproduced, and Studio darkens the floor in front of a wall by a quarter within a voxel of it, which Rook doesn't.

## Rook against Studio

The same scenes as `rook-player --screenshot` rbxlx copies, same camera
(top-down at 60 studs, 55° field of view, 1310 × 784), floor profiles at
2-stud steps, largest difference in 0–255:

| Scene | Largest difference |
|---|---|
| PointLight Range 8, Brightness 0.25 | 2 |
| Range 16, Brightness 0.25 | 6 (Studio's plateau is 128, Rook's 134) |
| Range 32, Brightness 0.25 | 9 |
| Range 16, Brightness 4 | 13 (at the pool's edge) |
| Color (0.5, 0.5, 1) | 2 |
| SpotLight along its axis | 5 |
| SpotLight across, 8 to 24 studs out | 8 to 13 |
| SurfaceLight | 17 (its dim edge reaches 2 studs too far) |

## How Rook does it

`rook-player`'s scene keeps every PointLight, SpotLight and SurfaceLight
under a part or an Attachment in Workspace (`crates/rook-scene/src/lighting/local.rs`); disabled
lights stay in the list at Brightness 0 so that scripts switching lights
on and off rewrite only colors. Each light keeps the box of the part it
hangs from, which doesn't shadow it. Scripts changing a light, its
Attachment, or the part it hangs from redraw it (only those lights are
read again).

The renderer (`renderer/lighting/local.rs`) keeps the lights in a buffer and a
spatial hash (16-stud cubes hashed into buckets, padded 8 studs so that
lights that move a little don't rebuild it). A compute pass
(`shaders/voxels/light_volume.wgsl`) fills a 256 × 64 × 256 volume of 4-stud
voxels (Studio's grid, below) centered 236 studs ahead of `Camera.Focus`
along the view direction with the height dropped, following by whole
64-stud tiles when that center drifts 64 studs, and parts, decals and terrain
(water included) sample it as Studio does (`local_light` in
`shaders/lighting.wgsl`). Surfaces outside it get no local light, as in
Studio. When a light has `Shadows`, the parts are marked into a bit per
voxel (`renderer/lighting/local/blockers.rs`, shared with the sky's light) and
the fill pass casts that light's rays through them. Those marks are kept
by world position (a voxel's slot is its world index modulo the volume's
size), with the parts listed by 64-stud column, so a volume that moves
marks only the slabs it came onto. The marks are laid out in bricks of
16 by 16 voxels across and the volume's full height, each brick's whole
(a clipmap's bricks, as voxel engines keep them), and the bricks a move
uncovered are marked at once on the host's worker threads, each worker
writing only its own brick, for about 1 ms a frame; until they are all
marked the old volume stays drawn. On a large place turning 3 degrees
a frame the new volume lands within 4 frames (median); marked one piece
after another it never caught up while turning. The voxels themselves,
and the sky's light the fill keeps, are kept the same way, and surfaces
sample them wrapping around (clamped to the volume's own voxels, so its
faces don't blend across the wrap). So a volume that moves fills only
what it came onto, and what that and what it left reach (below), as
Studio's light map wraps: its shaders test a point against the grid's
center in texture space (`LightConfig2`) rather than against 0 to 1. The
first volume is marked and filled whole at once.

Otherwise the volume is filled again each frame only where something
changed, as voxel lighting engines update their grids in chunks: each
layer is cut
into 16-voxel (64-stud) tiles (`lighting/local/tiles.rs`), and
the fill pass runs only over marked tiles. A light that changes marks
what it lit before and lights now. A dark light (black, Brightness 0 or
disabled) lights nothing, so it marks nothing and isn't in the hash: off
lamps on parts that creep cost nothing. Studio shows nothing of them
either: 40 off lights with `Shadows` (half black, half Brightness 0)
packed around a lit PointLight leave its capture identical to the byte
(2026-11-05). A part that moves less than its slack
changes nothing at all (`lighting/local/slack.rs`): once a part
moves, how far it may go before any voxel center it holds or nearly holds
crosses its faces, or any voxel's fill rounds to another byte, is worked
out, and it stays marked at that pose until it goes further, as a physics
broadphase's fattened bounds keep a body in its tree. The voxels are fixed
in the world, so that is exact, not a lag: what it marks there is what it
would mark where it is. Only the voxels the volume holds are looked at,
so a part far bigger than the volume costs what it covers of it, and a
slack holds only while the volume stays put: when it moves, parts held
this way take where they are now. A slack is worked out only for a part
whose last move would have fit in the most slack any part has (a voxel;
half a stud for a rotated box): one whirled or thrown further each frame
is marked again at each move anyway. Physics bodies settling or creeping by thousandths
of a stud a frame cost nothing. Otherwise a part that moves marks again only the
voxels whose cover changed (for a part aligned with the world, those at
its edges, so a big part moving a little costs its edges), all the moved
parts' at once on the host's workers, a brick each, sends only
those rows of the marks to the GPU, and marks the tiles the change can
reach: with the sky's light, its columns down to the bottom, and in each
layer below it, two voxels wider each way per layer down, only the tiles
with a blocked voxel above that layer (a voxel with nothing above it in
its column is lit by all of the sky whatever its neighbors do, so the
sky's light spreads only under roofs); with the sun, the voxels whose way
to the sun crosses it, layer by layer along the slanted path; and, for
each light with `Shadows` whose rays may cross it, the voxels behind it
seen from that light, layer by layer, padded by how far aside the rays
are cast (all the light reaches when the change reaches the light's
height, where its rays run level).
Changes in one tile column are joined first, so a crowd of small parts
costs a few boxes. The sky's light is kept per voxel, so a fill of some
tiles takes the layers above from the last fill where they didn't change,
and comes out as filling them all does.

Cost, on an archive place with about 103k instances (dev build, 200
frames, `--bench 200 --turn 3`, 2026-10-27): the light voxels' CPU time
while the camera turns 3° a frame went from a mean of 17.7 ms (34 frames
over 16.7 ms, the longest 180 ms) to 1.6 ms (1 over, the first full
mark); holding still, 1.0 → 0.7 ms (that same first mark, 75 → 43 ms).

Cost, on an archive place with 1,900 lights, about 55 of them on parts
that move every frame (dev build, 300 frames, before → after): scene
update 1.45 → 1.8–2.0 ms, GPU main pass 1.9–2.6 → 3.1–3.4 ms,
render + readback 8.4–9.8 → 10.8–11.6 ms.

Cost of filling only what changed, on a place with 449 parts and
Roblox's CoreScripts, where a character and a few parts move every frame
(release build, offscreen with the game stepped live at a 60 Hz pace,
2,400 frames, three runs each,
2026-11-03): before, the whole volume was filled again half a second
after any part moved, 20 to 50 ms of GPU time that grew as the GPU's
clocks dropped between fills, and up to 480 ms of CPU marking when a
13,000-stud part moved; frames over 16.7 ms went from 62, 551 and 97 to
9, 17 and 41, the slowest 1% from 44–71 to 21–47 ms, and in the lobby
from 18 to none. A place with 29,904 parts and 1,897 lights, about 2,000
of whose blocker boxes change each frame: light voxels' CPU time 1.50 →
1.56 ms mean (2.0 → 1.5 median), whole frame 18.6 → 17.2 ms median.

Cost of leaving dark lights out and refilling only a moved part's shadow
behind lights with `Shadows`, on a 58k-part terrain place with about 30
off lamps on parts that settle after loading and a few assemblies that
creep (release build, 300 frames after 10 seconds, alternating runs,
2026-11-05): render + readback 21.1–21.4 → 13.2–14.1 ms median, frames
over 16.7 ms 241–266 → 62–90 of 300.

## How far the grid reaches

Measured in Studio 0.742 on 2026-10-16 (Method below, with two
2048-stud floors along +X and −Z, a Range 16 light every 32 studs along
each, and red markers every 128 studs). No flag in
`StudioAppSettings.json` gives the grid's size.

- **One grid of 4-stud voxels, cut hard at its faces** (Confirmed:
  shaders and screenshots). Studio's part and terrain shaders read one
  `LightMapTexture` at `(p + n × 6).yxz × LightConfig0 + LightConfig1`
  and force it to 0 where `|uv − LightConfig2| ≥ LightConfig3` on any
  axis. Seen from 80 studs up looking along +X, pools 700 studs out have
  the same shape as near ones (no coarser voxels further out), and the
  last one is sliced through: full brightness on one side of the edge,
  nothing on the other.
- **About 1024 × 256 × 1024 studs** (256 × 64 × 256 voxels; Inference
  from where the edges fall). Looking straight down, pools reach about
  500 studs out along both floors and stop; the floor is lit with the
  camera's focus 94 studs above it and dark at 144.
- **Placed ahead of the view** (Observed): looking along +X from
  (2, 80, 2), 9° down, the cut falls at x ≈ 764, so the grid's center
  sits about 250 studs ahead; looking straight down it's centered under
  the camera. Rook's screenshot of the same row ends on the same screen
  row (y = 269 of 675 in both).
- **It follows `Camera.Focus`, not the camera** (Observed: moving Focus
  300 studs along +X, the camera staying put, lit 9 more pools that way).
  In Studio's edit camera Focus sits 20 studs ahead of the camera, and in
  play it is the camera's subject. Rook's grid follows the game camera's
  Focus while a script drives the camera, and a point 20 studs ahead of
  its free camera otherwise.
- **It moves in chunks, asynchronously**: after the camera jumps hundreds
  of studs Studio keeps drawing the old grid for several seconds, and a
  freshly opened place can draw no local light at all for the first few.
  Rook also keeps its old volume while it marks the parts where the new
  one goes, a millisecond a frame (How Rook does it, above); it opens a
  place with its first volume already filled.

## Method

1. A fresh Studio on an rbxlx with only Workspace and Lighting (no
   `Technology`), set dark through MCP: Brightness 0, Ambient and
   OutdoorAmbient black, both environment scales 0, ClockTime 0.
2. A 400 × 1 × 400 white SmoothPlastic floor, the light in an invisible
   1-stud part at (2, 6, 2) (so that the floor's sample plane, y = 6,
   holds voxel centers), and two red Neon markers at (26, 0.1, −20) and
   (−22, 0.1, −20) for the pixel scale.
3. `screen_capture` from (2.001, 60, 2) looking at (2, 0, 2), 55° field of
   view, after waiting 2–3 seconds: the grid fills asynchronously, and a
   capture right after a change shows half the old pool.
4. Read floor profiles with System.Drawing and a small C# helper; convert
   pixels to light units through the Ambient ramp.

After a big camera move, or in a freshly opened place, the grid can take
several seconds to fill: capture twice before trusting a dark result.
Studio's viewport only renders while its window is visible; captures of a
covered window come back blank or time out.
