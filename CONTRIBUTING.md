# Contribute to Banana Engine

These steps are the same for a person and for a coding agent.
Each one ends with a result you can check.
Playing a place, Roblox Studio and a Roblox account are not needed to fix a difference with Studio.

## 1. Prepare

Install Git, [rustup](https://rustup.rs), Node.js 24.12 or newer and a C++ compiler.
On Ubuntu also run `sudo apt-get install -y clang libasound2-dev libudev-dev`.

```sh
git clone https://github.com/Xget7/banana-engine.git
cd banana-engine
npm ci
npm run parity -- BE-591
```

The last command builds the headless runner and plays one example.
You are ready when each set prints a line like this one.

```
same   BE-591/pathfinding-terrain: 20 of 107 rows differ, known 20
```

## 2. Choose an issue

Every [issue labelled parity](https://github.com/Xget7/banana-engine/issues?q=is%3Aissue+is%3Aopen+label%3Aparity) names a ticket such as BE-591 and has a folder of the same name under [parity](parity).
Comment on the issue before you start, so two people do not solve it twice.
For something new, open an issue first with a script, what Studio prints and what the engine prints.

## 3. Reproduce it

```sh
npm run parity -- BE-591 --all
```

Rows marked `studio` were recorded in Roblox Studio and rows marked `engine` are what this checkout does.
Add `--json` for output a program can read.
[How the examples work](docs/contributing/parity.md) explains the files.

## 4. Find the rule

Read the script of the example, the rows on both sides and the page of that feature in the [behavior reference](engine/rook/docs/README.md).
[Where things live](engine/rook/CONTRIBUTING.md#where-things-live) maps each feature to its files.
Write down the rule that explains every row before changing code.
A rule that explains only some rows is worth a comment on the issue.

## 5. Change the engine

1. Add a test beside the module that fails for the reason in the issue.
2. Change the engine until it passes.
3. Update the page of the feature with the rule and the example that shows it.

These changes are refused:

- a branch on the name, position or script of an example;
- an edit to `cases/` or `studio.json` of an existing example;
- a higher number in `parity/known.json`;
- code or assets taken from Roblox, or from a decompiled or leaked file;
- code comments, which the checks reject.

## 6. Verify it

Run each command from the root and compare its result.

| Command | Expected result |
| --- | --- |
| `npm run parity` | No line starts with `WORSE`, and the sets of your issue start with `better`. |
| `npm run fast -- test --base origin/main` | Every test of the changed files passes. |
| `(cd engine/rook && cargo fmt --all && cargo clippy --workspace --all-targets --locked -- -D warnings)` | No warning. |
| `npm run check` | Exit code 0. |

Then record the lower counts and commit them with the fix.

```sh
npm run parity -- BE-591 --accept
```

Changes to the player, the renderer or frame time need the [checks of their area](docs/contributing/testing.md) too.

## 7. Open the pull request

Name the ticket in the commit, for example `BE-591 Put the waypoints of a smooth slope where Studio does`.
For an issue without a BE number, name it as `#123`.
Commit the message alone, without trailers.
Check the branch as the pull request does.

```sh
bash scripts/batch/handoff.sh --quick . origin/main
```

It ends with `ready` and the commit.
In the pull request give the rule, the counts before and after, the commands you ran and what you did not check.
The checks repeat the examples, and a maintainer compares the change with Studio over the full collection before merging.

By sending a pull request you agree to license your contribution under the [Apache License 2.0](LICENSE).
