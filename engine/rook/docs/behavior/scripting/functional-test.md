# FunctionalTest

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-20 (reflection 0.744.0.7441077); automated tests are offline.

## Identity and access

`FunctionalTest` is a deprecated `Instance` container for automated test
scripts; Creator Hub points new work at `TestService`.
Every member has security None and thread safety Unsafe, so server and
client scripts reach them alike.
`Description` is an ordinary read-write string property from the
reflection database, and the class inherits the rest of `Instance`.
`Instance.new("FunctionalTest")` creates one, and the result methods work
whether or not it is parented (tested before, during and after parenting).

## Result methods

Creator Hub declares five methods, each taking one `message` string (the
dump gives it the default `""`) and returning nothing:

| Method | Documented behavior |
|---|---|
| `Pass(message)`, `Passed(message)` | Records a successful test result and signals test completion; the two are documented as the same. |
| `Failed(message)` | Prints a red message to the output, prefixed by `TestService: `. |
| `Error(message)` | Prints a red message prefixed by `TestService: `, then signals test completion; documented as `Failed` plus the signal. |
| `Warn(message)` | Prints if a condition is true, otherwise prints a warning. |

## What Rook does

The implementation is in `rook_lua::api::methods::core::functional_test`,
with its tests inline.

- `message` is read as Roblox reads a string: a string or a number; missing
  or nil is `""`; anything else raises
  `invalid argument #1 to 'Passed' (string expected, got table)`.
- `Failed` and `Error` write an Error-level line `TestService: <message>` to
  the output and fire `LogService.MessageOut` with
  `Enum.MessageType.MessageError` and no context, like `print` and `warn`.
- `Warn` writes a Warning-level line `Warning: <message>` and fires
  `MessageOut` with `MessageWarning`.
- `Pass` and `Passed` write nothing, as declared: they record a result
  rather than print one.
- `TestService.ErrorCount` goes up by one for `Failed` and `Error`, and
  `WarnCount` by one for `Warn`.
  Inference: those are the result counters TestService exposes, and
  FunctionalTest is documented as delegating to it.
- Completion is delivered through TestService's collection events:
  `ServerCollectResult(message, script, line)` for `Pass`, `Passed` and
  `Error`, and `ServerCollectConditionalResult(false, message, script,
  line)` for `Warn`.
  Inference from the events' parameter lists; Rook has no script-based test
  runner that would consume a separate completion flag, and
  `TestService:Done` stays unimplemented in the test-service work.
- `script` is the calling script instance when the chunk name resolves
  through the DataModel (for example `Workspace.Script`), otherwise nil;
  `line` is the line that made the call.
- Repeated calls accumulate counters and events, and each call is
  independent of the instance's place in the tree.
- `Enum.FunctionalTestResult` (`Passed`, `Warning`, `Error`) is not exposed
  by any member, so Rook does not use it.

## Limits and inference

- No Studio comparison was run: the exact output text of `Passed`/`Pass`
  and `Warn`, whether Studio increments the counters, and the collection
  event payloads are unmeasured.
  The `Failed`/`Error` text is the documented prefix; the `Warning: `
  prefix comes from the Creator Hub example for `TestService:Warn(false,
  ...)`, which the class description says is the same reporter.
- Creator Hub's `Warn` description and example describe TestService's
  two-argument `Warn(condition, description)`.
  `FunctionalTest:Warn` declares a single `message` argument, which Rook
  follows; the condition form is not implemented on FunctionalTest.
- Whether Studio raises for an invalid argument is unmeasured; Rook follows
  the reflection cast message.
- WASM builds were not tested for this slice.
