# Tweens and TweenService

Checked against Studio 0.751 on 2026-12-22.

The original cases use the 2026-12-19 Creator Hub snapshot and reflection
0.744.0.7441077.
Later sections identify the cases measured in Studio.

`TweenService`, `Tween`, `TweenInfo` and the legacy `GuiObject` tween methods
are implemented in `rook_lua` over `api/luau/tween.luau`.
Tweens advance in their own step of the engine frame, `Runtime::step_tweens`, so they hold no `Heartbeat` connection and no timer.
A server runs it after the threads `task.wait` resumes and the `Heartbeat` handlers.
A client runs it in the render step, after the `PreRender` handlers and before the camera and GUI settle.
The engine test `tweens_step_after_resumed_threads_and_after_a_clients_prerender` checks both orders.

## Tween.TweenInfo

`Tween.TweenInfo` is the TweenInfo the tween was made with, and is read-only (Creator Hub).
Writing it raises `Unable to assign property TweenInfo. Property is read only`, whatever the value (Inference: no capture reads the property).
The harness probe `studio-queue-3/newer-members/tween_info` asks Studio.

## Cases and evidence

The cases in `conformance/cases/tween/` log states, orders and comparisons instead of frame numbers, so a Studio recording and the fixed 60 Hz replay can print the same rows.

| Case | Covers |
| --- | --- |
| `easing_curves`, `easing_endpoints` | `GetValue` for every style and direction, the clamp and signed zero |
| `easing_unsupported`, `argument_errors` | rejected styles, casts and defaults in `GetValue` and `TweenInfo.new` |
| `playback`, `playback_fixed_step` | states, replacement, completion, replay and duration |
| `pause_resume`, `cancellation`, `reverse` | frozen values, remaining duration, replay and the return pass |
| `completion_order` | same-frame endings, staggered endings and a chained tween |
| `clock`, `replacement` | which event a step follows, remainders between passes and when a replaced tween turns Cancelled |
| `goal_types` | enum, boolean and integer goals, and refused goals |
| `gui_arguments` | refused legacy GUI calls and one legacy method over another |
| `smooth_damp`, `smooth_damp_vector2` | every type, uncapped speed and Vector2 |
| `smooth_damp_errors`, `smooth_damp_nonfinite`, `smooth_damp_default_dt` | refused input, infinite and NaN timing, and an omitted `dt` |

The stable Studio recordings live in `conformance/expected/tween/`.
The harness holds paired server and client copies in `out/relay-coverage/qual20-tweens`.
`clock` and `smooth_damp_default_dt` list every model that fits.
Rook's equal steps fit several, and a pass that is a whole number of frames can fit the wrong one.
The unit test `uneven_frames_fit_the_models_studio_fits` replays `clock` over uneven frames and compares the rows exactly, except `repeat reverse delay`, where Studio's own sessions differ.

The harness probe `clock_raw` applies no model and logs every frame's steps and values instead.
The engine tests `server_tweens_follow_studios_heartbeat_steps` and `client_tweens_follow_studios_render_steps` feed one Studio session's recorded steps per side to Rook and compare every value, state and `Completed` position of all seven tween shapes.

Earlier Studio 0.751.0.7511598 captures are replayed offline from `crates/rook-lua/src/tests/scripting/tweens/`.
Each trace is a Studio recording and its first line is the Studio version.
They cover quarter samples of every style, 387 Elastic samples and 167 SmoothDamp rows.
The comparison is exact at the precision each probe printed, which is thousandths for `SmoothDamp`.

## Easing

`GetValue` clamps `alpha` before easing and raises for `Bezier` and `Spring`, as does `TweenInfo.new`.
Studio 0.751.0.7511598 confirmed both rejections on server and client.
The `argument_errors` recording includes the messages.
The result is single precision.
Studio's digits match when the In curve is rounded to a float and Out and InOut reflect that float.
`GetValue` casts names and numbers to enum items and refuses other values with the engine's usual cast errors.

## Goals

Creator Hub lists `EnumItem` as tweenable.
In Play, Studio rejected matching enum
items for Part.Material and Part.Shape with an int/token mismatch.
It rejected
Frame.SizeConstraint and TextLabel.TextXAlignment as unsupported properties.
Other enum properties still need individual checks.

Studio 0.751.0.7511598 gave these results on server and client:

- A boolean goal switches when the pass ends, even if the easing overshoots earlier.
- An integer property takes the nearest whole number on the way to a positive or negative goal.
- `Create` refuses a read-only property, a property of a type that cannot be tweened, an unknown property and an array of goals, each with its own message.
- A type mismatch names the property's reflected type, such as `float`.

