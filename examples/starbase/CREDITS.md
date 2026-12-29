# Starbase credits

## Starship and Super Heavy

The world and the film adapt [SpaceX Starship Block 3](https://sketchfab.com/3d-models/spacex-starship-block-3-6f6c6f88a3eb4b4d822fdca66733fbb2) by [Clarence365](https://sketchfab.com/clarence365), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The adaptation separates the stages and retains the hulls, flaps, grid fins and cargo door.
It replaces the engine bays, adds the booster’s two catch fittings and gas outlets, and remaps the steel and heat shield surfaces.
The 33 booster engines and the three sea-level engines on the ship use [SpaceX Starship Raptor 3 engine](https://sketchfab.com/3d-models/spacex-starship-raptor-3-engine-2d3918a9edcb4eedbf2d180391113e3a) by [VoitAa](https://sketchfab.com/VoitAa), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The adaptation simplifies the mesh in Blender, changes the materials and places the pivot above the nozzle.
The three vacuum bells have a wider profile.
The wear on the steel is an artistic approximation driven by the burn sequence.
The Ship and Heavy assets in [the mesh library](packages/avatar/) include geometry from that model.

The tower, moving carriage, catch arms and launch mount are artistic reconstructions.
The scene combines details from different flights with the Block 3 model.
The [flight 5 catch](https://www.spacex.com/launches/starship-flight-5) informed the sequence, and [a close-up of the booster](https://x.com/SawyerMerritt/status/1845540151315017750) informed the shape of the fittings.
The live descent follows the timing and camera references from [Flight 16](https://spaceflightnow.com/2026/12/20/live-coverage-spacex-attempts-full-rocket-recovery-with-starship-flight-16/).
The reconstruction uses 12, then five, then two operating engines during the landing burn.
The Tres Raptor chapter shows the nominal three-engine finish.
The [SpaceX flight timeline](https://www.spacex.com/launches/starship-flight-16/Starship) and observations from the footage informed the flight path.
The replay interpolates between estimates and compresses time and distance for the camera.
It calculates speed from the uncompressed path and uses the [standard atmosphere](https://www.pdas.com/atmosTable1SI.html) to estimate Mach number and [dynamic pressure](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/dynamic-pressure-2/).
The [Super Heavy reference](https://abovetenthousand.com/en/rockets/super-heavy/?gallery=all) describes four gas outlets near the interstage and angled vents below the common dome.
The model uses two lower vents.
Their exact positions, angles and firing times are estimates.
The vapor near Mach 1 is an artistic interpretation.
An estimate of [convective heating](https://ntrs.nasa.gov/api/citations/19710015225/downloads/19710015225.pdf#page=195) scales with the square root of air density times the cube of speed.
The shader uses this estimate and the relative wind to animate a glow around the skirt before the landing burn.
The metal cools more slowly than the surrounding air.
The glow is an artistic representation of heating during unpowered descent.
Its color and brightness are not temperature measurements.
The simulation estimates propellant flow, liner heating and cooling for each bank of engines.
These estimates drive the visible exhaust, metal reflections and heat tint.

The flight control crew uses original meshes on R15 rigs.

## Boca Chica

The coastline seen from flight contains modified Copernicus Sentinel data 2026 from the Sentinel-2 pass of March 13, tiles [14RPP](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RPP_20260313_0_L2A), [14RPQ](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RPQ_20260313_0_L2A), [14RQP](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RQP_20260313_1_L2A) and [14RQQ](https://earth-search.aws.element84.com/v1/collections/sentinel-2-l2a/items/S2A_14RQQ_20260313_1_L2A), read from the [Sentinel-2 Cloud-Optimized GeoTIFFs](https://registry.opendata.aws/sentinel-2-l2a-cogs/) by Element 84 on AWS.
The tiles were joined, resampled and color graded, small clouds over the open Gulf were replaced with nearby water, and the sky and sun reflected by the sea were reduced.
The inner terrain uses USDA Farm Service Agency [National Agriculture Imagery Program](https://planetarycomputer.microsoft.com/dataset/naip) aerial photography from October 14, 2024.
The dune and wetland elevations use the U.S. Geological Survey [3D Elevation Program](https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer).
The Earth seen behind the stages uses [Suomi NPP VIIRS corrected reflectance](https://worldview.earthdata.nasa.gov/?v=-103.5,20.25,-90,33.75&t=2024-10-13&l=VIIRS_SNPP_CorrectedReflectance_TrueColor) from October 13, 2024, provided by NASA EOSDIS GIBS.

The coastal textures use infrared and visible light to distinguish plants, tidal flats and shallow water.
The views from altitude and the ground share a color grade and overlap near the coast.
The daylight sky uses [Kloofendal 43d Clear (Pure Sky)](https://polyhaven.com/a/kloofendal_43d_clear_puresky) by Greg Zaal, released under CC0 by Poly Haven.
The star field uses [Deep Star Maps 2020](https://svs.gsfc.nasa.gov/4851) by Ernie Wright, NASA’s Goddard Space Flight Center Scientific Visualization Studio.
The renderer changes their projection and exposure, and adds atmospheric scattering, clouds and wave crests.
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

OpenAI Sound generated the original score, countdown, radio calls, engine roar, gas releases and metal impacts.
The mix adds synthesized combustion, turbine whine, wind, hydraulics, surf, bird calls and crowd reactions.
Live engine state controls the sound and light of each burn.
The catch and settling sounds follow contact with the tower.
The live mix reprises the opening theme as the engines wind down.

Banana Engine rendered the world, characters, flight cameras and WebGPU effects.
The edit pairs audio from the flight with surf, gulls, valve sounds timed to the control jets and an original orchestral score.
FFmpeg encoded the final picture and stereo mix.
The private review cut includes radio excerpts from the supplied recordings.
The playable world uses the original score and sound effects.
The private replay can mix in a separate engine recording from the supplied footage.
The player filters it with the exterior sounds and applies a shortened delay for the coast view.
