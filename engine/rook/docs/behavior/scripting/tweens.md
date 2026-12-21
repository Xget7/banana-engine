# Tweens and TweenService

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

`TweenService`, `Tween`, `TweenInfo` and the legacy `GuiObject` tween methods
are implemented in `rook_lua` over `api/luau/tween.luau`.
Tweens advance on `Heartbeat`, and every playing tween shares one connection.

## Cases and evidence (2026-12-19)

The fixed-step cases live in `conformance/cases/tween/`:

| Case | Covers |
| --- | --- |
| `easing_endpoints` | `GetValue` at 0, 1/4, 1/2, 3/4, 1 and outside 0..1 for every style and direction |
| `easing_unsupported` | `GetValue` and `TweenInfo.new` rejecting `Bezier` and `Spring` |
| `playback_fixed_step` | state and value through Play, half, completion, and replay |
| `pause_resume` | Pause freezing progress, Play resuming, Pause during DelayTime |
| `cancellation` | Cancel freezing at its value, `Completed(Cancelled)`, replay from that value, cancel after completion, cancel while delayed |
| `reverse` | forward and return passes, state through the return, Pause during the return |
| `completion_order` | Completed order for same-frame endings, an earlier ending, and a handler starting another tween |

Rook runs them at a fixed 60 Hz, so `task.wait()` is exactly one frame.
The printed traces are kept in `conformance/observed/tween/` and are Banana
observations, not Studio expectations.
No Studio tween baseline exists yet, so `cargo xtask conformance
run --filter tween/` reports each case as missing an expectation.
Record them later with `cargo xtask conformance record --filter tween/` in a
Studio playtest; never copy an observed trace into `expected`.

## Easing

Creator Hub says `TweenService:GetValue` clamps `alpha` between 0 and 1 and
raises an error for `EasingStyle.Bezier` and `EasingStyle.Spring`.
`TweenInfo.new` also raises for those two styles.
Rook's curves return 0 at alpha 0 and 1 at alpha 1 for every documented style
and direction, and the clamp is applied before easing.
Before 2026-12-19 Rook silently treated `Bezier` and `Spring` as `Linear` in
`GetValue` and accepted them in `TweenInfo.new`; both now raise, grounded in
Creator Hub.
The exact wording of Studio's error is not documented, so Rook uses its own
message and the cases only record whether the call failed.

The local snapshot's `EasingStyle` ends at `Cubic`; Rook's reflection also has
`Bezier` and `Spring`.
Tween playback with either style is still a `Linear` fallback inside `ease`,
because `TweenInfo.new` now refuses to make one and Studio's behavior is not
recorded.
Whether `GetValue` returns negative zero for `Back` at alpha 0 is also
unrecorded; the case normalizes -0 to 0 so the trace shows the endpoint.

## Playback

Observed in Rook at 60 Hz:

- `PlaybackState` is `Begin` before `Play`, `Playing` after it, and `Completed`
  once the last pass ends.
- A 0.6 s linear tween completes on frame 36.
- `Completed` fires with the final value and `Enum.PlaybackState.Completed`.
- Replaying a completed tween starts again from the property's current value
  and takes the full duration.
- With Deferred signals, `Completed` handlers run after the yielding script
  resumes, one frame after the step that finished the tween.

## Pause

Observed in Rook at 60 Hz:

- `Pause` on a Playing tween sets `Paused` and freezes both the value and the
  elapsed time.
- Waiting while paused does not advance the tween.
- `Play` resumes from the paused point and the tween completes after the
  remaining duration, not the full one.
- `Pause` while `Delayed` does nothing, as Creator Hub documents; the tween
  stays `Delayed`.

## Cancel

Observed in Rook at 60 Hz:

- `Cancel` sets `Cancelled` and leaves the property where it was.
- `Completed` fires with `Enum.PlaybackState.Cancelled`.
- The value stays frozen afterwards.
- `Play` after `Cancel` starts from the frozen value and takes the full
  duration again, as Creator Hub describes.
