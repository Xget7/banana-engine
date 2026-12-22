# TestCase

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, server and client: `Check`, `Require`, skipping, thrown errors, time-outs, and the values a failure shows.
The rest, all of `Assert`, `AssertLegacy`, `RequireLegacy`, `Message` and `EndTest`, was written from the local Creator Hub snapshot on 2026-12-20 (reflection 0.744.0.7441077).
The captures are in Banana Harness under `out/relay-coverage/studio-queue/test-api`.

## Identity and access

`TestCase` is a `NotCreatable`, `NotReplicated` instance handed to a test callback and returned by `TestService:ListTests()`.
It inherits `Object`, not `Instance`, and cannot be parented: `typeof` gives `Object` for it, for a TestResult and for the TestExecutionContext (measured).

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

A call with fewer than two arguments raises `TestCase:Check requires an actualValue and an expectedValue.`, and the case fails with that `UncaughtError` and no failed check (measured).
Inference: `Require` names itself in the same text.

`GetActual()` and `GetExpected()` return a copy made when the check failed (measured):

- A table is a new table on every call, nested tables included.
- A table with a value at `[1]` keeps only its array part, so `{1, 2, a = 3}` shows as `{1, 2}`.
- Other keys become text, as `SerializationService` writes them.
- A table that holds itself, or holds a boolean key, is the string `<table>`.
- An Instance is the Instance itself, a function is a function, and a thread is nil.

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

`TestExecutionContext:Skip(reason?)` stops the callback, makes the case `Skipped` and keeps the reason in `TestResult.SkipReason`, which is empty without one.
Checks that already passed keep their count.
A test with a failed check stays `Fail` with an empty `SkipReason`.
A callback that catches the skip is still skipped, but one that then raises another error is `Fail` with that error.
Any value is accepted as text, so `Skip(5)` gives `5`.
All of this is measured.
The error that stops the callback reads `Test skipped: <reason>`, or `Test skipped` without one.

The pinned reflection lacks `SkipReason` and `Skip`, so `rook_reflection::supplement` declares them.
Rook never skips a test by itself, though creator-docs says Studio does when the script that registered it no longer exists.

### Thrown errors and time-outs

A string or number that a callback raises becomes `UncaughtError`, with the place when `error` added one.
A table, an empty string or nil gives `Test callback raised a non-string error value; no message could be extracted. Throw a string to report a failure message.`
A test that runs past its limit is `TimedOut` with an empty `UncaughtError`.
An error in a thread the callback spawned does not fail the case.
All of this is measured.

## Arguments

Arguments follow the reflection:
`condition` is required and casts as a bool;
`message` and `text` accept every kind of value [as text](argument-casts.md#conversions), but `Check` and `Require` accept only a string or a number, and `message` defaults to `""`;
`source` is an optional `Instance`;
`line` is an optional integer, and an explicit source with no line reports line `0`.

## Limits and inference

- What is not marked measured is Rook held against the declarations and its own tests.
- Creator Hub documents none of these five methods, so each behavior is Inference from its name and from the sibling assertions: `Assert` mirrors `Check`, the legacy forms mirror `TestService`'s legacy assertions, `Message` mirrors `TestService:Message`, and `EndTest` mirrors the runner's clean early exit.
- Whether `Assert` should raise, whether the legacy forms should record a `TestFailure`, and whether any of them touches the TestService counters in Studio are unmeasured.
- `AssertLegacy` and `RequireLegacy` both stop the callback in Rook; the split between the legacy pair is unmeasured.
- `AssertLegacy` and `Message` do not fire `LogService.MessageOut`, which `TestService`'s own assertions do.
- `EndTest` stops the callback by raising a private marker, so a callback that calls it inside its own `pcall` catches it and keeps running.
- The default `Assertion failed` text and the `equal` matcher are local choices.
- `TestCase.Enabled` paths and argument error wording are unchanged from the earlier TestCase work.
