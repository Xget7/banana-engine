# Engine batches

Keep tools on Ubuntu in `scripts/batch/`.
After publication, `check.sh landed` refreshes `/data/runner/evidence/tools/` from the mirror.
Link the runner's `/data/runner/studio/build.sh` and `stop.sh` to their copies in that directory.
Use temporary copies of `page.sh` and `ship.sh` only where the editor runs.

## Author

1. Start from the runner mirror's current `main` and enable the git hooks (`npm run hooks`).
   Run only the [affected tests](testing.md) and wait for your builds to end.
   Cancel a build with `/data/runner/studio/stop.sh "$PWD"` from its checkout and remove only your own scratch files.
2. For frame, input or property work, report release timings before and after on `/data/runner/integrate/clearview.rbxl`.
   For caches or observers, compare CPU time over 100 frames with 2,000 instances and 2,000 writes per frame.
   Stop for review above a 5% increase.
3. Hand over the commit printed as `ready` by the runner's topic push or by `scripts/batch/handoff.sh "$PWD"` for local delivery.
   Include the ticket in a product commit and name the Studio set filters and any unmeasured claims.

## Integrator

1. Group ready commits in the integration checkout and run `batch.sh <name> <filter>...` once before merging.
   It checks the changed area against both `relay-coverage` and `studio/sets` using saved Studio traces.
   `touched.py` adds the sets of `studio/sets` whose scenes use what the changed files implement, so a filter only has to name what it misses.
   Report each collection's counts, exclusions and worse rows separately.
   A row that already differed from Studio counts once however far it moves, so also read `<name>-further.log`, where `drift.py` lists the rows that moved further from Studio than its two sessions are apart.
   The gate ends in `red further` when the mean distance of a set to the closer Studio session grows by more than 30% plus 0.02, and the log marks that set `AWAY`.
   Write the name of a set whose growth is explained in `/data/runner/integrate/<name>-away`.
   `be633-radius` moves that much between two runs of one engine and never stops a batch.
   Fix or explain each one before publishing.
   Continue only when `/data/runner/integrate/<name>-gate` says `ok` with the checked commit.
2. Build the simulation in the graphics checkout with `npm run build:sim` and create `<name>-built` in the integration directory.
   Set `BANANA_RUNNER` to the SSH host, `BANANA_ENGINE` to the editor repository, `CHECKOUT` to a clean checkout with fixtures and `WORK` to the results folder.
   Run `bash page.sh <name> <branch>` and check the three alternating frame rate pairs.
3. After approval, run `bash ship.sh <number> <name> <record.md>` to publish through the mirror and verify the installed page.
   Report the confirmed remote hash and fix or revert regressions from the post-publication `full.sh` run.

Review `/data/runner/integrate/times.tsv` for repeated faults and checks that find only noise.
