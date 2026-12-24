# Atmosphere

Rook draws an Atmosphere's `Density` on lit surfaces, and nothing else of it.
The rest of this page is measured against Studio pictures of 2026-12-24: a Baseplate scene with `Density` 0.3, `Offset` 0.25, `Color` 199 gray, `Decay` (106, 112, 125), `Glare` 0 and `Haze` 0, with and without the Atmosphere.

## What Studio's shaders do

Studio's part shaders (`shaders_glsl3.pack`, `DefaultUnifiedPlastic` and `DefaultUnifiedDetiled`) keep `clamp(exp2(z × distance + x) − w, 0, 1)` of a surface's light.
The rest is the reflection cube of the sky, read from the camera towards the surface at five times the larger of a floor value and the kept share as its mip level.
Studio's sky shaders (`AdvSky`, `AdvSkyEnv`) keep `exp2(x / (0.001 + up^y))` of the sky's texel, where `up` is the view direction's height, and draw the rest as the sky's light by direction times a color, plus a glare around the sun.
The shaders get `x`, `y`, `z`, `w`, the color and the glare from the engine, so how the six properties become them is not in the file.

## What Rook does

- A surface keeps `2^(−0.003 × Density × distance)` of its light (Inference: the form is the shader's, the 0.003 is fitted to the one Density in the pictures).
- The rest is Rook's reflection cube of the sky towards the surface, at mip level five times the kept share, with the time of day's tint.
- While there is an Atmosphere, `FogStart`, `FogEnd` and `FogColor` do nothing (Creator Hub).
- On the pictures this takes the mean error over three views of the scene from 7.02, 5.13 and 5.97 levels to 5.23, 2.72 and 2.23.

## Not drawn

- `Haze`, `Glare`, `Color` and `Decay`: at `Haze` 0 and `Glare` 0 Studio's sky drew the same pixels with and without the Atmosphere, so these pictures can't show what they do.
- `Offset`: the fit needs no constant term at 0.25, so what it does is unknown.
- The sky itself is untouched.

Pictures that would settle these: the same scene at `Density` 0.1 and 0.8, `Offset` 0 and 1, `Haze` 2 and 8, `Glare` 2 and 8 facing the sun, and a red `Color` with a blue `Decay`.

## Properties

`StartDistance` is how many studs from the camera the haze starts.
It is newer than the pinned 0.744 dump, so `rook_reflection::supplement` declares it, with the documented default of 0.
A negative number becomes 0.
Creator Hub says values above 100000 look like 100000.
Rook keeps the larger number as written (Inference).
Rook doesn't draw it.

The harness probe `studio-queue-3/newer-members/atmosphere` asks what Studio reads back after each of these writes.
