# Argument casts

Measured in Studio 0.751.0.7511598 Play on server and client, 2026-12-22 (harness `out/relay-coverage/cast-text/probe`), unless a line says Inference.
Server and client gave the same text for every row.

This page owns the wording for arguments of Instance methods.
Datatype constructors and methods have their own texts, in [datatype errors](datatype-errors.md), and explicit nil for an Instance parameter is in [nil arguments](nil-arguments.md).

## Refusals

- A missing or nil argument is `Argument 1 missing or nil`.
- Any other value of the wrong kind is `Unable to cast <kind> to <type>`.
- An Instance parameter given something else is `Unable to cast value to Object`; a userdata from `newproxy` is the null object there.
- The members listed in `MEMBERS_NAMING_THE_CLASS` answer the null object, or an Instance of another class, with `Argument 1 is invalid: expected 'Player' instance type`, naming their declared class, before any side check.
- An Instance list given something that is not a table is `Expected table argument, got <Luau type>`: `vector` for a Vector3 and `userdata` for a CFrame, a Color3, an Instance or an EnumItem.
- A `buffer` parameter given anything else is `Argument 1 missing or nil`.
- `<type>` is the name in the API dump, but `CFrame` is `CoordinateFrame`.

| Value | `<kind>` |
| --- | --- |
| boolean | `bool` |
| number | `double` |
| string | `string` |
| `{}` or a table with a value at 1 | `Array` |
| any other table | `Dictionary` |
| function | `Function` |
| thread, or a userdata from `newproxy` | `null` |
| buffer | `buffer` |
| CFrame | `CoordinateFrame` |
| EnumItem | the name of its enum, such as `Material` |
| Instance | `Instance` |
| any other datatype | its `typeof` |

## Conversions

- `string` accepts every kind and stores its text.
  A number or a boolean prints as `tostring` does, a table is `{}`, a function `function`, a thread `nil`, a buffer `buffer { Size = 1 }`, a Vector3 `1, 2, 3`, an Instance `Instance` and an EnumItem its item name.
- `bool` accepts a number, where only 0 is false, and `"true"`, `"True"` and `"false"`.
  `"1"`, `"0"` and `""` are refused.
  Other capitalizations are accepted too (Inference).
- `int`, `int64`, `float`, `double` and `User` accept a boolean as 0 or 1.
- `Array` and `Dictionary` accept `{}` and refuse a filled table of the other kind, `Unable to cast Dictionary to Array`.
- `ContentId` accepts neither a number nor any other kind but a string.
- `Content` accepts a number (measured on `WrapDeformer:SetCageMeshContent`).
  Rook reads it as the URI with that text and refuses a string (Inference).
- `Function` accepts a thread as nil, measured on `UIDragDetector:SetDragStyleFunction`.
  A method that needs its function answers a thread with `Argument 1 missing or nil` (Inference).

`IsA`, `HasTag`, `WaitForChild` and `HttpService:JSONDecode` convert their string the same way.

## Members with their own text

| Call | Text |
| --- | --- |
| `Folder:QueryDescendants({})` | `<script>:<line>: invalid argument #2 (string expected, got table)` |
| `Folder:QueryDescendants()` | `<script>:<line>: missing argument #2 (string expected)` |
| `Random:NextInteger("x", 2)` | `<script>:<line>: invalid argument #2 (number expected, got string)` |
| `Path2D:SetControlPoints({ 1 })` | `Variant cast failed` |
| `Model:AddPersistentPlayer(folder)` | `PersistentPerPlayer player not specified.` |
| `StyleSheet:InsertStyleRule(folder)` | `InsertStyleRule(): Expected StyleRule, got nil` |
| `Terrain:ReadVoxels(5, 4)` | `Argument 1 missing or nil` |
| `EditableMesh:GetPosition(true)` | `Unexpected EditableMesh id type. Expected Vertex id, received value that doesn't appear to be an id` |
| `Animator:ApplyJointVelocities("x")` or a dictionary | `motors must be an array.` |
| `Animator:ApplyJointVelocities({ part })` | `Value at index 1 was not a Motor6D.` |

The two `ApplyJointVelocities` rows come from harness `out/relay-coverage/world-batches/motion-play`.

## Known limits

- `TweenService:Create(part, 5, {})` is `Unable to cast double to TweenInfo` in Studio and `Argument 2 missing or nil` in Rook.
- `Players:GetPlayerByUserId(true)` looks for the user 1, which is the ID of Rook's first local player.
- `EditableMesh` gives its id text for any number too small to be one of Rook's ids; only `true` was measured, and only for a vertex.

## Code

`crates/rook-lua/src/runtime/ctx/args.rs` converts arguments and names kinds, `crates/rook-lua/src/runtime/ctx/errors.rs` owns the texts Luau itself raises, and `crates/rook-lua/src/tests/scripting/errors.rs` covers both.