Rook reads the type and the read-only flag from a property descriptor that shares its rule with script writes and touches no instance.
The test `property_descriptors_agree_with_writes_and_change_nothing` compares it with a refused write for every property of every creatable class.
A child, method or event name counts as an unknown property, even when the child has the name of a property scripts cannot reach, such as `Origin` on a Part.
A name that only reads through its capitalized form, such as `transparency`, is also refused, because writes never fall back to that form.
Both refusals are inferences without a Studio capture.
That rule and the messages for `bool`, `double` and `int64` properties follow the measured pattern but have no Studio capture.

Creator Hub also lists `Vector2int16`, but no documented class property has that type.

## Legacy GUI arguments

The legacy methods raise for `Bezier` and `Spring`, and the message names the method.
A refused call leaves the running tween alone.
A goal that is not a `UDim2` is refused before anything plays.
Position and Size tween apart: `TweenSize` starts beside a running `TweenPosition` with or without `override`, and both complete.
Rook applies the same rule to `TweenSizeAndPosition`, which returns false without `override` while either property is running.
Studio has no capture of that case.

## Playback

Two `clock_raw` sessions per side on Studio 0.751.0.7511598 (2026-12-22, Join13, immediate signals) fit one rule in all seven tween shapes, within 0.000006.
Rook follows it.

| | Server | Client |
| --- | --- | --- |
| The step runs | after the `Heartbeat` handlers | after the `PreRender` handlers, before `PreAnimation` |
| It advances by | that `Heartbeat`'s `dt` | that `PreRender`'s `dt` |
| First step after a Play in `Heartbeat` | the same frame | the next frame |
| New value first seen in | the next frame | the same frame's `PreAnimation` |

`Completed` fires in the step on both sides.
On both sides:

- The step that ends `DelayTime` drops its remainder and changes no value; the state turns Playing.
- A pass that ends before a repeat drops the remainder, and the turn of a reversing tween keeps it.
- `DelayTime` is waited again before every repeat, but not at a turn.
  The state is Delayed and the value stays at the end of the pass.
- When a repeat's delay ends, that frame still shows the old end value while the state is Playing.
  The next frame shows its own `dt` over `Time`.

A thread resumed by `task.wait` runs before the `Heartbeat` handlers, so it sees the step of the frame before, and a tween replaced since then is still Playing.

Six more probes in two Play sessions per side (2026-12-22, `out/relay-coverage/qual20-tweens/clock-extra` in the harness) settled these points:

- A tween reads its start values at `Play`, or when its first `DelayTime` ends if it has one.
  A script that writes 0.5 during that delay makes the tween start from 0.5, and a reversing tween returns to 0.5.
- The delay before a repeat does not read them again.
- A property that a script changes during the delay keeps that value on the frame the delay ends.
- A client tween played inside `PreRender` takes its first step in that same frame.
- `RenderStepped` handlers and functions bound with `BindToRenderStep` see the previous value, as `PreRender` handlers do.
- A tween with a delay and `Time = 0` completes one frame after the delay ends.

The unit test `a_tween_starts_from_the_value_its_first_delay_ends_with` covers the four written cases.
A write between the end of the delay and the first step of the pass has no capture.

