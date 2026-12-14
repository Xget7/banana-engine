# Diagnose missing content

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

```sh
bash web/render-lab/private.sh failures jobs1
export TRACE_FAILURES=1 SIM="$PWD/out/render-lab/jobs1"
node web/render-lab/record.mjs small trace-small1
node web/render-lab/record.mjs clearview trace-city1
unset TRACE_FAILURES SIM
```

The private loader emits a marker at the same point it increments FAILED, once per coalesced job.
The key is BLAKE3 over the debug representation of the reference and requested type, comparable within the same source version.
The trace labels resolution versus decode, requested type, Rook failure kind and whether the error explicitly says the request missed the offline replay cache.
It never copies raw error messages or URLs.
The recorder checks the marker count against the cumulative loader count on every packet.
A missing marker or invalid field stops capture.
The frame in the manifest is the first packet reporting completion.
Several jobs may refer to one key.
HTTP requests and dependent instances have different cardinality.

The original captures retain only counters.
New recordings `jobs-small-2` and `jobs-clearview-2` used the same world files, offline relay and private simulation `898cd95d841e6033`.
They are separate generations.
BananaEngine again requested 3165 jobs, with 124 failures across 108 distinct keys.
The old recording had 127 failures.
No attribution of the three-job difference is possible from the old counters.
Both small keys recur in the city, including the audio twice.

| Recorded cause | BananaEngine jobs | Small jobs | Evidence |
| --- | ---: | ---: | --- |
| Offline cache miss | 54 | 0 | 52 Texture(0), 2 Image |
| Forbidden | 53 | 0 | 28 Audio, 22 Texture(0), 2 Mesh, 1 Model |
| Not found | 5 | 2 | 4 Audio and 1 Image in the city, 1 each in small |
| Invalid during decode | 12 | 0 | 11 Mesh, 1 Texture(0) |

Resolve cache gaps separately from access restrictions.
Retain an authorized local sample for each decoder failure before changing the codec.
A complete relay alone cannot establish a clean scene.
No failed job is waived.
