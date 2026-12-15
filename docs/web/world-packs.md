# Reuse local world content by version

This optional private lab cache stores eligible raw CDN image, mesh and sound bytes.
The simulation still decodes them and the relay still handles asset resolution.
See the [loading trial](../web-load-results.md) for measured results.

## Reproduce

Run from the repository root with the same binaries and relay cache.
Use a fresh pack directory for the first opening.
The benchmark starts its own temporary server and replays the local cache.

```sh
node --test web/tests/world-packs.test.mjs web/tests/relay.test.mjs web/tests/addon.test.mjs
export SIM="$PWD/out/load-lab/parallel" DRAW="$PWD/out/load-lab/draw"
export QUERY='play&workers=auto&covered=stage'
export WORLD_PACKS="$PWD/out/load-lab/packs"
node web/checks/loading/bench.mjs clearview cold-pack
node web/checks/loading/bench.mjs clearview warm-pack 3
unset WORLD_PACKS
```

An absolute `WORLD_PACKS` also enables packs on the game server.
Unset it and restart to disable them.

| Observation | Meaning |
| --- | --- |
| `window.rookLoad.packs` | A fresh pack directory starts with zero entries. Later openings count hits, eligible misses, failures, blocks and uncompressed bytes, including unused members. |
| `/relay-stats` | Inspect published entries, writes, pending and dropped batches, raw and stored bytes. Add `bodyBytes` and `packs.servedBytes` for response bodies, excluding the manifest, headers, modules, place file and client packages. |

## Scope and integrity

- The exact world SHA-256 and schema `rook-cdn-binary-v1` select the manifest.
  Each tab retains its opening index.
  The server serves only the active world's referenced blocks.
  A world changed during execution falls back to direct loads for new tabs until restart.
- Admit successful asynchronous bodyless GETs for hashed paths on `fts.rbxcdn.com` with supported binary signatures up to 2 MiB.
  Exclude explicit user or other-place queries, models, APIs, ranges, credentials, errors and unknown signatures.
  Store the path without query parameters, hashes, offset and length.
  Omit headers and signed URLs.
- Use one publisher per directory.
  Group arrivals up to 2 MiB or 600 ms with at most four waiting batches.
  Compress one batch at a time with gzip level 3 when smaller.
  Deduplicate entries within each batch and share identical block hashes across worlds.
  Atomically replace the block before its manifest.
- The directory limit is 768 MiB with 4,096 entries per world and a startup scan limit of 4,096 files.
  Interruption may leave an orphan block or temporary file.
  There is no automatic collector.
  Stop the server before reclaiming disposable caches.
  Direct access remains available at quota.
- The client keeps eight blocks and allows three parallel block downloads.
  Verify block and member SHA-256.
  Fall back after a two-second index timeout, a three-second block timeout, incompatible data or an integrity failure.
  Mark a bad block for the session and request rebuilding when its content returns.

See the [server](../../web/server/world-packs.mjs) and [client](../../web/pack-client.js) for the current limits.
A future CDN deployment would require permission-scoped namespaces, authenticated manifests, signed indexes, retention and rollback tests.
