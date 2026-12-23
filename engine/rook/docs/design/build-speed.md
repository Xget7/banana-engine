# Build speed

These numbers come from one Ubuntu machine (Ryzen 5 2600, 12 threads, 30 GB of memory), shared with other builds, so each one carries its load average.
All builds use `CARGO_INCREMENTAL=1` and `-j 5` unless a line says otherwise.

## Splitting by crate

A change in a crate rebuilds that crate and everything that depends on it.
The gain from a split is that the new crate's own tests build without its dependents.

Test build after a one-line edit in `rook-navigation/src/search.rs`, run back to back:

| Command | Time | Load average |
| --- | --- | --- |
| `cargo test -p rook-navigation --lib --no-run` | 7 s, 19 s | 20, 20 |
| `cargo test -p rook-lua --lib --no-run` | 99 s, 193 s | 18, 24 |

A whole workspace build still rebuilds `rook-lua` after that edit, because `rook-lua` depends on `rook-navigation`.
Workspace timings taken before and after the split ran at load averages of 10 to 25 and 13 to 35, so they don't show whether the split changed them.

## Clean builds

A clean build before the split took 10 min 31 s for 684 units.
The slowest were `mlua-sys` (211 s), `zstd-sys` (187 s) and `rapier3d` (180 s).
A clean test build took 15 min 5 s, led by the `rook-lua` (266 s), `rook-engine` (209 s) and `rook-scene` (185 s) test binaries.
The load average reached 28 during these runs.

## Sources

- [The Cargo book on build performance](https://doc.rust-lang.org/cargo/guide/build-performance.html) suggests less debug information, another linker and the Cranelift backend.
- [The Rust performance book on compile times](https://nnethercote.github.io/perf-book/compile-times.html) covers finding the units and generic code that cost the most.
- [Delete Cargo integration tests](https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html) explains why each extra test binary adds link time.
- [Rust 1.90 uses `rust-lld` on x86_64 Linux](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable/), so this machine already links with it.

## Not measured yet

Nobody has measured what `debug = "line-tables-only"` saves here, how much of a rebuild is linking, or what each test binary costs.
