# Visibility experiment

[Hierarchical Z-Buffer Visibility](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/greene93.pdf) combines object and image space rejection.
The [SIGGRAPH GPU-driven pipelines presentation](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf#page=20) motivates rejecting instances before expanding draw lists.
[GPU Gems 2, chapter 6](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful) describes the cost of synchronously waiting on visibility queries.

This prototype reuses Rook's bounding hierarchy and uses one CPU coverage grid, rebuilt from the current view.
It has no GPU query dependency or previous-frame visibility cache.
In worlds above 10,000 entries, inset rectangles from opaque blocks write the farthest blocker depth only into completely covered cells.
A mesh with at least 256 triangles can be skipped if its expanded box lies behind every touched cell.
Unknown coverage keeps the draw.
The sun uses its own frustum without camera occlusion.
The filter preserves contiguous source ranges and never reorders transparent draws across world GUI.
On-top geometry and highlight masks bypass it.

The feature stays off in the normal build.
Use fresh labels and a quiet host with the [offline replay fixtures](../web-render-loop.md) from the repository root.

```sh
REPLAY=1 bash web/graphics-check.sh ../out/render-lab/base-new
VISIBILITY=1 REPLAY=1 bash web/graphics-check.sh ../out/render-lab/visibility-new
VISIBILITY=1 REJECT_EARLY=1 node web/render-lab/bench.mjs clearview visibility-report base-new visibility-new
```

The report separates the number of removed triangles from equality of camera, scene, settings and exact RGBA at frames 0, 35 and 71.
This diagnostic cannot approve a build or relax the ordinary comparison.
See [the measured limitations](interactive.md#visibility-results).
