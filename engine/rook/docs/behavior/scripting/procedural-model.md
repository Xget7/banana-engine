# ProceduralModel

Not yet checked against Studio: written from the local Creator Hub snapshot
on 2026-12-19 (reflection 0.744.0.7441077); automated tests are offline.

## Class and properties

Creator-docs mark `ProceduralModel` a creatable `Model` subclass with
`Generator` (ModuleScript reference), `Size` (Vector3, default `12, 12, 12`)
and `GenerationError` (string).
The pinned reflection marks
`GenerationError` read-only, and Rook keeps that access: a script reads the
message, and a write raises `Unable to assign property GenerationError.
Property is read only`.
Creator-docs mark it ReadWrite, but the pinned API
data is authoritative until a Studio recording proves otherwise, and none
exists.
Engine generation updates it internally without journaling, and the
next successful generation clears it. `GeneratedFolder` is creatable and is
the container for generation output.

## Generator modules and scheduling

A generator is a ModuleScript returning a table with `Attributes` defaults
and `OnGenerate(parameters, targetContainer)`.
Rook tracks every
ProceduralModel in the DataModel:

- Assigning `Generator`, changing `Size`, changing any attribute on the
  model, changing `Generator.Source`/`Sandboxed`/`Capabilities`, or moving
  a model into the DataModel marks it dirty.
  Clearing `Generator` cancels
  pending work and preserves existing content; non-DataModel instances don't
  generate.
- Scheduled generation runs once per frame before simulation bindings in
  `run_service::step` (the same place tests and the engine frame loop call).
  Missing generator default attributes are added to the model; Then
  `OnGenerate` receives a table with `Attributes` (current model attributes),
  `Size` (the model's Size normalized by Scale) and `Pause()` (a callable
  no-op in Rook), plus a detached `GeneratedFolder` as `targetContainer`.
- Children parented to `targetContainer` are moved into a `GeneratedFolder`
  child of the model (created once and reused); previous generated children
  are destroyed first. `GeneratedFolder:SetPrimaryPart(part)` records a
  BasePart that is a descendant of the folder it is called on, and repeated
  calls replace the record (the last one wins).
  Migration sets the model's
  `PrimaryPart` to the recorded part only when that part still exists and is
  still inside the migrated folder, and clears a previous primary that
  pointed into the folder first.
  A later generation that records no part
  leaves `PrimaryPart` empty, and a failed generation clears it too.
  An
  argument that is not an instance raises `Argument 1 missing or nil` or the
  instance cast error; a non-BasePart raises
  `Parameter 1 must be BasePart in SetPrimaryPart.`; a BasePart outside the
  folder raises `Parameter 1 must be a BasePart inside this GeneratedFolder.`.
  A record made on a GeneratedFolder that is not a generation target is
  never applied.
- A module that fails to load, returns no table or no `OnGenerate` function,
  or whose `OnGenerate` throws sets `GenerationError` to a non-empty message,
  clears the generated folder's contents as Rook's error placeholder, and
  returns failure.
  Loading errors are kept out of script output.
  On the next
  successful generation `GenerationError` is cleared to the empty string.

## Methods

- `ProceduralModel:ForceGeneration()` returns a boolean.
  With nothing pending
  it returns `true` without regenerating.
  Otherwise it runs the generator
  synchronously and returns whether it succeeded; failure or timeout returns
  `false`, records `GenerationError`, and re-queues normal scheduled
  generation.
  Calling it while any `OnGenerate` callback is on the stack
  raises `ForceGeneration cannot be called from inside OnGenerate`.
- `ProceduralModel:WaitForGenerationAsync()` returns a boolean and raises
  `ProceduralModel is not in the DataModel` when the model is not a
  DataModel descendant.
  It runs pending generation synchronously (Rook's
  non-yielding approximation), returns `false` on failure and when the model
  left the DataModel during generation, and otherwise returns whether
  `GenerationError` is empty.

## Limits and inference

Rook does not yield during generator execution; `Pause` is a no-op, a
generator that yields is outside the tested path, and generation does not
implement Studio's per-frame timeout or undo grouping.
Generated output is
always under a `GeneratedFolder` child named after its class, and cleaning
stale generator-default attributes removed from the module is not
implemented.
The error placeholder's exact Studio contents, `OnGenerate`
property/attribute edge cases, sandbox capability enforcement and Studio
pixel/edit-time behavior were not measured; WASM builds were not tested for
this slice.
For `SetPrimaryPart`, Studio was not recorded either: the exact
argument error wording, whether it accepts a part before the part is
parented into the folder, what it does on a GeneratedFolder that is not a
generation target, and whether it clears a model primary after a failed
regeneration are Inference from the Creator Hub description and Rook's own
tests.
