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

## What deserves a test

A test costs compile time, reading time and maintenance for as long as it exists, so it has to protect something a player or a creator would lose.

Write one for:

- a bug that reached someone, as one test that fails before the fix;
- loss of work: saving, opening, undo, migrations and file formats;
- permissions, sandboxing, secrets and separation between players or projects;
- a rule with real logic and edge cases, such as physics, layout, paths or scheduling;
- a crash or a hang on input we do not control;
- the public contract between two modules.

Do not write one for:

- getters, setters, defaults, constants, names or lists of members;
- what the compiler, the types or the linter already guarantee;
- private details, or the exact text of a message nobody depends on;
- a behavior that another test already covers, in this module or in one above it;
- a member just because it exists.

How to write it:

- One behavior has one test, at the lowest public interface that shows it.
- Similar cases are rows of one table, not copies of a test.
- Tests live with the module that owns the behavior, and a module above tests only how the parts connect.
- If the tests are longer than the change, cut them or explain why in the commit.
- When you touch an area, delete the tests these rules exclude, and name them in the commit.
- What Roblox Studio does is checked by a row in the Studio world of that area, not by a unit test that repeats it.
