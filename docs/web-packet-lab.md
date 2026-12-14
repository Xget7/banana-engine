# Measuring the simulation to renderer boundary

BananaEngine's recorded game steps marked 39 of 1,899 lights dirty per frame in the measured window.
The worker still encoded the entire light list every time.
A moved entry also carried its material, textures and every other appearance field.
The worker and renderer run in different WASM modules and pass MessagePack through a transferable buffer.

## Private experiment

The prototype lives in [web/checks/packets](../web/checks/packets).
It changes only build copies under the ignored `out/packet-lab` directory.
The shared engine, browser assets and running server keep the original protocol.

- [The scene delta](../web/checks/packets/delta.rs) uses the existing ordered movement journal, stores position and rotation as the original floats, and copies the prior appearance on receive.
  A frame that both moves and restyles a part keeps full entries.
  Unknown slots, unexpected ordering and new scenes keep full entries too.
- The light delta reuses the changed index list, including duplicates.
  A full scene, changed list length, dense list or invalid journal index keeps all light data.
  The receiver rebuilds the complete list for Rook, so the renderer and shadow passes receive their normal inputs.
- [The codec](../web/checks/packets/codec.rs) wraps the normal packet and the sparse data with a version and sequence number.
  The new receiver also accepts a stream from an old worker.
  The reverse direction requires a new receiver first.
  A wrong version, duplicate, gap, mixed stream or missing base produces an error.
  There is no automatic recovery in this prototype.
  Restart the pair together after an error.
- The journal is a trusted internal contract.
  Sequence numbers detect ordering errors within a session.
  They do not authenticate the base scene or protect against a corrupted journal.
  Never reuse a receiver across worlds.

## Reproduce locally

Use the same offline Rust dependencies, toolchains and local recordings as the [render lab](web-render-loop.md).
Run from the repository root.
The first command builds the Node WASM probe and runs the synthetic cases without a browser.
Use fresh report and pair names because identities are immutable.

```sh
bash web/checks/packets/build.sh
node web/checks/packets/bench.mjs small run1-small
node web/checks/packets/bench.mjs clearview run1-city
node web/checks/packets/bench.mjs jobs-small-2 run1-small-holdout
node web/checks/packets/bench.mjs jobs-clearview-2 run1-city-holdout
bash web/checks/packets/build.sh test-pair
node web/checks/packets/smoke.mjs test-pair
```

The two holdouts are independent recordings of the same worlds from the content diagnostic.
The full tape check decompresses each packet, verifies its recorded SHA-256 and length, and loads the same typed packet for both arms.
It alternates execution order on successive frames.
After each round trip the harness serializes both decoded packets into the original format and checks byte equality before advancing the scene.
All setup and warm-up packets must pass even though timings include only the final 72 steps.
A mismatched packet aborts with its index.
The timing includes packing, encoding, decoding, reconstruction and the WASM calls in Node.
It excludes reading the recording, building the scene in the simulation, the browser transfer, the final equality check and drawing.
The Emscripten sender is compiled separately from the WASM microbenchmark.
The byte counts measure local worker traffic and exclude network requests.

The [synthetic tests](../web/checks/packets/cases.rs) cover growth, swap removal, duplicate indices, overlapping movement and appearance changes, signed zero, full resets, empty steps and invalid streams.
The [integration test](../web/checks/packets/smoke.mjs) runs the installed and private Emscripten senders on a local baseplate with 64 lights.
It moves one part, changes brightness and appearance, then removes another lamp.
It verifies all 32 decoded frames and the expected light count through a separate WASM instance of the private receiver.
External content is offline in this test, so avatar and sky resources can be missing.

## Release boundary

The local screening result requires a smaller measured window, lower median codec time and no more than 5% p95 regression.
It only identifies candidates for gameplay profiling.
The recordings contain failed content jobs.
Neither a green codec comparison nor the synthetic scene certifies complete content, images, memory, sustained frame rate or load time.
A fresh private gameplay run should compare packet sizes, CPU step and submit time, peak memory and exact images against the same source build with the codec disabled.
Run the full correctness and timed suites separately with a quiet GPU before considering any installation.

```sh
pair="$PWD/out/packet-lab/test-pair"
env -u ROBLOX_OPEN_CLOUD_API_KEY SIM="$pair" DRAW="$pair/draw" node web/check.mjs --tier correct
env -u ROBLOX_OPEN_CLOUD_API_KEY SIM="$pair" DRAW="$pair/draw" node web/check.mjs --tier timed
```

## Results on the M4 Pro

The four local reports `out/packet-lab/verified-*.json` share WASM probe hash prefix `c93257135f`.
All 2,528 packets matched the reference after decoding and re-encoding.
Each row reports a 72-step window, with median and p95 in milliseconds for the combined encoder and decoder.

| Tape | Checked packets | Bytes before | Bytes after | Median before | Median after | p95 before | p95 after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| small | 143 | 748,977 | 151,953 | 0.056 | 0.011 | 0.060 | 0.015 |
| jobs-small-2 | 144 | 748,977 | 151,954 | 0.056 | 0.010 | 0.060 | 0.015 |
| clearview | 1,118 | 48,472,910 | 27,252,134 | 2.337 | 1.184 | 2.677 | 1.513 |
| jobs-clearview-2 | 1,123 | 41,791,026 | 20,597,175 | 2.368 | 1.207 | 2.752 | 1.589 |

Counting the entire BananaEngine recordings including loading, the traffic reduction was about 10.1% on both.
The window had much larger savings because startup still carries the actual textures and meshes.
The small-world tapes had two failed content jobs each and the BananaEngine tapes had 127 and 124.
The baseplate smoke test sent 207,586 bytes across its 32 frames compared with 384,246 for the installed sender.
The isolated browser pair is in `out/packet-lab/pair1`.
The private WebGPU renderer built and passed its WASM export check.
Browser presentation, image equivalence and FPS with this pair remain unverified.
