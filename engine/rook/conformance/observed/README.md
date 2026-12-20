# Observed traces

These files are what Rook printed for the matching case under a fixed 60 Hz
clock.
They are not Studio expectations: none of the cases here has been
recorded in Roblox Studio, so `cargo xtask conformance run` still reports
them as missing an expectation.

Rerun a case with:

```sh
cargo xtask conformance run --filter tween/playback_fixed_step
```

To record a Studio baseline later, run `cargo xtask conformance record
--filter tween/` in a Studio playtest and keep the result under
`conformance/expected/tween/`.
Compare that file with the observed trace
here; do not copy an observed trace into `expected`.