Rook runs one step per frame, so `PreRender`, `PreAnimation` and `Heartbeat` receive the same `dt`, rounded to single precision for the [simulation signals](waiting.md#where-in-the-frame).
Studio measures the render and `Heartbeat` steps apart, and its `PreAnimation`, `PreSimulation` and `PostSimulation` steps are multiples of 1/240 s in these captures.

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

## Cancellation and replacement

On 2026-12-21 two Play sessions in Glasswake-API on Studio 0.751.0.7511598
gave the same eight transitions on server and client.
The harness captures
are in `out/relay-coverage/world-batches/pass36/cancel-states-repaired`.
Each row records state before the action, immediately afterward and after
two scheduler waits, plus value stability and event order.

- Before the first Play, Cancel leaves the tween in Begin without an event.
- While playing, paused or delayed, Cancel freezes the current value and
  fires Completed with Cancelled.
  A second Cancel has no further effect.
- After normal completion, Cancel changes Completed to Cancelled.
  The
  handler receives Completed and then Cancelled.
  The goal value remains.
- When another tween starts on the same property, the old tween initially
  keeps its Playing, Paused or Delayed state.
  By the settled observation
  it is Cancelled and the replacement has advanced the property.

Rook cancels a replaced tween at the start of the next tween step.
The `playback` and `replacement` captures
agree with that order.
This probe excludes legacy GuiObject tween methods.
Cancellation opacity
can differ between frames, so the probe compares each value with its own
pre-cancel sample.
Rook replay starts from that frozen value.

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

Studio 0.751.0.7511598 gave the same 3, 2, 1 order on server and client.
The other lines are Rook observations only.

## SmoothDamp

`TweenService:SmoothDamp(current, target, velocity, smoothTime, maxSpeed, dt)`
returns the damped value and the new velocity for a number, Vector2, Vector3 or
CFrame. `maxSpeed` defaults to infinity.

An omitted `dt` is the current frame's simulation step, the one `PreAnimation` received.
Of twelve Studio Play captures of `smooth_damp_default_dt`, six had frames uneven enough to tell the models apart: five on the client and one on the server.
All six fit only `latest PreAnimation` when called in `PreSimulation`, and no `Heartbeat` step fits in any capture.
The unit test `smooth_damp_defaults_to_the_frames_simulation_step` gets the same three rows from Rook over uneven frames.
A second probe calls it inside each frame signal.
On the server Studio fits no step already received when called in `PreAnimation`, only the latest `PreAnimation` step in `PreSimulation`, and both simulation steps later in the frame.
The `PreAnimation` handler that calls it is newer than the one that records the step, so it runs first and the current step is not recorded yet.
Rook gives the same four rows over uneven frames in `smooth_damp_uses_the_current_frames_simulation_step_inside_a_handler`.
On the client Studio fits the simulation steps in every signal, `PreRender` included, but those steps were all 1/60 s, so the captures do not separate the current step from the previous one.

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

Cycle 14 measured 24 scalar and 24 Vector3 rows with nonzero initial velocity and speed limits 0 and 1.
Rook matches all of them.
Number results are single precision: Studio returned 2.184162139892578 for `SmoothDamp(2, 8, 1, 1, 0, 0.5)`.
Later Play captures cover Vector2, omitted arguments and non-finite timing.

The `smooth_damp_errors` and `smooth_damp_nonfinite` captures add these rules, the same on server and client:

- A missing argument, an unsupported first type and a target or timing of the wrong type each raise Studio's message.
- A velocity whose type differs from a Vector3 or CFrame value counts as zero.
- A negative `smoothTime` acts as zero and snaps to the target.
- A NaN `maxSpeed` does not limit the step.
- An infinite `smoothTime` moves by the velocity alone.
- A NaN `smoothTime`, a NaN `dt` and an infinite `dt` return NaN, and a negative infinite `dt` changes nothing.

Studio's rows for `maxSpeed = -1` equal the unlimited result, but a limit of 1 gives the same rows.
Rook treats a negative limit as none until a probe separates the two.
A mismatched velocity for a number or Vector2 follows the measured rule without a capture.

## Elastic easing in Play (2026-12-21)

Glasswake-API on Studio 0.751.0.7511598 returned the same Elastic values on
server and client in repeated Play sessions.
The probe sampled
`TweenService:GetValue` at each multiple of 1/128 from 0 to 1 in all three
directions.
The old period of 0.3 missed 380 of 387 samples per side at an
absolute tolerance of 0.00001.
For example, Elastic In at 0.5 returned
-0.022097087 in Studio and -0.015625 in Rook.

The measured samples fit `2^(10*(t-1)) * sin(6.5*pi*t)` for In.
Rook
reflects that curve for Out and scales both halves for InOut.
This is an
inferred formula.
The samples cover the service, not animation keyframes
or UI style transitions.
The separate playback probe compares cancellation
states independently of the intermediate opacity, which varies with frame
timing.
Raw captures live in the harness under
`out/relay-coverage/world-batches/pass36/elastic` and `tween-next`.

## Paired Play captures (2026-12-21)

Studio 0.751.0.7511598 ran all 19 cases twice on both server and client
in Join13 with immediate signals.
The harness stores the four captures
per case in `out/relay-coverage/qual20-tweens/studio{1,2}`.
Each pinned
expectation uses the server trace after checking both sides and removing
the side and completion markers.

`TweenInfo.new` accepted numeric enum values and rejected names, unrelated
enum items and a numeric Reverses argument.
Back In returned positive zero
at the origin.
Exponential In at 0.3 printed 0.007813 at six decimal places.
Rounding the exponent to single precision reproduces that sample.

The first replay differed in eight cases.
After the repairs, two native replays match Studio on both sides in 16 of 19 cases, and those have pinned expectations.
`completion_order` matches all six client captures and five of six server captures.
The other server capture lists no completions in the `played 2 3 1` row or later, so the case has no expectation.
The cause is unknown.
`clock` and `smooth_damp_default_dt` depend on measured frame steps and are checked by the models they fit.

On 2026-12-22 the engine frame took over the tween step from a 1e-9 second delay after `Heartbeat`.
Two more native replays (`phase1` and `phase2` in the harness folder) gave the same traces as before the change, so the score and the open cases are unchanged.

Later that day the client step moved after `PreRender` and the value on the frame a repeat's delay ends was corrected, from the `clock_raw` captures.
The replays are in `clock-fixed` in the harness folder.

`TweenService:Create` given one argument raises `Argument 2 missing or nil`,
whatever that argument is (measured).
