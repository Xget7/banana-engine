# ProceduralModel

Checked against Studio 0.751 on 2026-12-22, in two Play sessions.
The arguments of `SetPrimaryPart`, the refusal of `WaitForGenerationAsync` outside the DataModel and the scheduling and failure rows of probe `procedural_generation` (harness `out/relay-coverage/studio-queue`, set `generation-analysis`) are measured.
The rest was written from the local Creator Hub snapshot on 2026-12-19 (reflection 0.744.0.7441077).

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
Engine generation updates it, which fires its changed signal and replicates, and the next successful generation clears it. `GeneratedFolder` is creatable and is
the container for generation output.

## Generator modules and scheduling

A generator is a ModuleScript returning a table with `Attributes` defaults
and `OnGenerate(parameters, targetContainer)`.
Rook tracks every
ProceduralModel in the DataModel:

- Assigning `Generator`, changing `Size`, changing any attribute on the
  model, changing `Generator.Source`/`Sandboxed`/`Capabilities`, or moving
  a model into the DataModel marks it dirty.
  Clearing `Generator` cancels running work and keeps existing content, and the next scheduled step empties `GenerationError` and gives waiters `true` (measured).
  Instances outside the DataModel don't generate.
- A generator module stays loaded between generations, so its state persists, and changing its `Source`, `Sandboxed` or `Capabilities` loads it again (the first is measured).
- A generator module and its `OnGenerate` may yield, and generation is complete when `OnGenerate` returns (Creator Hub).
  A parameter change while a generation is yielded cancels it and starts again with the new values on the next frame (Creator Hub).
  Threads that wait for the model stay waiting for the restarted generation (Inference).
  Leaving the DataModel, being destroyed or losing its `Generator` cancels a yielded generation, and its waiters get `false`.
  Only the first of those is documented.
- A client does not generate for a change that arrived by replication, because it receives the server's generated instances (Inference).
  A change made on the client generates there.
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
  Every step of a migration is an ordinary tree change: it fires signals, replicates and reaches physics and rendering.
  Migration sets the model's
  `PrimaryPart` to the recorded part only when that part still exists and is
  still inside the migrated folder, and clears a previous primary that
  pointed into the folder first.
  A later generation that records no part
  leaves `PrimaryPart` empty, and a failed generation clears it too.
  Only a left out argument raises, with `Argument 1 missing or nil`.
  An explicit nil, an instance that is not a BasePart, a part outside the folder, a part in another GeneratedFolder and a destroyed part are all accepted and return nothing (measured on a folder a script made).
  Rook records none of those, so an earlier record stays (Inference).
  A record made on a GeneratedFolder that is not a generation target is
  never applied.
- A module that fails to load, returns no table or no `OnGenerate` function,
  or whose `OnGenerate` throws sets `GenerationError` to a non-empty message,
  empties the generated folder, and
  returns failure.
  A module that fails to load reports `Error loading Generator module` (measured with a module that has no source).
  Loading errors are kept out of script output.
  On the next
  successful generation `GenerationError` is cleared to the empty string.

## Methods

- `ProceduralModel:ForceGeneration()` returns a boolean.
  With nothing pending
  it returns `true` without regenerating.
  That includes a call right after a scheduled generation failed, since a failure clears the pending state (Creator Hub).
  Otherwise it runs the generator synchronously and returns whether it succeeded.
  A failure returns `false`, records `GenerationError` and re-queues normal scheduled generation.
  A generator that yields can't finish inside the call, so Rook returns `false` and leaves it to the schedule, as the documentation says of a timeout (Inference).
  Calling it while any `OnGenerate` callback is on the stack
  raises `ForceGeneration cannot be called inside a generator` (measured).
- `ProceduralModel:WaitForGenerationAsync()` returns a boolean and raises
  `ProceduralModel outside the DataModel will not generate, can't wait for generation.` when the model is not a DataModel descendant (measured).
  While a generation is pending or running it yields until that generation ends, even for a generator that never yields (measured).
  It returns `false` on failure and when the model left the DataModel during generation.
  With nothing pending it returns `true`, even after a failed generation (measured, `studio-queue-10/content`, `procedural_placeholder`).

## Limits and inference

`Pause` is a no-op, and generation does not implement Studio's per-frame timeout or undo grouping.
Rook does not place results with `PivotTo` and `ScaleTo`, does not stop threads a generator leaves behind, and passes every model attribute to `OnGenerate`, where the Creator Hub guide passes only the ones the module defines.
Generated output is
always under a `GeneratedFolder` child named `Generated`, and cleaning
stale generator-default attributes removed from the module is not
implemented.
Studio puts a translucent block, twelve edge bars and a `MeshPart` named `OOF!` in place of failed output, and so does Rook (measured, `studio-queue-13/reviews`, `procedural_placeholder_sizes`).
The bars are a quarter of the model's smallest side thick, at most one stud.
The letters fit the model's width and height, and their depth also fits its depth.
The `MeshPart` has Studio's `MeshSize` and no mesh, so it has no letter triangles.
The sizes of the letters can differ from Studio's in the seventh digit.
`OnGenerate`
property/attribute edge cases, sandbox capability enforcement and Studio
pixel/edit-time behavior were not measured; WASM builds were not tested for
this slice.
For `SetPrimaryPart`, whether nil or a part outside clears an earlier record, whether a part set before it is parented into the folder counts, and whether a failed regeneration clears the model's primary are Inference from the Creator Hub description and Rook's own tests.
A probe whose `OnGenerate` sets a valid part, then each of nil, an outside part and a part parented afterwards, and logs the model's `PrimaryPart` once generation ends would settle them.
