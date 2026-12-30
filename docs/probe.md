# Package and verify a Banana Engine probe

The [packaging CLI](../scripts/bundle.mjs) copies the [Node entry point](../engine/probe.mjs) and a matched pair of simulation files into one directory.
The harness can run that directory with Node independently of the editor, browser, renderer and source checkout.

## Create a bundle

Use a Git checkout and the [simulation toolchain](web/setup.md).
Run these commands from the engine repository root with a fresh destination.

```sh
npm run build:sim -- out/simulation
SIM="$PWD/out/simulation" npm run bundle:probe -- out/probe-v1
npm run verify:probe -- out/probe-v1
```

To package an existing local simulation, omit the build step and set `SIM` to its directory.
The default is `web/`.
The destination must be new.
The package contains exactly four files.

| File | Role |
| --- | --- |
| `manifest.json` | Format version 1, protocol `banana-probe-v1`, provenance and exact byte count and SHA-256 for each payload |
| `engine/probe.mjs` | Standalone entry point |
| `web/browser.js` | Emscripten loader |
| `web/browser.wasm` | Uncompressed simulation module |

`engineRevision` identifies the engine checkout's HEAD during packaging.
`probeTracked` reports whether the packaged entry point matches the bytes at that revision.
The packager treats the simulation as a separate prebuilt input.
It records `simulationSource` as `prebuilt` and `simulationRevision` as `null` because compilation provenance cannot be inferred from a file location.
Keep build records with the release.

## Verify before execution

Both commands print `banana-probe-v1 manifest_sha256=<digest>` on success.
Record the digest in trusted release metadata outside the bundle.
Before deploying an unpacked copy, supply that independently obtained digest to the verifier.

```sh
npm run verify:probe -- out/probe-v1 "$EXPECTED_MANIFEST_SHA256"
```

Verification checks the expected file set, manifest, payload sizes and hashes, and WebAssembly validity without running the supplied code.
Missing files, symbolic links in the bundle, unexpected entries, incompatible versions or a digest mismatch produce a nonzero exit.
Without an external digest the check establishes internal consistency only.
The host must trust the release and run its behavior tests before enabling the bundle.
Use `npm run test:bundle` to exercise packaging failures with synthetic files.

## Runtime protocol

Point `BANANA_ENGINE_PROBE` at the absolute path of the verified entry point when starting a compatible harness.
To invoke the probe directly, provide a binary RBXL candidate on stdin and host-selected Luau assertions.

```sh
node out/probe-v1/engine/probe.mjs banana-probe-v1 server.luau client.luau < candidate.rbxl
```

The server probe is required.
The client probe is optional.
The engine advances 60 simulation steps before starting the probes and 120 more to complete them.
Every requested probe must return true.
Success requires exit code zero and the exact final stdout line `banana-probe-v1 behavior=passed steps=180 server=passed client=passed`.
Server-only calls omit the final ` client=passed` field.

The host enforces its own timeout, output limit and edit authorization.
A failed check must leave the original session intact.
The simulation discards its runtime state.
It provides evidence for the supplied assertions only.

## Distribution to the harness

The newest `engine-split` [release](https://github.com/Xget7/banana-engine/releases) contains the current and previous probe archives.
Each archive contains the four files above.
The harness records the archive and manifest digests in its probe lock.
It selects a verified release without cloning engine sources.
Keep existing release assets immutable.
Publish new revisions under new tags.

## Game script API inventory

The [inventory exporter](../scripts/api-inventory.mjs) runs a Rust test against the compiled Rook dispatcher.
It emits one JSON file with the reflection version, engine checkout revision, dirty working tree flag, game identity and direct members by class.

```sh
mkdir -p out
node scripts/api-inventory.mjs > out/engine-api.json
BANANA_ENGINE_PROBE="$PWD/out/probe-v1/engine/probe.mjs" npm run test:probe
```

The harness can compare this file with its local Creator Hub snapshot.
It resolves inherited names to the declaring class.
A native or Luau handler may implement only some inputs.
Registered events and callbacks establish visibility only.
Property routes identify access in the member table.
Neither the inventory nor its Git revision authenticates a prebuilt WASM binary.

The [raycast](../scripts/fixtures/raycast.luau), [shapecast](../scripts/fixtures/shapecast.luau), [contact](../scripts/fixtures/contacts.luau) and [assembly velocity](../scripts/fixtures/assembly-velocity.luau) probes run independently in the server and client runtimes.
The [impulse](../scripts/fixtures/impulse.luau) probe exercises a server-owned cube.
The assertions compare local results to geometric and mechanical expectations.
A current Studio comparison requires the same scene, script and execution side with a separately recorded Studio build.

The local simulator accepts direct joins.
Its teleport data and arriving GUI readers return nil.
This covers the direct-join client case only.
Cross-place transfers and server-side reader behavior remain unverified.

## Local packages

The probe mounts the client packages in `ROBLOX_PACKAGES`, or in `~/Library/Application Support/Rook/content/packages` by default, before it loads a place.
It copies none of them into the bundle or the output.
Without that directory the probe runs without fonts.

## Capture and replay physics in Studio

The [capture generator](../scripts/studio-physics.mjs) creates a new directory with the synthetic world `BananaPhysics.rbxlx`, fixture hashes, five server cases and four client cases.
Record in one scratch window that matches the world's name, with Studio MCP enabled.
The verifier rejects changed inputs, missing or failed observations and mixed build numbers.

```sh
node scripts/studio-physics.mjs out/physics-capture
(cd engine/rook && ROOK_STUDIO=BananaPhysics cargo xtask conformance record --dir ../../out/physics-capture)
node scripts/studio-physics.mjs out/physics-capture --verify
(cd engine/rook && cargo xtask conformance run --dir ../../out/physics-capture)
```

## Place portability

The [portability tests](../scripts/place-portability.test.mjs) load a synthetic place in binary and XML and check its references, tags, attributes and text on the server and the client.
The first command writes the four places to `out/be011/`.

```sh
(cd engine/rook && cargo test --offline -p rook-formats --test synthetic_places -- --ignored write_studio_fixture)
node --test scripts/place-portability.test.mjs
```

The tests use the same `BANANA_ENGINE_PROBE` selection as the main probe suite.
