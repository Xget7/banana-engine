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

The private [engine-split-v1 release](https://github.com/Xget7/banana-engine/releases/tag/engine-split-v1) contains the current and previous probe archives.
Each archive contains the four files above.
The harness records the archive and manifest digests in its [probe lock](https://github.com/Xget7/banana-harness/blob/main/engine-probe.lock.json).
The [installation and rollback procedure](https://github.com/Xget7/banana-harness/blob/main/docs/contributing/repository-split.md) selects a verified release without cloning engine sources.
Keep existing release assets immutable.
Publish new revisions under new tags.
