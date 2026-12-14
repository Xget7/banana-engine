# BananaEngine at 60 FPS

Follow-up to [GPU-003 and GPU-004](../tickets/GPU.md), 14 December 2026.
**Held.**
The target is a new presented frame every 16.67 ms.
These measurements use fixed-input WebGPU replays at 1280 × 812 with 4× MSAA.
Each timed run serializes work through a queue fence and excludes three image checkpoints.
Its wall time measures latency, not the display rate of a pipelined game.
The recording still has 127 failed content jobs.
All builds were private.

## Does the picture match?

The untimed image mode hashes the complete RGBA buffer of every frame after 12 warmup frames.
It checks 72 camera positions, scene and lighting metadata, quality settings and particles.
It reports triangle counts separately so invisible work can be evaluated.
Each series ends with a repeat of its first binary.
An unstable control blocks a claim of equal output even if a candidate matches one control.
Matching this path cannot guarantee every possible camera or a complete world.

The ordinary M4 Pro control changed on frame 17 and the revised light index also differed on frame 28.
The RTX 2060 control differed on 17 of 72 frames.
The renderer normally spends up to 1 ms on marking newly exposed voxel regions and keeps the old lighting volume until the work finishes.
That schedule depends on CPU time.
The private `settled` patch finishes marking before capture.
Use it only for images because it changes the distribution of work between frames.

With settled lighting the two Mac controls matched on all 72 frames.
The revised light index, hierarchical visibility, and visibility plus shader specialization all matched the control at every pixel.
Only the two visibility builds changed submitted triangle counts.
The RTX controls also matched once lighting was settled.
The revised light index, hierarchical visibility and visibility with direct indexed calls each matched all 72 frames.
This isolates the effect of finishing the lighting work on the recorded path.
It does not prove the same scheduling or quality in live gameplay.
The normal renderer keeps its time budget.

## Where the lighting time went

A light can move eight studs before its index changes.
The first experiment kept a cell when the padded light sphere touched its outer faces.
The revision tests the box enclosing just the possible voxel centers, two studs inside those faces, with the same floating point margin and motion allowance.
Its unit tests cover both faces, negative coordinates, tangency, multiple cell sizes and contributing light order.

| Index | Stored references | M4 Pro fill ms | RTX 2060 fill ms |
| --- | ---: | ---: | ---: |
| Original boxes | 199,287 | 0.852 | 0.871 |
| Padded spheres | 130,658 | 0.786 | 0.809 |
| Sample bounds | 110,794 | 0.786 | 0.899 |

The GPU probe timestamps the compute pass labeled `rook light volume fill`.
It also counts allocations of the light entry buffer after warmup.
There were zero rebuilds in the timed windows.
The Mac compared 65 frames with valid fill timestamps across six tabs in forward and reverse order.
The RTX compared 15 common frames across four tabs with controls at both ends.
The figures are medians of each tab's median on that intersection.
The same frame index can still update different tiles under the CPU budget.
The new lists saved 44.4% of references (353,972 bytes of 32-bit entries), with no consistent time saving.
Keep the default index.

## RTX 2060 submission and rendering

