# Buoyancy in terrain water

Checked against Studio 0.751 on 2026-12-24, in Play, with the sets `buoyancy` and `buoyancy-gravity`.

## What Studio does

*Lift* (Confirmed): an unanchored part floats as Archimedes says, with water of density 1.
Cubes of density 0.1, 0.35, 0.5, 0.7, 0.9 and 0.95 settle with that share of their height under water (see *Where it rests* for how closely).
Balls, cylinders and wedges settle by the volume of their real shape.
The lift scales with `Workspace.Gravity`, so settled heights don't change at 50 or 400.
A part lighter than water by nothing (density 1) drifts down slowly from where it was dropped.

*What counts* (Confirmed): each part of an assembly displaces its own volume, a `Massless` one and two overlapping ones included.
A part with `CanCollide` off gets no lift, but its mass still weighs its assembly down.

*Which water* (Confirmed): the level is the one under the part's center.
An 8-stud slab with its center 2 studs inside the water's edge floats level, though a quarter of it hangs over air.
The same slab with its center over air or on the edge falls.
A top voxel half full puts the surface halfway up it.

*Drag* (Confirmed): water slows a part in proportion to its speed and to the area it presents, whatever its mass.
The force is about 11.7 times the area in square studs times the speed, so a neutral 4-stud cube loses its speed at 2.9 per second, an 8-stud one at 1.5 and a 2-stud one at 6.
A ball uses its circle's area.
On a partly sunk box, sideways drag follows the share under water, but vertical drag comes from the half that leads (Studio 0.751, sets `water-entry` and `water-partial`):
sinking, it grows with how much of the lower half is under water, full at a share of 0.5;
rising, with how much of the upper half is, nothing below 0.5.
Water doesn't slow spin: a part spinning under water keeps 93% of its spin after 1.5 s, as in air.

*Righting* (Confirmed): a long part turns to lie on its long side, and a plank dropped at 45° lands flat.
A cube of density 0.5 turned 20° stays turned.

*Sleep* (Confirmed): a floating part comes to rest, and wakes when its water is filled or drained.

*Where it rests* (measured, Studio 0.751, sets `platform-seven-buoyancy` and `platform-seven-buoyancy2`, two captures each): a resting cube sits up to 0.04 studs off the Archimedes depth, above or below it.
Eight equal blocks of one run rest at the same depth.
The depth changes with the height the block came from: the center of a 4-stud cube of density 0.8 rests 1.218 below the surface from one start and 1.177 from another.
At density 0.5, 4-stud cubes rest at 0.021 to 0.030 above it, and 2 and 8 stud ones at 0.014 above and 0.023 below.
At 0.03 studs off, such a block is accelerating at more than 2 studs/s², far over the rate that keeps an [assembly awake](../physics/sleeping.md) on dry land.
Inference: a floating assembly sleeps on its speed alone.

## Rook

`rook_physics` adds the forces each 240 Hz step, to the awake bodies it simulates.
The lift is the volume of each collider below the water's level in the voxel column under its center.
It is applied at the center of volume, moved by where the water covers eight sample points of the part's box, each taken as filled evenly from bottom to top.
That gives a cube no torque at any angle and a long part a righting one.
The drag is at each collider's center, scaled by the share of it under water, except that a box's vertical drag takes the leading half's share (balls, cylinders and wedges weren't measured partly sunk).
Bodies with gravity off, such as an upright character, get neither.
A swimming Humanoid keeps its gravity and is lifted by its parts; water drags only its rise, and its `WalkSpeed` sets the rest (see [movement](../characters/movement.md#swimming)).
Rook keeps a floating body awake while it accelerates, so it rests within 0.01 studs of the Archimedes depth, not up to 0.04 off it.

*Approximations and gaps*:

- The righting torque is fitted to what parts do, not measured as a number.
- Studio pushes a slab that falls off the water's edge sideways by several studs, and Rook drops it straight.
- MeshParts and unions displace the volume of their collision hulls, which isn't compared with Studio.
- A character's swimming speed comes from its Humanoid, and ragdolls and dead characters haven't been compared.
- Water currents and `CustomPhysicalProperties` of terrain don't exist in Rook.
