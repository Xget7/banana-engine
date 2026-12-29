# Starbase credits

## Starship and Super Heavy

The world and the film adapt [SpaceX Starship Block 3](https://sketchfab.com/3d-models/spacex-starship-block-3-6f6c6f88a3eb4b4d822fdca66733fbb2) by [Clarence365](https://sketchfab.com/clarence365), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The adaptation separates the stages and retains the hulls, flaps, grid fins and cargo door.
It replaces the engine bays, adds the booster’s two catch fittings and gas outlets, and remaps the steel and heat shield surfaces.
Blender was used to shape the engine bells and fit their positions to the reference photograph.
The wear on the steel is an artistic approximation driven by the burn sequence.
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
The opening shot follows State Highway 4 from the factory, Rocket Garden and high bays toward the coastal launch site.
The [FAA site description](https://www.faa.gov/space/stakeholder_engagement/spacex_starship/operations) and NAIP imagery informed the layout.
The buildings, construction cranes, vegetation and vehicles are reconstructions.

## Roblox community tools

The [lagoon shader](coast.js) adapts the six Calm waves and surface normals from [Infinite Ocean](https://github.com/KashTheKing/library/tree/32376378c512a26ec0612cacd4d7031dfe33e3d2/packages/src/Ocean) by KashTheKing.
The WebGPU version shortens the waves for sheltered water and uses a shoreline mask to fade the reflections.
The [MIT license](Infinite-Ocean-LICENSE.txt) covers the module.
The world does not include the Studio plugin.

[Arena Animator](https://github.com/CoverTheWeb/ArenaAnimator/tree/89addafa9d8616c638d298c029f1fe81175d7f59/src/Modules) by CoverTheWeb supplied the camera tools for the flyover.
Its keyframe and dolly zoom modules ran in Banana during shot design.
The place stores the resulting camera movement in Luau.

## Sound and picture

OpenAI Sound generated the original score, engine roar, gas releases and metal impacts.
The mix adds synthesized combustion, turbine whine, wind, hydraulics, surf, bird calls and crowd reactions.
Live engine state controls the sound and light of each burn.
The catch and settling sounds follow contact with the tower.

Banana Engine rendered the world, characters, flight cameras and WebGPU effects.
The edit pairs audio from the flight with surf, gulls, valve sounds timed to the control jets and an original orchestral score.
FFmpeg encoded the final picture and stereo mix.
The private review cut includes radio excerpts from the supplied recordings.
The playable world uses the original score and sound effects.
