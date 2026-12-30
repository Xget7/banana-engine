# Starbase

The [place](../catch.rbxlx) launches Starship and Super Heavy from Boca Chica and catches the booster with the tower.
Its [effects](addon.mjs) add exhaust, vapor, heat and ray-traced shadows to the player.

## Run

[Build the engine](../../README.md#install), then run this from the repository root.

```sh
node examples/starbase/run.mjs
```

| Address | What opens |
| --- | --- |
| [Launch site](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on) | The flight you control |
| [Replay](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema&chapters&onboardAudio) | The film with a chapter menu |
| [Replay without ray tracing](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&cinema&chapters&onboardAudio&raytrace=0) | The same cameras at a lower GPU cost |
| [Raw view](http://127.0.0.1:4173/?play&nocore&nativeResolution&sharp&covered=stage&prepare=on&raw) | The engine's own rendering without the added effects |

| Key | Action |
| --- | --- |
| **R** | Launch, or restart the chapter in the replay |
| **F** | Launch with less methane, so the landing burn ends early |
| **X** | Lose four engines during the landing burn |
| **M** | Aim 18 studs beyond the catch point |
| **C** | Switch between the flight cameras and walking with **WASD** |
| **Space** | Pause the replay |

## How it works

The server script tracks propellant and the mass of each stage, and applies impulses for thrust, drag and steering.
Two fittings on the booster have to land on the tower's rails, and both rails have to hold.
The client reads the same flight state to drive the cameras, sound and effects.

The world uses one stud per meter and gravity of 9.81 studs per second squared.
Distances and times are compressed, guidance follows a script and the collision shapes are simplified.
The model cannot predict real flight performance.

## Test

The tests need a built engine and [Chrome](../../web/chrome.mjs).

```sh
node --test examples/catch.test.mjs examples/replay.test.mjs examples/raptors.test.mjs examples/rays.test.mjs
```

| Test | What it checks |
| --- | --- |
| [catch](../catch.test.mjs) | The flight, the catch and what happens when a support is missing |
| [replay](../replay.test.mjs) | Cameras, engine steering and cutoff across chapters |
| [raptors](../raptors.test.mjs) | Exhaust, ignition, entry heating and heat stains |
| [rays](../rays.test.mjs) | Which triangles the ray tracer hits |

[Credits](CREDITS.md) lists the models, imagery, sound and code this example adapts.
