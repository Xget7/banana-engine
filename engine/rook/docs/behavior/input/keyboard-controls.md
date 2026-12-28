# Keyboard controls, focus and HUD clicks

Checked headlessly on 2026-12-20 with the session tests in
`crates/rook-engine/src/tests/input/controls.rs`, on macOS (arm64), Rook
0.8.0, R6 characters, an 800 by 600 viewport and the default 60 Hz server
and client frames.
No Studio comparison was made for this guide; the
Studio measurements it builds on are in
[characters/camera.md](../characters/camera.md) and
[characters/movement.md](../characters/movement.md).

## The path a key takes

`InputEvent::Key` reaches `DataModel::key`
(`crates/rook-engine/src/bridges/input/keys.rs`):

1. A focused TextBox takes the key first: the event is processed
   (`gameProcessedEvent` true) and editing keys go to the box.
2. When no TextBox has focus, ContextActionService bindings are offered
   the InputObject; a binding that doesn't `Pass` also makes it processed.
3. `UserInputService.InputBegan` and `InputEnded` fire with the processed
   flag.
   Typed characters arrive separately as `InputEvent::Text` and go
   to the focused TextBox.
4. A control script's bindings call `Player:Move`, which sets
   `Humanoid.MoveDirection`; the physics controller walks the character.

Because a focused TextBox marks the key processed before bindings are
offered, a control script bound through ContextActionService stops moving
without checking the flag itself.
This is the PlayerModule's arrangement.

## The path a HUD click takes

`InputEvent::MouseMove` and `MouseButton` reach the GUI hit test
(`bridges/input/gui.rs`).
A press on a button fires `MouseButton1Down`; the
release over the same button fires `MouseButton1Click`, `MouseButton1Up`
and then `Activated`.
A client script's `Activated` handler can fire a
RemoteEvent, the server answers, and a replicated attribute or value
updates the HUD.

## Evidence

The tests send only `InputEvent`s; they never call the RemoteEvent
themselves, so a broken input route fails them instead of being bypassed.

- `keyboard_movement_is_suppressed_by_text_box_focus`: holding W walks the
  character more than 2 studs in 0.5 s (WalkSpeed 16); after clicking a
  TextBox, W is logged as `began W true`, types `w` into the box with a
  Text event, and the character stays within 0.2 studs; clicking away
  releases focus and 0.4 s of W walks more than 1 stud again.
  The control
  is the same W press before and after focus: only the focused interval
  stands still.
- `a_hud_click_round_trips_through_the_server_remote`: a real click on the
  HUD button reaches `Activated`, the client fires the RemoteEvent, the
  server attribute becomes 1, the HUD label reads `Score 1`, and a second
  click makes it 2.

Command, from `engine/rook`:

```sh
cargo test --offline --locked -j 3 -p rook-engine input::controls
```

Observed 2026-12-20: both tests passed, five runs in a row, and the whole
input module (42 tests) passed.
No engine defect reproduced in this
trace, so no routing change was made.

## Limits

- The control script is a stand-in for Roblox's PlayerModule: unit tests
  run without Studio's packages.
  It binds W, A, S and D through
  ContextActionService and calls `Player:Move` each render step, as the
  PlayerModule does.
- This trace covers keyboard, mouse and TextBox focus only.
  Gamepad, touch,
  VR and device transitions are still open in BE-039.
- The HUD's `Activated` ordering is the engine's measured order from
  `docs/behavior/gui/input.md`; this test checks the whole round trip, not
  a new comparison against Studio.

## JumpRequest

Measured in Studio Play on 2026-12-25.
`UserInputService.JumpRequest` fires with no arguments each time the local character's `Humanoid.Jump` turns true, whoever writes it: the PlayerModule on Space or a script.
Setting it while it is already true fires nothing, so a held Space fires again only as the Humanoid jumps and clears `Jump`, and fires once while it cannot jump.
A Humanoid with no jump power or height keeps `Jump` true and changes no state, as does one that stands on a platform or falls (measured, probe set `noop-consume`).
What the Jumping state disabled does to a server's `Jump` write depends on the Humanoid's network owner ([movement](../characters/movement.md)).
Another Humanoid's `Jump` fires nothing.
A `Jump` that the server writes and replicates is not measured.
