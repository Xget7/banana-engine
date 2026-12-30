# Compare the engine with recorded Studio results

`npm run parity` plays small scripts in the engine and compares each printed row with the row Roblox Studio printed.
It runs offline with the recorded results and needs no Roblox files.

## Commands

| Command | What it does |
| --- | --- |
| `npm run parity` | Plays every example. |
| `npm run parity -- BE-591` | Plays the examples of a ticket. |
| `npm run parity -- pathfinding-terrain` | Plays one set. |
| `npm run parity -- BE-591 --all` | Prints every different row. |
| `npm run parity -- BE-591 --json` | Prints one JSON object with each block of different rows. |
| `npm run parity -- BE-591 --accept` | Writes lower counts to `parity/known.json`. |

The exit code is 0 when no set has more different rows than `parity/known.json` says, 1 when one does and 2 when a set could not play.
Set `PARITY_RUNNER` to the path of a built `xtask` to skip the Cargo build.

## Files

| Path | Content |
| --- | --- |
| `parity/place.rbxl` | The world a set plays in when it has none of its own |
| `parity/known.json` | How many rows of each set differ today |
| `parity/<ticket>/<set>/cases/` | The scripts, in the layout of the [conformance runner](../../engine/rook/conformance/README.md) |
| `parity/<ticket>/<set>/studio.json` | The Studio version and the rows of two Studio sessions for each script |

Rows are aligned in order with the closer Studio session, and each changed, missing or extra row counts once.
A set that reads worse than its known count plays twice more, and the lowest count is the one reported.
Rows where the two sessions disagree are not repeatable, so a set can be solved with a few of them left.
Say which ones and why in the pull request.

## Add an example

Write a server script that calls `log(...)` for each value and ends with `log("done")` within a minute.
Keep it to local instances: no purchases, web requests, data stores, messages or other people's assets.
Record it twice in a scratch place of Roblox Studio with the [recording steps](../../engine/rook/conformance/README.md#recording-in-studio).
Put the rows of both sessions in `studio.json` with the Studio version, then run the set once with `--accept`.
Without Studio, attach the script to the issue and a maintainer records it.
