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

- A surface keeps `2^(−k × distance)` of its light (the form is the shader's).
- `k` is `0.000946 × (Density / 0.3)^3.65` (Inference: fitted to the pictures at `Density` 0.1, 0.3 and 0.8).
- `Offset` 0 and 0.25 drew the same pixels, and `Offset` 1 thins `k` to 0.52 of it (Inference: fitted to one picture, linear in between).
- The rest is Rook's reflection cube of the sky towards the surface, at mip level five times the kept share, with the time of day's tint and the haze below.
- While there is an Atmosphere, `FogStart`, `FogEnd` and `FogColor` do nothing (Creator Hub).

## Haze

- The sky keeps `2^(−x / (0.001 + up^1.6))` of its picture.
- `x` is `0.0018 × Haze^4` (Inference: 0.029 is fitted at `Haze` 2, and `Haze` 8 hides the whole sky, which only asks for 3 or more).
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

- Near the ground in a haze Studio's color is darker than Rook's, and the step that darkens it is not found.
- `Haze` does not change how far surfaces show.

## Properties

`StartDistance` is how many studs from the camera the haze starts.
It is newer than the pinned 0.744 dump, so `rook_reflection::supplement` declares it, with the documented default of 0.
A negative number becomes 0.
Creator Hub says values above 100000 look like 100000.
Rook keeps the larger number as written (Inference).
With `Density` 0.6 and `StartDistance` 100, 300, 600 and 2000, every surface nearer than that draws as without an Atmosphere, and the sky does not change (measured in Studio 0.751.0.7511605 on 2026-12-27).
Beyond it Rook keeps `2^(−k × (distance − StartDistance))` of a surface's light (Inference).
Studio's haze comes in more gently at first and then catches up with the haze of `StartDistance` 0, so the share Rook keeps is off by up to 0.13 at `Density` 0.6.
The mip level of the sky it fades into still comes from the whole distance, `StartDistance` included (Inference: one ground point at `StartDistance` 100 then draws 173, as in Studio, instead of 141).

The harness probe `studio-queue-3/newer-members/atmosphere` asks what Studio reads back after each of these writes.