Chrome 159 on Linux used WebGPU over Vulkan on a Ryzen 5 2600.
NVIDIA's driver reported a GeForce RTX 2060 with 6 GiB and driver 595.99.02.
During the locked test session, 1,184 samples of `nvidia-smi` at approximately 500 ms intervals reached 1,875 MHz graphics clock, 58% GPU utilization, 78.18 W, 55 °C and 2,932 MiB of used memory.
These are independent device-wide maxima across loading, probes, image checks and timings.
The private telemetry file is `out/cluster2/probe1.csv`.
Use [WebGPU timestamp queries](https://www.w3.org/TR/webgpu/#timestamp) to time individual passes and [NVIDIA telemetry](https://docs.nvidia.com/deploy/nvidia-smi/index.html) for device context.
GPU utilization over a sample interval includes idle time between frames.
It does not measure an individual pass.

| Instrumented tab | CPU submission ms | Main GPU ms | Sun GPU ms | Indexed calls |
| --- | ---: | ---: | ---: | ---: |
| Opening control | 25.7 | 16.57 | 3.49 | 4,711 |
| Direct calls | 23.4 | 15.32 | 3.26 | 4,711 |
| Hierarchical visibility | 21.6 | 17.65 | 1.86 | 4,640 |
| Visibility and direct calls | 21.6 | 13.08 | 0.96 | 4,640 |
| Closing control | 25.8 | 16.21 | 3.23 | 4,711 |

These are medians from separate instrumented tabs.
Do not sum the pass times, which can overlap.
The browser expanded multi-draw into individual indirect calls.
Using direct indexed draws kept the same indexed call count and avoided the indirect argument upload.
The CPU submission interval includes packet application, command recording and any driver waits.
It exceeded the entire frame budget even when the main GPU pass fit.

In a separate uninstrumented screen, each build ran twice in mirrored order.

| Build | Two tab medians (ms) | Median (ms) | p95 (ms) | Submit (ms) |
| --- | --- | ---: | ---: | ---: |
| Control | 52.7, 51.9 | 52.30 | 64.75 | 22.20 |
| Hierarchical visibility | 54.8, 46.7 | 50.75 | 66.10 | 19.30 |
| Visibility and direct calls | 44.6, 45.5 | 45.05 | 58.15 | 18.65 |

The combination cut median latency by 13.9% and p95 by 10.2% against the two controls.
The 138 measured frames for that combination all took longer than 16.67 ms.
This is a promising screening result on one machine.
Before considering deployment, measure the CPU cost of recording thousands of draws and repeat in live gameplay with complete content.
The two timing controls also differed at checkpoint 71.
A settled comparison isolates the rendering changes without accepting that drift.

## How far can mesh LOD go?

The control here is hierarchical visibility plus shader specialization on the M4 Pro.
The angular trial brings transitions closer for small projected bounds beyond 32 studs while respecting the mesh's allowed levels.
The coarsest trial selects the last allowed level for every eligible object to test the limit of that policy.
The footprint trial additionally lets distant Automatic meshes use Performance levels below about 65 pixels of projected diagonal at the reference field of view.
All retain explicit Precise choices.

| Trial | Tab medians (ms) | Frame 71 triangles | Frames with different pixels out of 72 |
| --- | ---: | ---: | ---: |
| Control | 76.0, 76.4 | 11,696,598 | 0 |
| Angular | 67.2, 65.4 | 11,696,473 | 0 |
| Coarsest allowed | 65.1, 71.6 | 11,291,256 | 72 |
| Fresh control | 86.1, 68.1 | 11,696,598 | 0 |
| Footprint | 114.3, 98.2 | 10,312,279 | 72 |

Images use settled lighting, timing uses the ordinary lighting budget.
The angular trial saved just 125 triangles at frame 71.
This does not explain its timing difference, so repeat before attributing any gain to LOD.
Coarsest allowed saved 3.5% but changed 48,448 pixels at the last timing checkpoint.
Footprint saved 11.8% but lost both timing comparisons and changed 1,602 pixels at the last checkpoint.
Its control varied by more than the 15% stability allowance.
Do not promote either quality tradeoff.

### Which geometry is left?

At frames 0, 35 and 71 the census counted 6,000,612, 6,487,306 and 6,277,509 submitted triangles respectively from meshes with only one stored level.
That is 52%, 68% and 54% of the main pass.
At frame 71 the counts by pass were 8,930,226 opaque, 1,545,659 image layer, 1,197,961 transparent and 22,752 glass triangles.
Counts include repeated draws and free instance slots.
Additional work needs to target the costliest single-level meshes and respect seams, normals, UVs and authored fidelity.
Moving the distance thresholds cannot create missing index buffers.

In a separate one-run diagnostic the same renderer took 66.4 ms at full size, 57.1 ms at 640 × 406, and 2.3 ms to apply packets with drawing disabled.
The half-size test cuts the scene pixel count by 75% and does not preserve the picture.
Even a hypothetical zero-cost upscaler on that input would miss the budget in this test.
The diagnostic requested replication.
Two earlier series were excluded because another browser overlapped a tab.
The first footprint trial stalled before emitting a sample and was restarted.

## Reproduce

Use the [private replay setup](../web-render-loop.md) with the same BananaEngine recording and fresh labels.
The earlier padded-sphere renderer is the sealed `final6-clusters` from the original [strategy run](../tickets/GPU.md#reproduce) at `f6080ec`.
Keep benchmarks on one idle GPU and alternate run order.
Run the following in Bash from the project root.

```bash
bash web/render-lab/private.sh control original
CLUSTERS=1 bash web/render-lab/private.sh control voxel original
HIERARCHY=1 bash web/render-lab/private.sh control visibility original
HIERARCHY=1 bash web/render-lab/private.sh direct direct-visible original
SCREEN=1 node web/render-lab/bench.mjs clearview commands original visibility direct-visible direct-visible visibility original
i=0
for arm in original voxel original; do
  i=$((i+1))
  PASS_PROBE=intact node web/render-lab/bench.mjs clearview "fill$i" "$arm"
done
node web/render-lab/lighting.mjs out/render-lab/fill{1,2,3}.json
bash web/render-lab/private.sh settled steady original
CLUSTERS=1 bash web/render-lab/private.sh control steady-voxel steady
HIERARCHY=1 bash web/render-lab/private.sh direct steady-direct steady
IMAGES=1 node web/render-lab/bench.mjs clearview check-light steady steady-voxel steady-direct
for arm in control angular coarsest footprint census; do
  HIERARCHY=1 MAPLESS=1 bash web/render-lab/private.sh "$arm" "mesh-$arm" original
done
SCREEN=1 node web/render-lab/bench.mjs clearview ranges mesh-{control,angular,coarsest,coarsest,angular,control}
SCREEN=1 node web/render-lab/bench.mjs clearview sizes mesh-{control,footprint,footprint,control}
node web/render-lab/bench.mjs clearview costs mesh-census
for arm in control angular coarsest footprint; do
  HIERARCHY=1 MAPLESS=1 bash web/render-lab/private.sh "$arm" "image-$arm" steady
done
IMAGES=1 node web/render-lab/bench.mjs clearview check-lod image-{control,angular,coarsest,footprint}
```

The private reports under `out/render-lab` include `lc-mac-images`, `lc-mac-steady`, `lc-bounds2`, `lc-lod-times`, `lc-lod-settled`, `lc-foot-repeat`, `lc-foot-sweep`, `lc-nv-times`, `lc-nv-images`, `lc-nv-steady` and `lc-nv-direct-steady`.
The census writes five rows of triangle counts in checkpoint stats.
Rows are opaque, image layers, transparent, glass and other.
Columns count single-level meshes, meshes using their last level and meshes with another stored level.
A stored level can be unavailable to a particular instance under its authored fidelity.
