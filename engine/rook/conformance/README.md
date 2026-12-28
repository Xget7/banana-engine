# Conformance

Small Luau cases that record what Roblox actually does, so Rook can be
checked against it.

- `cases/<group>/<name>.luau`: a case. It calls `log(...)` to record a line
  (values are passed through `tostring` and joined with spaces) and may
  yield. Errors escaping the case are logged as `ERROR <message>`. Cases
  must not touch the open place: create instances unparented and destroy
  them at the end.
- `expected/<group>/<name>.txt`: the output recorded in Roblox Studio. The
  first lines give the Studio version and whether the place used Immediate
  or Deferred signals.
  Rook runs the case in the same mode.
  An optional second line `-- viewport: WIDTH HEIGHT DENSITY` records the
  client viewport in logical pixels and the display scale.
  Older captures
  use 800 by 600 at 1x.
  The 0.751 gui/text recording used 797 by 661
  on a built-in 2x display, with the scale measured by CoreGraphics.
- A case with a `--! client input ...` line runs on the playtest client (a
  client DataModel in Rook), with the mouse and keyboard steps it lists
  played 0.2 s apart while it runs: `x,y` moves the mouse there (GUI
  coordinates, below the top bar), `down`, `up`, `down2` and `up2` press
  and release button 1 or 2, `wheelup` and `wheeldown` turn the wheel a
  notch, `key:Return` presses a key, `text:abc` types text and `wait`
  does nothing for a step. A bare `--! client` line plays nothing.
- A client case starts one frame after its player's character is in the
  Workspace, as in a Studio playtest, and fails if none arrives.
- A server case with a `--! player` line needs the player a Studio playtest
  has: Rook joins one before it runs. Studio
  eases each move over a few events and Rook sends one, and Studio's MCP
  is slower than 0.2 s a step, so client cases log what holds either way
  rather than positions mid-move or timings.
- `--! players A B` joins those players before the case runs, in that
  order, with UserIds 1, 2, and so on; a rejoined name keeps its first
  UserId.
  A client case runs on the first player's client.
- `--! at <seconds> join <name>` and `--! at <seconds> leave <name>` change
  the session that many seconds after the case started, between frames, so
  a case that waits sees the result: late joins, disconnects and rejoins.
  Events run in time order; the case must yield for them to happen.
  `record` refuses a case with more than one player or with these lines,
  since Studio's MCP server can't add or remove players.
- A bare `--! character` line starts the case once the first player's character
  has arrived, as in a playtest already running.
- `--! device touch` and `--! device gamepad` plug a touch screen or a pad
  into a client case's player before its scripts run.
- `--! tap <seconds> <x> <y> [held]` puts a finger on the client's screen at
  that window position, top inset included, and lifts it after `held`
  seconds, 0.2 by default. It stands for a press made by hand in Studio.
- A set's `cases/input.txt` gives its client cases timed input, one `SECONDS DEVICE ...` line each, in any order, through the same events a window reports.
  A negative time comes before the case's script.
  The lines are `pointer move|motion X Y`, `pointer down|up BUTTON`, `pointer wheel N`, `touch FINGER begin|move|end|cancel X Y`, `focus in|out`, and for pads 1 to 8 `gamepad PAD connect|disconnect`, `gamepad PAD button KEY down|up`, `gamepad PAD stick 1|2 X Y` and `gamepad PAD trigger 1|2 PULL`.
  Positions are window pixels, top inset included.
  `record` does not give this input to Studio.
