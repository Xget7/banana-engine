# Engine batches

A batch carries checked engine commits to `main` and to the editor.
The tools are in `scripts/batch/` and run on the Ubuntu runner from `/data/runner/evidence/tools`, where `check.sh landed` copies them from `main` after each batch.
`page.sh` and `ship.sh` drive the editor, so the Mac runs them from a temporary copy.

## Steps

1. The author runs `handoff.sh <checkout>` and hands over the hash it prints as `ready`.
2. Put the commits on `main` in `agents/solids` and run `batch.sh <name> <Studio set>...`.
   Done when `/data/runner/integrate/<name>-gate` starts with `ok`.
3. Build the page in `agents/shadows` with `npm run build:sim` and create `<name>-built`.
   On the Mac, run `page.sh <name> <branch>` until it prints `ok page`.
4. On the Mac, run `ship.sh <batch number> <name> <record.md>`.
   It publishes, installs, checks the installed page and plays the whole Studio collection with `full.sh`.
   Fix or revert what the collection names as worse.

`page.sh` and `ship.sh` read `BANANA_RUNNER`, the ssh name of the runner, `BANANA_ENGINE`, this repository on the Mac, `CHECKOUT`, a clean worktree with its fixtures, and `WORK`, the folder of the results.

## Why each check runs

| Check | When | Reason |
| --- | --- | --- |
| Tests, format and lint of the changed crates | Every batch | They found real faults |
| Saved Studio sets of the tickets and the area | Every batch | They found real regressions |
| `check.mjs --tier correct` on the built page | Every batch | It found real faults |
| Frame rate in three alternating pairs | Every batch | One run varies by 15 fps on a busy Mac |
| Two native clients | Replication changes | 58 of 59 runs were identical |
| `hosting::scale`, on a quiet machine | Hosting and replication changes | Its only failures were load; waiting took 106 minutes in 47 batches |
| Whole Studio collection | After publishing | It took 11 to 35 minutes a batch, and batches 40 to 80 only found noise |

`/data/runner/integrate/times.tsv` records the time and the red step of each batch.
Read it every few batches.
Give a fault that appears twice its own check in these tools, and drop a check that finds only noise.
