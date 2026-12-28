# Starbase credits

## Starship

The place and its film use [SpaceX Starship Block 3](https://sketchfab.com/3d-models/spacex-starship-block-3-6f6c6f88a3eb4b4d822fdca66733fbb2) by [Clarence365](https://sketchfab.com/clarence365), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The adaptation retains both stages, the grid fins, flaps, cargo door and engine bells.
It separates the booster, simplifies engine geometry, remaps the heat shield texture, replaces materials and adds two load-bearing fittings.
The Ship and Heavy meshes and the tile texture in this directory carry the model attribution.

## Boca Chica

The coastline contains modified Copernicus Sentinel data 2026 from [Sentinel-2 on March 13](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RPP_20260313_0_L2A).
The inner terrain uses USDA [National Agriculture Imagery Program](https://planetarycomputer.microsoft.com/dataset/naip) aerial photography from October 14, 2024.
Both layers were cropped, resampled and color adjusted for the scene.
Terrain relief, launch facilities and the catch mechanism are artistic approximations.

## Audio

OpenAI Sound generated the original score, engine and metal impact recordings for this example.
They are mixed with synthesized combustion noise, turbine pitch, wind, hydraulic pumps, surf and bird calls.
The client triggers the latch, impact and settling sounds from the simulated motion.

## Film

Banana Engine rendered the flight in WebGPU.
The film slows the separation and catch to half speed.
Its audio comes from a separate run of the same simulation with the same step sequence.
