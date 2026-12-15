# World loading and resource versions

The [December loading trial](../web-load-results.md) retained serial loading as the default.
Use the [original criteria](loading-criteria.md) to interpret the result.
The [world pack guide](world-packs.md) describes the optional local cache.

| Owner | Input | Output and failure handling |
| --- | --- | --- |
| Local relay | World byte hash, format version and content request | Direct response on a cold start, invalid index or unavailable block. Compression runs off the critical path. |
| Decode workers | Eligible assets, byte budget and ordered job IDs | Transfer buffers back to the simulation. Bound queued input, pending output and active work. Use the serial decoder on failure. |
| Simulation | Completed jobs and pending requests | Apply results in engine order. Preserve one DataModel and the [MessagePack interface](../../web/wire.rs). |
| Renderer | Scene deltas and view state | Apply every delta. Measure CPU submission and GPU completion separately. Limit queued work when completion falls behind. |

A visible, unfocused tab still draws.
A hidden tab can suspend rendering.
Bound the backlog and cap catch-up work when it resumes.
Track compressed bytes, decoded buffers, codec scratch space, WASM copies and resident textures separately.
For production, reserve decoded output capacity before allocating large images.
Validate pixel content and orientation before changing compression, resolution or level of detail.

## Version ownership

| Identity | Invalidation rule |
| --- | --- |
| Editable world revision | An edit or undo invalidates dependent reads and pending previews. Drop late results from superseded revisions. |
| File SHA-256 | Any byte change selects a new manifest, even when the decoded scene is equivalent. |
| Content hash and representation | Reuse identical asset bytes. Invalidate derived variants on format, decoder or source changes. A mutable URL cannot identify a version. |

A color-only edit should reuse unchanged meshes and textures.
Test that a stale decode cannot resurrect an object after undo.
See the [harness specification](https://github.com/Xget7/banana-harness/blob/d619fccdae17eea7aa22c708dce49c99b46c7387/docs/banana-harness.md) for the proposed transaction boundaries.
