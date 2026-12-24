# Method refusals

Checked against Studio 0.751 on 2026-12-22, in two Play sessions.
Each text is measured unless a line says otherwise.
Arguments of the wrong type follow [Argument casts](argument-casts.md) and are checked first.

## Actor

From a script that is not under the Actor:

- `BindToMessage` raises `Calling BindToMessage on an Actor is only allowed in scripts that are a descendent of that Actor`.
- `BindToMessageParallel` raises the same text with its own name.

A message reaches its bindings after the deferred queue has run, every serial binding before every parallel one, and a function in it arrives as itself (Studio 0.751, set `scripts`, rows `BE-122`).
The two rows that print that function differ in its address only.
Rook delivers it after that frame's `Heartbeat`; the exact point in Studio's frame is not measured.

## Styled properties

For a property the class does not have:

- `IsPropertyModified` raises ``Invalid argument to IsPropertyModified(): Class Frame has no property named `NotAProperty` ``.
- `GetStyled` raises ``GetStyled(): No such property named `5` ``.
- `GetStyledPropertyChangedSignal` raises `NotAProperty is not a valid property name.`

Rook gives a property hidden from scripts the same texts, which is Inference.

`GetStyledPropertyChangedSignal` still differs from Studio in when it fires.
Studio calls the handler once after connecting, before any rule changes the property, and not when `ResetPropertyToDefault` uncovers the styled value.
Rook does the opposite in both cases.

## TestService

| Call | Refusal |
|---|---|
| `RegisterSuite("")` | `TestService:RegisterSuite: the suite name must not be empty.` |
| `RegisterSuite` with a tag that is not a string | `TestService registration: every entry in 'Tags' must be a string.` |
| `RegisterSuite` with a negative `TimeoutSec` | `TestService registration: 'TimeoutSec' must be from 0 to 86400 seconds (0 means TestService sets no timeout; the place's script timeout still applies).` |
| `RegisterSuite` again with other options | `TestService:RegisterSuite('Door') was already registered with different options.` |
| `RegisterTest("")` | `RegisterTest: the test name must not be empty.` |
| `RegisterTest` with a used name, on TestService or a TestSuite | `RegisterTest: duplicate TestId 'Door/opens'` |
| `RunTestsAsync` with an unknown filter field | `TestService:RunTestsAsync: unknown filter field 'Nope'. Valid fields: Suite, TestId, NamePattern, IncludeTags.` |
| `RunTestsAsync` with empty `IncludeTags` | `TestService:RunTestsAsync: filter field 'IncludeTags' must not be empty.` |
| `RunTestsAsync` with a `Suite` that is not a string | `TestService:RunTestsAsync: filter field 'Suite' must be a string.` |
| `RunTestsAsync` with `IncludeTags` that is not a table | `TestService:RunTestsAsync: filter field 'IncludeTags' must be an array of strings.` |
| `RunTestsAsync` during a run | `TestService:RunTestsAsync request dropped: a test run is already in progress.` |
| `ResetTestRegistry` during a run | `TestService:ResetTestRegistry cannot be called while a test run is in progress.` |

Inference: `TestId` and `NamePattern` use the `Suite` text, and an `IncludeTags` entry that is not a string uses the `IncludeTags` text.
Inference: `RegisterTest` options use the `Tags` and `TimeoutSec` texts, and an empty `Suite` or `TestId` filter uses the `IncludeTags` text with its own name.
Not measured, so Rook keeps its own wording: `Tags` with named keys, and a `TimeoutSec` that is not a number.
