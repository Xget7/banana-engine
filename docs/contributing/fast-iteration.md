# Iterate quickly

Use these commands while editing, then run the [verification for your area](testing.md) before finishing.

| Edit | Command |
| --- | --- |
| Rook or a tested script | `npm run fast -- test` |
| One file | `npm run fast -- test engine/rook/crates/rook-physics/src/fluid.rs` |
| Everything since a commit | `npm run fast -- test --base origin/main` |
| Every library test of the touched crates | `npm run fast -- test --crate` |
| The simulation in a tab | `npm run fast -- wasm` |

`plan` in place of `test` prints the commands without running them.

## What the selector runs

Without file arguments the selector reads modified and untracked files from Git.
A Rook module runs its inline tests and the tests under `src/tests/` named after it or its closest parent topic.
If no test matches, or a manifest or a crate root changed, it runs the library tests of that crate.
It never runs the crates that depend on the one you changed.
After changing a public interface or a behavior another crate relies on, run that crate too, such as `cargo test -p rook-lua --lib` for physics.
A path without a known test is reported, and a run that selects nothing fails.

## Fast simulation build

`wasm` runs `FAST=1 web/build.sh` with the `fast` Cargo profile and writes to `out/fast-sim`, or the directory you name.
It keeps incremental state, links without `wasm-opt` and compresses with gzip level 1.
Serve it with [SIM set to the output directory](../web/setup.md#build-locally).
Do not publish it or measure frame times with it.
The ordinary build keeps its release profile, `-O3` link and gzip level 9.

## Keep builds incremental

- Leave `CARGO_INCREMENTAL` unset.
  The selector removes it from its environment because a value of `0` recompiles the whole changed crate.
  Direct Cargo and `web/build.sh` calls still obey it.
- Keep the same target directory between edits, on a fast disk.
  `CARGO_TARGET_DIR` moves it, and each checkout needs its own.
- Rust already links with its bundled LLD on x86-64 Linux.
- Development builds carry line tables only.
  For variables in a debugger, run Cargo with `--config 'profile.dev.debug="full"'`, which compiles the dependencies again.
