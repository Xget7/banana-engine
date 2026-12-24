# Working in Banana Engine

Use the [task index](docs/README.md) and [architecture](docs/architecture.md) before changing module interfaces.
Review the working tree and keep other sessions' changes intact.
Do not add code comments, including documentation comments.
Commit only your own work and inspect each commit with `git show --stat`.
Create an agent's checkout with [the checkout tool](docs/contributing/checkouts.md), which removes it when the work ends.

## Parallel work

| Assignment | Files to own | Verification |
| --- | --- | --- |
| Simulation and physics | `engine/rook/` simulation crates, `web/host/`, `web/browser.rs`, worker and packets | [Rook checks](docs/contributing/testing.md), simulation build and probe |
| Graphics | Rook renderer and scene crates, `web/draw/`, `web/render-lab/` | Feature checks, renderer build and relevant replay |
| Editor | `player/`, including the optional control module loader | Unit tests, editor suite and affected interface checks |
| Probe distribution | `engine/probe.mjs`, `scripts/bundle*.mjs`, probe compatibility tests | Bundle integrity and real server and client assertions |
| Integration | Root build, quality tooling, CI and cross-module contracts | Clean checkout checks and compatibility between releases |

Assign a single owner to each changed file and agree on packet or protocol changes before parallel edits.
Keep inference, provider credentials, MCP tools and offline edit transactions in the harness repository.

Before editing web or Rook, read [graphics and runtime constraints](web/GRAPHICS.md).
Use private output directories for experiments on a shared build.
Read [DESIGN.md](DESIGN.md) before editing the player.
While editing, use the [fast commands](docs/contributing/fast-iteration.md).
Run only the [tests of what you changed](docs/contributing/testing.md), compare the area with Studio once before a merge, and open the build once in the browser to install it.
The full suite is for a release.
Never publish private places, generated runtime data or credentials.
Keep upstream Rook submissions separate and obtain approval before submitting them.
