# Working in Banana Engine

To build or test a Roblox place with the engine, follow [the agent guide](docs/agents.md) instead of this file.
Use the [task index](docs/README.md) and [architecture](docs/architecture.md) before changing module interfaces.
To fix an issue, follow [the contribution steps](CONTRIBUTING.md) in order and finish each one with its expected result.
Review the working tree and keep other sessions' changes intact.
Do not add code comments, including documentation comments.
Commit only your own work and inspect each commit with `git show --stat`.
Create an agent's checkout with [the checkout tool](docs/contributing/checkouts.md), which removes it when the work ends.

The project owner decides scope, architecture and publication.
Assign a single owner to each changed file and agree on packet or protocol changes before parallel edits.
Keep inference, provider credentials, MCP tools and offline edit transactions in the harness repository.

Before editing web or Rook, read [graphics and runtime constraints](web/GRAPHICS.md).
Use private output directories for experiments on a shared build.
Read [DESIGN.md](DESIGN.md) before editing the player.
While editing, use the [fast commands](docs/contributing/fast-iteration.md).
Use the [test selector](docs/contributing/testing.md) and the [batch handoff](docs/contributing/batches.md).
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
