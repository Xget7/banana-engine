# Full suite timing and validation

Part of the [December 2026 measurements](../web-render-diagnostics.md).
Run commands from the repository root with fresh labels in a private lab.

`suite.mjs` runs both existing tiers of `web/check.mjs` in a private snapshot.
It uses the existing JOBS scheduler for the 23 correctness cases, including both input variants of jump, the car place and both car model formats.
The four tests sound, look, perf and load always run one at a time after correctness.
No scripted input, frame count, audio interval, assertion, screenshot or browser profile is reused.
Each run keeps both logs and the screenshots.
JOBS normally prints just the first line of each worker.
A Node diagnostics channel listener in the parent also saves each worker's complete stdout and status, including the existing known script errors.
The wrapper checks the 23 worker reports against the printed results.
The comparison also verifies the multiset of known script errors across both tiers.
A missing worker, missing car model format or nonzero worker exit fails the suite.
Use Node 26.13.0 as measured here.
The listener requires the child_process channel.
The stricter report rejects a missing test, skip, duplicate, wrong tier, nonzero exit, wrong tally or competing browser.
It still runs the timed tier if correctness fails.
Keep the local car assets, packages and warm relay available.
Fixture links and relay cache are shared.
Each case gets the original network policy, including the user lookup.
The wrapper removes the Open Cloud key.

```sh
node web/render-lab/suite.mjs serial1 1
node web/render-lab/suite.mjs parallel1 4 serial1
node web/render-lab/suite.mjs parallel2 4 serial1
node web/render-lab/suite-report.mjs serial1 parallel1 parallel2
```

The comparison checks executable inputs byte for byte, compares screenshot names and reconstructs both verdicts from the logs.
The wrapper verifies the copied source digest against the saved reference and hashes the shared default place, car and model inputs before and after each run.
It never trusts a prior pass as evidence that the current run passed.
Check reporter sensitivity with `node --test web/render-lab/suite.test.mjs`.
It runs the actual check script in a disposable directory, both with one worker and with four.
The car place is absent and the second round removes the increment of the offline relay miss counter.
All upstream responses in this test come from the repository's local stand-in.
The first run on this host already had a warm OS and relay cache.
Totals include snapshot preparation, waiting for idle, child startup, both tiers and the verdict.
A suite timing never includes a skipped fixture as a success.

`serial-a1` is the serial reference.
Two preliminary parallel timings are excluded.
`parallel-b1` saw an external browser during the timed tier and used a slightly different source snapshot.
`parallel-b4` saw one during correctness.
Both reported all 27 cases passing.
Subsequent overlap reports preserve the sampling times and process IDs without recording command lines.
The serial reference predates automatic browser monitoring and per-fixture hashing.
It used the same local fixture paths, whose modification times predate all trials.
The harness cannot prove there was no other activity during that reference.
The parallel runs use a byte-verified copy of its snapshot (`a14bda4685805e88`).
These numbers apply to that copy, prior to subsequent shared changes to the CLI and test environment.

| Full run in seconds | Snapshot | Correctness | Timed | Idle checks and bookkeeping | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| serial-a1, one worker | 0.121 | 235.530 | 43.545 | 0.001 | 279.196 |
| parallel-b3, first valid four-worker run | 0.093 | 72.752 | 43.437 | 0.062 | 116.344 |
| parallel-b5, repeat | 0.097 | 71.642 | 43.279 | 0.060 | 115.078 |

Use four correctness workers in the lab by default.
The full run was 58.3% and 58.8% shorter on this machine.
The scheduler overlaps independent waits in the correctness cases.
Most of the remaining time is still actual game playback.
The normal shared runner's defaults are unchanged.
These are two repeats against one warm serial reference.
Cold-machine behavior and a distribution of serial timings remain unmeasured.

`node web/render-lab/suite-report.mjs serial-a1 parallel-b3 parallel-b5` produced `out/render-lab/suite-verified.json`.
The 78 runnable inputs matched, each run passed the same 27 cases with no skips, and each retained 29 screenshot names and the same 32 known script diagnostics.
The screenshot comparison checks presence, leaving image assertions to the original tests.
All three runs played 119,200 audio frames and passed the 600-step look test.
All 249 mutated verdicts were rejected, covering removal, failure and skip for every case and both partial model inputs for each log.
The live negative control in `suite.test.mjs` also classified both missing car cases as skipped and caught the broken replay counter with one and four workers.
The timings cover the entire browser suite, independently of the render comparison and Node regression tests.
No replay preflight or abbreviated comparison contributes to the suite speedup.
