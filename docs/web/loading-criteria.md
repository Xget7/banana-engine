# Original web loading acceptance criteria

Historical baseline `0b227e8`, 2026-12-14.
The [decision and measurements](../web-load-results.md) close this experiment.
Use the [current lab setup](setup.md) for new work.

| Stage | Required evidence |
| --- | --- |
| Instrumentation | Count unique accepted, completed and failed jobs. Separate resolution, conversion, I/O wait, simulation, CPU submission and draw costs. Distinguish first WebGPU submission, settlement and dismissal. Require stable empty queues after chained work plus a subsequent frame. Cover zero jobs, late arrivals, reactivation, errors and single dismissal. A timer cannot establish readiness. |
| Parallel conversion | One simulation and one GPU owner. Bound jobs and bytes by memory, logical cores, focus and frame pressure. Show identical output to serial decoding, overlap on two distinct workers, serial fallback on failure, focus loss and recovery. |
| Version reuse | Keep direct cold loading. Verify deferred packing, immutable blocks, deduplication, atomic publication, corruption fallback, concurrent reads, a repeat opening and isolation between two versions. Exclude secrets, personalized content and failures. |
| Integration | Hold world, binaries, hardware and relay cache fixed within comparisons. Record first frame, ready time, bytes, failures, queues, workers, p95 frame intervals and drawing evidence for a small place and Clearview. Check object preservation. |

Promotion required a reduction of at least 20% in median time to ready over three warm-relay runs per mode on Clearview, no additional losses and at most 10% regression in steady p95 frame time.
Keep the experimental options disabled by default if any condition fails.