- `--! test-args <JSON>` runs the case as a Studio test session with those arguments ([StudioTestService](../docs/behavior/scripting/offline-services.md#studiotestservice)).
  Rook only: `record` does not start one.
- `--! set Service.Property Item` sets an enum setting of the place before
  anyone joins, such as `--! set Workspace.FluidForces Experimental`.
- `--! user-setting UiNavigationKeyBindEnabled true` (or `false`) gives each player of a client case that `UserSettings().GameSettings` value, for comparing with a capture from a Studio that had it.
  Studio keeps its own settings, apart from the player client's, so the value says what that Studio had and not what Roblox ships.
  Without the line Rook keeps its default.
  No other setting can be named.
  The line goes in the client case's own file, not in `place.txt` or a server case, and needs a Unix host and the core scripts (see below); otherwise the run fails.
  Rook reads the value from a private read-only file, so nothing a script changes reaches another player or a real settings file.
  `record` does not set the value in Studio.
- A set's `cases/place.txt` holds the `--!` lines shared by every case in it.
- A set's `cases/place.rbxl` is the place file its cases play in, scripts included; without one the world is empty and a character falls.
- `--! signals deferred` (or `immediate`) picks the signal mode for a case
  that has no Studio expectation yet; an expectation's own header decides
  it otherwise.

## Recording in Studio

Recording uses Roblox Studio's built-in MCP server, an official Studio
feature, so Studio is only observed through its public scripting API.

1. Open a scratch place in Studio (not a real game).
2. In Assistant, open the ⋯ menu, choose **Manage MCP Servers** and enable
   Studio as an MCP server.
3. Run `cargo xtask conformance record`. It starts a playtest if Studio is in edit
   mode, runs every case on the playtest server, saves the results and
   stops the playtest.

`--filter <text>` limits either command to cases whose `group/name`
contains the text.

## Checking Rook

`cargo xtask conformance run` runs every case that has an expectation in Rook and
prints a line-by-line diff for each mismatch.

`cargo xtask conformance run --observe` also runs the cases without an
expectation and writes their Rook output under `observed/`, with a header
saying it is not a Studio baseline.
Compare it with a later Studio
recording; never copy it into `expected/`.

Cases run without Roblox's CoreScripts and PlayerModule, so nothing moves the camera after the character.
Set `ROOK_CORE_SCRIPTS=on` and `ROOK_ROBLOX_INSTALL` to a folder holding `ExtraContent` to run them as Studio's Play does.

Observed client cases run at 800 by 600 at 1x.
With `--captured-display` they run at the display the folder's `display.txt` records, in one line written like an expectation's:

```
-- viewport: 797 661 2
```

Write the file from what the capture measured.
A trace can print the viewport, but no script API gives the density, so read that from the display Studio was on.
The run stops when the file is missing or incomplete.

## Coverage notes

Each expectation is recorded in one signal mode, named in its header. New
template places save `SignalBehavior` Deferred; archived places use
`Default`, which is Immediate in Studio 0.743. To record in Immediate, open
a copy of a template place with `SignalBehavior2` set to 0 in its file and
pick it with `ROOK_STUDIO=<its name>`.

## Repeatable differential runs

From the engine root, use a native xtask executable and a disposable local place
with a unique window name.
Run the first capture, close and reload the same
scratch place, then capture to a second new directory.

```sh
runner=engine/rook/target/debug/xtask
node scripts/studio-parity.mjs capture out/parity-first "$runner" BananaParity tween/smooth_damp gui/text
node scripts/studio-parity.mjs capture out/parity-reload "$runner" BananaParity tween/smooth_damp gui/text
node scripts/studio-parity.mjs compare out/parity-first "$runner" out/parity-reload
node --test scripts/studio-parity.test.mjs
```

The capture directories retain fixture copies, Studio trace files, the observed
Studio build and signal mode, the fixture and trace digests, and the recording
command output.
Banana comparison writes to a separate directory with the
native executable digest and both Studio manifest digests.
Its stdout includes
ordered differences where the native runner detects them.
The comparison is
exact after the fixture's rounding, including spaces at the end of a row.
A failed capture, missing case, changed recording or reload mismatch fails the
workflow.
Each new run needs fresh output directories.

On macOS, the reload helper closes a single disposable `BananaParity*.rbxlx`
place under `out`, waits for the original process to exit, verifies the file
bytes and reopens the same file.
Use the generated scratch place with Voxel
lighting to avoid the migration dialog.
The helper requires Accessibility
access and the built-in display.

```sh
swift scripts/studio-parity-reload.swift "$PWD/out/parity/BananaParity.rbxlx"
```

For a local playtest without MCP, prepare one independent case per execution
context.
Open the generated place, run **Test**, and ingest the corresponding
Studio log.
Copy the prepared inputs to a fresh directory and ingest the log
from a clean reload of the original place.
The same `compare` command works
with either recording method.

```sh
first=out/parity-play
reload=out/parity-play-reload
node scripts/studio-parity.mjs prepare "$first" tween/smooth_damp gui/text
mkdir "$reload"
cp -R "$first/cases" "$first/play.json" "$first/BananaParityLocal.rbxlx" "$reload/"
node scripts/studio-parity.mjs ingest "$first" "$first_studio_log"
node scripts/studio-parity.mjs ingest "$reload" "$reload_studio_log"
node scripts/studio-parity.mjs compare "$first" "$runner" "$reload"
```

Use separate case IDs for server and client observations.
Cases requiring
multiple players or scheduled joins and leaves still need another capture
method.
If recording reports that no Studio window attached, enable the built-in
Studio MCP server in the named scratch place and retry with new directories.
