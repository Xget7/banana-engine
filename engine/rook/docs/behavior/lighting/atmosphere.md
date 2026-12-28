# Atmosphere

Rook draws every property of an Atmosphere.
The rest of this page is measured against Studio pictures of 2026-12-24: a Baseplate scene whose base Atmosphere has `Density` 0.3, `Offset` 0.25, `Color` 199 gray, `Decay` (106, 112, 125), `Glare` 0 and `Haze` 0, with one or two properties changed in each picture.

## What Studio's shaders do

Studio's part shaders (`shaders_glsl3.pack`, `DefaultUnifiedPlastic` and `DefaultUnifiedDetiled`) keep `clamp(exp2(z × distance + x) − w, 0, 1)` of a surface's light.
The rest is the reflection cube of the sky, read from the camera towards the surface at five times the larger of a floor value and the kept share as its mip level.
Studio's sky shaders (`AdvSky`, `AdvSkyEnv`) keep `exp2(x / (0.001 + up^y))` of the sky's texel, where `up` is the view direction's height.
The rest is the sky's light by direction times a color, plus a glare, which is `0.5 + 0.5 × dot(view, sun)` raised to a power per channel, times the share of sky that is hidden.
The shaders get these constants from the engine, so how the properties become them is not in the file.

## Surfaces

- A surface keeps `e^(−0.1 × Density⁴ × max(distance − StartDistance, 0))` of its light (Fitted on 2026-12-28 to 27 Studio pictures with 324 white and black cards, without a tone curve: the kept share is within 0.0045 on average and 0.012 at most).
- `Offset` does not change that share.
- The rest is Rook's reflection cube of the sky towards the surface, at mip level five times the larger of `Offset` and the share kept over the whole distance, with the time of day's tint and the haze below.
  At `Offset` 1 every direction draws nearly one color, and at 0 a far surface draws the sharp sky behind it.
- At `Offset` 0.5 to 1 the blurred sky is 2 to 5 levels brighter in Rook on average, and the cause is not found.
- While there is an Atmosphere, `FogStart`, `FogEnd` and `FogColor` do nothing (Creator Hub).

## Haze

- The sky keeps `2^(−x / (0.001 + up^y))` of its picture.
- `y` is `0.626 + 0.509 × Haze`.
- `x` is 0.0267 up to `Haze` 2, rises in a line to 1.465 at `Haze` 3 and stays there.
- Both are fitted on 2026-12-28 to 25 Studio pictures at sixteen values of `Haze`, within 0.16 levels on average and 0.93 at most.
- `Density` does not change the sky.
- The hidden part is the sky's light by direction, the same six values that light surfaces, times `Color` squared (the pictures agree within 2% for gray and for red).
- With `Haze` 0, `Color` moves no pixel by more than one level.

## Glare

- `Glare` adds `(1 − kept share)² × Glare × sunlight × v^p`, where `v` is `0.5 + 0.5 × dot(view, sun)` (Inference: the square is fitted at `Glare` 2 and 8, with a remainder of 2%).
- With `Haze` 0, `Glare` does nothing.
- `Decay` sets the power `p` of each color channel, and nothing else: with `Glare` 0, a black, white, red, blue and gray `Decay` draw the same pixels.
- White gives `p` 0, a glare that is the same all around; the darker the channel, the closer to the sun its glare stays.
- `p` is `29.4 × (1 − c) / (1 + 2.9 × c + 6.3 × c²)` for a channel `c` from 0 to 1 (Inference: fitted within 4% to the powers below).

| `Decay` channel | 0.05 | 0.1 | 0.15 | 0.2 | 0.25 | 0.3 | 0.4 | 0.5 | 0.6 | 0.7 | 0.8 | 0.9 | 0.95 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Measured power | 24 | 19.6 | 15.9 | 12.9 | 10.5 | 8.6 | 5.6 | 3.66 | 2.34 | 1.40 | 0.78 | 0.33 | 0.16 |

The powers come from 27 Studio 0.751.0.7511605 pictures of 2026-12-27 with one camera, `Haze` 5 and gray `Decay` values.
Eleven of them have a white `Decay` and a known `Glare`, and turn a pixel back into the glare that made it, so the tone curve plays no part.
The probe is kept in the engine evidence as `be027-decay`.

## Not drawn

- `Haze` does not change how far surfaces show.

## Properties

`StartDistance` is how many studs from the camera the haze starts.
It is newer than the pinned 0.744 dump, so `rook_reflection::supplement` declares it, with the documented default of 0.
A negative number becomes 0.
Creator Hub says values above 100000 look like 100000.
Rook keeps the larger number as written (Inference).
With `Density` 0.6 and `StartDistance` 100, 300, 600 and 2000, every surface nearer than that draws as without an Atmosphere, and the sky does not change (measured in Studio 0.751.0.7511605 on 2026-12-27).
Beyond it the kept share is the one above, measured from `StartDistance`.
The mip level of the sky it fades into still comes from the whole distance, `StartDistance` included (Inference: one ground point at `StartDistance` 100 then draws 173, as in Studio, instead of 141).

The harness probe `studio-queue-3/newer-members/atmosphere` asks what Studio reads back after each of these writes.