- `Cancel` after completion does nothing.
- `Cancel` while delayed reports `Cancelled` and leaves the property alone.

## Reverse

Observed in Rook at 60 Hz for `Reverses = true`, 0.3 s:

- The value rises to the goal on frame 18, returns to the start on frame 36,
  and only then reports `Completed`.
- `PlaybackState` stays `Playing` through the return pass.
- `Pause` during the return keeps the return direction; `Play` finishes it.

## Completion order

Observed in Rook with Deferred signals:

- Three tweens started in order 1, 2, 3 and ending on the same frame fire
  Completed in order 3, 2, 1.
- A shorter tween started before a longer one fires first.
- A tween started from another's Completed handler runs on later frames.

Studio's order is not recorded, so these lines are observations only.

## SmoothDamp

`TweenService:SmoothDamp(current, target, velocity, smoothTime, maxSpeed, dt)`
returns the damped value and the new velocity for a number, Vector2, Vector3 or
CFrame. `maxSpeed` defaults to infinity and `dt` to the current frame delta.

Studio Edit 0.751.0.7511598 and Rook agree on all 48 probe rows of
`smooth.luau` (four smoothing times, three speed caps, four time steps),
rounded to thousandths, after the 2026-12-20 fix:

- With `smoothTime = 0` the value is the target and the velocity is zero,
  whatever `maxSpeed` is, including when `dt = 0`.
  Rook used to return the
  current value for `dt = 0` because the zero-step guard ran before the
  instant case.
- With `smoothTime > 0` and `dt = 0` the value and velocity are unchanged.
- A finite `maxSpeed` caps the distance travelled over the smoothing time.
- With `maxSpeed = 0` the value still moves by its initial velocity and the
  returned velocity decays from it.
  The cap only zeroes the target-seeking
  distance, it does not stop the motion.
  Rook used to return the current value
  and a zero velocity.

For a CFrame the returned velocity holds the damped linear velocity in its
position and the damped angular velocity in its first rotation row, keeping the
given velocity's lower rows.
An instant step returns an all-zero CFrame
velocity, even when the given velocity has a rotation.
On 2026-12-20,
both native replays matched Studio Edit 0.751.0.7511598 at 0.001 precision
on all 32 cycle 12 rotation observations, 6 velocity observations and 48
cycle 11 scalar observations.
These counts exclude fixture completion rows.
The rotation probe measured an instant step at `dt = -0.1` for scalar and
CFrame inputs with speed limits 2 and 1000.
The velocity probe recorded all
12 components of the returned velocity for a rotated input velocity.
On 2026-12-20 both cycle 13 replays matched Studio Edit 0.751.0.7511598
at 0.001 precision for all 12 components of each returned CFrame and velocity.
The 24 primary cases used initial linear velocity (4, 0, -2), smoothing
times 0 and 0.4, and time steps -0.1, 0, 0.05 and 0.5.
The nine independent
controls used (-3, 1, 6), smoothing time 0.25 and time steps 0.01, 0.2 and
0.8.
Both sets used a rotated input velocity and speed limits 0, 1 and 100.

Only Rook error tests cover non-finite smoothing times and speed limits.
Studio measurements of nonzero initial velocity with a zero speed limit
remain open for scalar and vector inputs.

## Open Studio work

- Record Studio tween baselines for all seven cases and compare them with
  the observed traces.
- Pin the exact easing constants for every style and direction, including
  whether `GetValue` ever returns negative zero.
- Decide what a Tween does with `EasingStyle.Bezier` and `EasingStyle.Spring`,
  and whether `TweenInfo.new`'s error wording matters to scripts.
- Confirm same-frame Completed order and whether Deferred dispatch delays it
  by a frame.
- Confirm repeat and DelayTime behavior when `RepeatCount` and `Reverses`
  combine.
