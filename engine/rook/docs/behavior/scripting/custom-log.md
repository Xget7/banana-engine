# Custom logs

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

`CustomLog` is the internal-test log writer from `rook_lua`'s
`api/methods/custom_logs.rs`.
The reflection lists no security level on its
methods; the Creator Hub gives each the `InternalTest` capability.
Rook grants
that capability to its command bar and compiled Roblox code.
An ordinary game script gets `nil` from `GetService("CustomLog")`, and `Instance.new` raises `The current thread cannot create 'CustomLog' (lacking capability InternalTest)` (measured, `custom_log_access`).
The methods refuse it too:

`The current thread cannot call 'Open' (lacking capability InternalTest)`,
and the same for `GetLogPath`, `WriteAppend` and `Close`.

A CustomLog cannot be parented to an instance or contain children.
Writing
`Parent` or calling `Instance.new(class, customLog)` with either side a
CustomLog raises `CustomLog instances cannot be parented` or `CustomLog
instances cannot contain other instances`.

## File methods

The host gives each DataModel a logs directory from the data folder
(`DataDir.logs`).
Each CustomLog instance keeps its own path and open state
on that DataModel, so server and client DataModels and separate instances do
not share handles.

- `Open()` creates or truncates `<Name>.log` in the logs directory and marks
  the instance open.
  It returns no values.
  It raises when the log is already
  open, when `Name` is empty, when the name contains `/`, `\\` or a null byte
  and so would leave the logs directory, when the host configured no logs
  directory, or when creating the file fails.
  The logs directory is created
  if needed.
- `GetLogPath()` returns the full path chosen by the latest `Open()` as a
  string, including after `Close()`.
  Before the first `Open()` it returns an
  empty string.
  Changing `Name` while open doesn't move the path until the
  next `Open()`.
- `WriteAppend(text)` appends `text` verbatim without a newline and returns
  no values.
  It raises `CustomLog is not open` before `Open()` or after
  `Close()`/`Destroy()`, raises the standard argument error for a missing
  argument, and raises if reading or writing the file fails.
  Any other kind of value is appended [as its text](argument-casts.md#conversions)
  (Inference).
- `Close()` marks the log closed and returns no values.
  Closing an already
  closed or never-opened log does nothing.
  A later `Open()` truncates the
  file again.

`Destroy()` forgets the instance's path and open state, so later
`WriteAppend` calls raise `CustomLog is not open` and `GetLogPath()` returns
the empty string.
The file already written stays in the logs directory.

## Limits and inference

The following are `Inference`, not Studio measurements: the exact error
wording and order of validation, whether Studio keeps the path after
`Close()`, numeric string coercion, creating a missing logs directory, and
rejecting `Parent`/`Instance.new` parenting at the script layer only.
File
access goes through Rook's platform files one append at a time (the file is
read and rewritten for each `WriteAppend` rather than kept as an OS handle),
so concurrent external writers are not synchronized.
Studio internal-test
behavior and WASM filesystem behavior are unmeasured.
