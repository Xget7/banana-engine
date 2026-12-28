# Starbase credits

## Starship and Super Heavy

The world and the film adapt [SpaceX Starship Block 3](https://sketchfab.com/3d-models/spacex-starship-block-3-6f6c6f88a3eb4b4d822fdca66733fbb2) by [Clarence365](https://sketchfab.com/clarence365), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The adaptation separates the stages and retains the hulls, flaps, grid fins and cargo door.
It replaces the engine bays, adds the booster’s two catch fittings and gas outlets, and remaps the steel and heat shield surfaces.
The Ship and Heavy assets in [the mesh library](packages/avatar/) include geometry from that model.

The tower, moving carriage, catch arms, launch mount and engine hardware are artistic reconstructions.
The scene combines details from different flights with the Block 3 model.
The [flight 5 catch](https://www.spacex.com/launches/starship-flight-5) informed the sequence, and [a close-up of the booster](https://x.com/SawyerMerritt/status/1845540151315017750) informed the shape of the fittings.
The flight control crew uses original meshes on R15 rigs.

## Boca Chica

The terrain contains modified Copernicus Sentinel data 2026 from [Sentinel-2 on March 13](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RPP_20260313_0_L2A).
The inner terrain uses USDA Farm Service Agency [National Agriculture Imagery Program](https://planetarycomputer.microsoft.com/dataset/naip) aerial photography from October 14, 2024.
The dune and wetland elevations use the U.S. Geological Survey [3D Elevation Program](https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer).
The Earth seen behind the stages uses [Suomi NPP VIIRS corrected reflectance](https://worldview.earthdata.nasa.gov/?v=-103.5,20.25,-90,33.75&t=2024-10-13&l=VIIRS_SNPP_CorrectedReflectance_TrueColor) from October 13, 2024, provided by NASA EOSDIS GIBS.

These layers were cropped, resampled and color matched.
The simulation compresses distances and adds procedural skies, cloud cover and wave crests.

## Sound and picture

OpenAI Sound generated the original score, engine roar, gas releases and metal impacts.
The mix adds synthesized combustion, turbine whine, wind, hydraulics, surf, bird calls and crowd reactions.
Live engine state controls the sound and light of each burn.
The catch and settling sounds follow contact with the tower.

Banana Engine rendered the film in WebGPU.
The edit uses sound from the same simulation run, retimed with the pictures and mixed with the full-length score.
The private review cut includes radio excerpts from the supplied recordings.
The playable world uses the original score and sound effects.
