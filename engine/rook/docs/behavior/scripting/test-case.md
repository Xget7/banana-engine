# TestCase

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-20 (reflection 0.744.0.7441077); automated tests are offline.

## Identity and access

`TestCase` is a `NotCreatable`, `NotReplicated` instance handed to a test callback and returned by `TestService:ListTests()`.
It inherits `Object` and cannot be parented.

Local Creator Hub documents `Check`, `Require` and `GetTestTags`, plus the `SuiteName`, `TestId`, `TestName` and `TimeoutSec` properties (page SHA-256 `03393914...`).
It documents none of `Assert`, `AssertLegacy`, `RequireLegacy`, `Message` or `EndTest`.

Pinned reflection declares all five:

```
Assert(condition: bool, message: string = "", source: Instance? = nil, line: int = 0)
AssertLegacy(condition: bool, message: string = "", source: Instance? = nil, line: int = 0)
RequireLegacy(condition: bool, message: string = "", source: Instance? = nil, line: int = 0)
Message(text: string, source: Instance? = nil, line: int = 0)
EndTest(message: string = "", source: Instance? = nil, line: int = 0)
```

The refusals of `RegisterSuite`, `RegisterTest` and `RunTestsAsync` are on [Method refusals](method-refusals.md#testservice).

None of the declarations carries a security level, a tag or a deprecated replacement.
The dump puts all five behind the `InternalTest` capability, which game scripts do not hold, so calling one raises `The current thread cannot call 'Assert' (lacking capability InternalTest)` with its own name.
Only Roblox's own scripts reach the behavior described below (see [Member access](member-access.md)).
The compiled game inventory resolved each as `unimplemented` (a reachable method with no handler), never as `restricted` or `unavailable`, before this change.

## What Rook does

The implementation is in `rook_lua::api::methods::core::test_service::test_case`, registered by `test_service::native`, with its tests inline.

Every method takes effect only while the `TestCase` that owns it is the test currently running, the same rule Creator Hub gives `Check`.
A call from a later thread, from another test, or from a held handle after the run or a reset returns nothing and changes nothing.
Argument errors are still raised from an inactive handle, because the declarations are checked before the current test is consulted.

### Check and Require

Values of other Roblox data types compare with Luau's `==`, also inside tables, so two equal CFrames match and values of two different types never do (creator-docs).
Tables with an `__eq` metamethod compare with `==` too, which is false when only one of the two has it.

### Assert and AssertLegacy

`Assert(condition, message?, source?, line?)` is the boolean form of `Check`.
A true condition adds one passed check.
A false condition adds one failed check and records a `TestFailure`: `Message` is the given text, or `Assertion failed` when it is empty; `Matcher` is `equal`; `Line` is the explicit line, or the caller's line; `GetSource()` is the explicit source, or the calling script when its chunk name resolves through the DataModel; `GetActual()` is `false` and `GetExpected()` is `true`.
It never raises, so the rest of the callback still runs.

`AssertLegacy(condition, message?, source?, line?)` is the older reporting path.
It always fires `TestService.ServerCollectConditionalResult(condition, message, source, line)`.
A false condition also writes an Error-level `TestService: <message>` line, adds one to `TestService.ErrorCount`, and raises `message`, which stops the callback and becomes the `TestResult.UncaughtError`.
A true condition writes nothing, counts nothing and returns.
It does not create a `TestFailure` or change `PassedChecks` and `FailedChecks`.

### RequireLegacy

`RequireLegacy(condition, message?, source?, line?)` follows `Require` through the legacy path.
It always fires `TestService.ServerCollectConditionalResult(condition, message, source, line)`.
A false condition writes the Error-level `TestService: <message>` line, adds one to `TestService.ErrorCount`, marks the case as stopped by a require, and raises `message`.
The stopped mark leaves `TestResult.UncaughtError` empty and makes the case `Fail`, the same as `Require`.
A true condition writes nothing, counts nothing and returns.
It does not create a `TestFailure` or change `PassedChecks` and `FailedChecks`.

### Message

`Message(text, source?, line?)` writes an Output-level log line with `text` at the resolved origin.
It adds no check, failure or counter and does not stop the callback.

### EndTest

`EndTest(message?, source?, line?)` stops the callback immediately.
A non-empty `message` is written as an Output-level log line at the resolved origin first.
The case then finishes with what it already recorded: `Pass` when there is no failed check and no require stop, `Fail` otherwise.
`EndTest` is not an uncaught error, so `TestResult.UncaughtError` stays empty.

### Skipped tests

`TestResult.SkipReason` holds the reason given to `TestExecutionContext:Skip`, and is empty when none was given or the test wasn't skipped (creator-docs).
The pinned reflection lacks the property, so `rook_reflection::supplement` declares it.
The harness probe `studio-queue-3/newer-members/test_skip` asks Studio what a skipped test reports.
Rook never skips a test by itself, though creator-docs says Studio does when the script that registered it no longer exists.

## Arguments

Arguments follow the reflection:
`condition` is required and casts as a bool;
`message` and `text` accept every kind of value [as text](argument-casts.md#conversions), but `Check` and `Require` accept only a string or a number, and `message` defaults to `""`;
`source` is an optional `Instance`;
`line` is an optional integer, and an explicit source with no line reports line `0`.

## Limits and inference

- No Studio comparison was run, so all of the above is Rook measured against the declarations and its own tests, not against Studio.
- Creator Hub documents none of these five methods, so each behavior is Inference from its name and from the sibling assertions: `Assert` mirrors `Check`, the legacy forms mirror `TestService`'s legacy assertions, `Message` mirrors `TestService:Message`, and `EndTest` mirrors the runner's clean early exit.
- Whether `Assert` should raise, whether the legacy forms should record a `TestFailure`, and whether any of them touches the TestService counters in Studio are unmeasured.
- `AssertLegacy` and `RequireLegacy` both stop the callback in Rook; the split between the legacy pair is unmeasured.
- `AssertLegacy` and `Message` do not fire `LogService.MessageOut`, which `TestService`'s own assertions do.
- `EndTest` stops the callback by raising a private marker, so a callback that calls it inside its own `pcall` catches it and keeps running.
- The default `Assertion failed` text and the `equal` matcher are local choices.
- `TestCase.Enabled` paths and argument error wording are unchanged from the earlier TestCase work.
