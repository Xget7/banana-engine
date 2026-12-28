# Verify Banana Engine

Run only the tests of what changed with the [fast commands](fast-iteration.md) or the matching command below.
Keep the cases of an area in one Studio world and capture again only when it changes.
Follow [engine batches](batches.md) for comparison and installation.
Reserve the full suite for releases.

`npm run check` runs the source checks.
They include the Rust dependency policy, geometry and graphics feature tests, documentation, bundle integrity tests and editor unit tests.

| Command | Additional inputs and coverage |
| --- | --- |
| `npm run check:engine` | Chrome and the built simulation in `web/` or `SIM`. Runs web and render lab tests, including the worker codec comparison. Requires `browser.js`, `browser.wasm` and `browser.wasm.gz`. |
| `npm run check:editor` | Local simulation build. Runs the single-player startup and point selection tests against a synthetic world. |
| `npm run check:photos` | Chrome, the built simulation and the avatar's relayed assets. Photographs [pending work](../web/photos.md) in running copies of the included baseplate. |
| `npm run test:probe` | Local simulation or `BANANA_ENGINE_PROBE` pointing to a packaged entry point. Tests both sides against the included baseplate and checks failure handling. |
| `npm run check:rook` | Rook's separate full workspace check, including [external fixtures, assets and cargo-deny](../../engine/rook/CONTRIBUTING.md). |
| `npm run test:editor`, `npm run test:bundle` | Isolated adapter, editor and packaging tests without generated binaries. |
| `npm run check:docs`, `npm run test:quality` | Local links and headings, dependency constraints, hooks and verification tooling. |

The full Rook check is separate from the renderer and scene checks in the root suite.
For the daily grade report, see [quality audit](audit.md).
For a failing web test, see [video evidence](evidence.md).

## Web test inputs

Private-map experiments may require local `fixtures/xget.rbxl`, `fixtures/clearview.rbxl`, `out/compare`, `out/models` and `out/skin`.
Set `ROBLOX_PACKAGES` to the local Roblox packages if they are outside the default location.
Keep these inputs private.
Without `fixtures/xget.rbxl` the web suite plays the starter world and skips `prompt` and `look`.
Missing assets can produce 404 responses.

Use the [web build instructions](../web/setup.md) if the simulation or renderer is missing.
Tests use Google Chrome from `/Applications` by default on macOS.
On Linux set `CHROME` to Chrome for Testing's `chrome-headless-shell` and `CHROME_FULL` to the same version of full Chrome for held-mouse tests.
See [Chrome selection and flags](../../web/chrome.mjs).

## Web suite

Run the suite for a release.
Run correctness first, then run timed checks on a quiet machine with recording off.
Choose `JOBS` for the available CPU and memory.
The timed tier runs look, perf, load and sound serially.

```sh
cd web
env -u ROBLOX_OPEN_CLOUD_API_KEY -u VIDEO JOBS=4 node check.mjs --tier correct
env -u ROBLOX_OPEN_CLOUD_API_KEY -u VIDEO node check.mjs --tier timed
```

Omit `--tier` to run the whole suite.

Play a map for a long time before a release, one after another on a quiet machine.
The report has the frame rate, the longest frame and the memory of each sample, and the command fails when the page crashes or the picture stops changing.

```sh
cd web
WORLD=<place> node soak.mjs 30 <report>.json
```

Follow the [publishing agreement](../../web/GRAPHICS.md#publishing) when replacing shared builds.

## GitHub Actions

The [engine workflow](../../.github/workflows/engine.yml) checks source dependencies, documentation, hooks, editor units and bundle integrity on pushes to main and pull requests.
Manually dispatch the same workflow for the Rust and WASM builds, root checks, editor integration and packaged probe tests.
Successful manual runs retain the probe artifact for 14 days.
Run the Chrome-based engine suite and private-world tests on a configured machine.
