# Camera occlusion in the web player

[Hierarchical Z-Buffer Visibility](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/greene93.pdf) combines object and image space rejection.
The [SIGGRAPH GPU-driven pipelines presentation](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf#page=20) motivates rejecting instances before expanding draw lists.
[GPU Gems 2, chapter 6](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful) describes the cost of synchronously waiting on visibility queries.

The web player reuses Rook's bounding hierarchy and builds a CPU coverage grid from the current view.
It has no GPU query dependency or previous-frame visibility cache.
For worlds above 10,000 entries, the camera projects inset rectangles inside opaque blocks onto a 256 × 144 grid.
It excludes blocks that cross the near plane, grow or face the camera in the shader, or fail the camera's size test.
A block can miss a chance to hide a mesh, for example when the block is seen edge-on.

## Proof for a covered tile

Use positive camera depth $w$ in studs, with nearer points having smaller values.
A projected rectangle covers the whole tile centered at $p$ only if every inward edge normal $n$ and edge point $v$ satisfies

$$n \cdot (p-v) > 0.55 (|n_x| + |n_y|).$$

The extrema of a linear function on a square occur at its corners.
Half a tile covers every sample and the extra 0.05 shrinks the trusted area.
On the projected plane, reciprocal depth is affine, $q(p) = 1/w = g \cdot p + b$.
Solve for $g$ from three corners and choose the smallest $q_i - g \cdot p_i$ over all four as the intercept.
The conservative minimum over the tile is $q_{min} = q(p) - 0.55 (|g_x| + |g_y|)$.
For positive finite values, $1/q_{min}$ bounds the farthest intersection.
The farthest vertex also bounds it, including when the reciprocal estimate is unusable.

Keep the smallest proven upper bound per tile and positive infinity for holes.
Each parent takes the maximum of its children.
If a parent includes gaps outside the query, retry the exact touched tiles.
For a mesh with at least 256 full-detail triangles, project all eight corners of its world bounds, expanded for terrain motion.
With positive clip depths, the projected box is inside the screen rectangle of those corners.
Let $d$ be the smallest corner depth and $D$ the maximum blocker bound across the touched tiles.
Reject only when $D + \max(1, 0.0001 d) < d$.
The edge and depth margins are numerical safeguards, not guarantees for arbitrary floating-point inputs.

Apply the test after LOD selection so hidden entries still update their distance history.
Preserve sorted transparency and GUI boundaries.
Depth-biased decals, highlights, on-top draws, other viewport worlds and the sun's shadow pass bypass camera occlusion.
Rebuild the grid every frame so camera cuts and moving doors need no cache invalidation.

## Verification

See the [matched 72-view test](../../web/render-lab/visibility/README.md#camera-occlusion) to isolate occlusion from frustum rejection.
The older comparison below also changes dense mesh frustum tests, including those in the shadow pass.

The ordinary web build enables hierarchical visibility and the tiled transparency shader.
Explicit experiment flags in `graphics-check.sh` start from the original control so single-feature tests stay independent.
The commands below reproduce the older flat grid trial.
Use fresh labels and a quiet host with the [offline replay fixtures](../web-render-loop.md) from the repository root.

```sh
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/base-new
VISIBILITY=1 REPLAY=1 bash web/graphics-check.sh ../out/render-lab/visibility-new
VISIBILITY=1 REJECT_EARLY=1 node web/render-lab/bench.mjs clearview visibility-report base-new visibility-new
```

The report separates the number of removed triangles from equality of camera, scene, settings and exact RGBA at frames 0, 35 and 71.
This diagnostic cannot approve a build or relax the ordinary comparison.
See [the measured limitations](interactive.md#visibility-results).

## Matched replay results

On Apple Metal, the `cover02-images` run used recording `bananaengine-raw` (manifest SHA-256 prefix `3c2066263b54`).
The frustum control (`26a6de1cc3ff`) averaged 12,718,779 submitted main triangles.
The hierarchical build (`9c764bb566ef`) averaged 9,348,819, saving 26.50% overall and 18.08% to 40.16% per view.
It rejected an average of 1,648 instance slots per view.
All 72 final RGBA hashes and shadow triangle counts matched the control and repeat at 1280 × 812 with 4× MSAA.
The tape had 110 failed content jobs out of 3,165.
These counts describe submitted geometry for this recording only.
They do not measure saved downloads, memory or fragment shader invocations.

The private adaptive walk (`clearview-cover02-player-20261215-123440-walk-1`) moved 17.23 studs along Z and averaged 6.42 draws per second at half scale.
The last sample rejected 2,048 slots and submitted 14,416,193 main triangles.
This separate live session had 98 failed jobs and no paired live control.

The clean `cover02-repeat` replay ran frustum, culling, culling and frustum in four fresh tabs.
Median wall times were 99.8, 99.3, 99.0 and 100.6 ms respectively.
Median CPU submission times were 4.7, 5.9, 6.0 and 4.9 ms.
This small wall time difference and higher submission cost do not establish a gameplay speedup.
The first timing series had competing browser activity and was discarded.

## Player settings

The `active01-images` run repeated the 72 views without a baked mesh bank.
It used the original renderer, hierarchical visibility, visibility with the [tiled shader](bananaengine-transparency.md#fragment-shading), then the original renderer again.
All four runs had identical RGBA at every step and the same 110 failed jobs.
The original averaged 20,535,510 main triangles, compared with 9,348,819 for each candidate.
That 54.47% reduction includes individual frustum tests for dense meshes.
Those tests also reduced shadow submissions from 10,341,575 to 2,056,428 on average.
The camera depth grid never rejects a shadow caster.
Both candidates had the same geometry counts and averaged 1,648 rejected camera slots per frame.
The recording remains diagnostic because of the missing content.

Use fresh labels to reproduce the comparison and time the player at spawn.

```sh
bash web/render-lab/private.sh settled old
HIERARCHY=1 bash web/render-lab/private.sh control depth old
HIERARCHY=1 TILED=1 bash web/render-lab/private.sh control combined old
IMAGES=1 node web/render-lab/bench.mjs bananaengine-raw player-images old depth combined
bash web/graphics-check.sh "$PWD/out/render-lab/current-player/player"
export DRAW="$PWD/out/render-lab/current-player/player"
node web/render-lab/live-passes.mjs current-materials materials
node web/render-lab/live-passes.mjs current-tiled tiled
bash web/render-lab/visibility/live.sh current player walk
```

The adaptive walk with the ordinary renderer (`active02-player-20261215-130040-walk`) moved 18.55 studs along Z.
It averaged 9.94 draws per second over 143 intervals, with 4× MSAA, scene scale 0.50 and LOD scale 0.70.
The final sample rejected 2,106 slots.
This instrumented walk had 103 failed jobs and no matched control.

## Fragment cost after culling

In `active04-materials` the disposable player alternated the normal frame with a flat fragment output for one pipeline at a time.
It used 12 pairs per pipeline in both orders at 640 × 407 with 4× MSAA, after ten seconds of stable requests.
The camera position, scales and targeted draw counts matched.
The table shows the median within-pair change in WebGPU main-pass timestamps.

| Pipeline replaced | Indexed draws | Median saving | Faster pairs |
| --- | ---: | ---: | ---: |
| Opaque | 1,488 | 17.43 ms | 11/12 |
| General transparent | 1,543 | 21.95 ms | 12/12 |
| Tiled transparent | 913 | 27.53 ms | 12/12 |

Flat color changes the image and can eliminate vertex outputs and texture reads.
These differences cannot be added or treated as available speedups.
The player keeps full shading, depth and blending.

The separate `active04-tiled` run compared the actual specialized shader against the general shader on the same 913 tiled draws.
Median main-pass time was 246.22 ms with the general shader and 151.26 ms with specialization.
The specialized shader won all 24 pairs with a median paired saving of 90.31 ms.
Both live probes had 103 failed jobs.
Absolute times varied substantially between sessions, so compare only within each pair.
Trials that overlapped other headless browsers were discarded.
These timings exclude simulation, other passes and presentation.
