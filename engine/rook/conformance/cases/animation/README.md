# Animation clip evaluator diagnostics

Minimal independent Luau probes for `AnimationClipProvider:GetClipEvaluatorAsync`.
Each case runs unchanged in Studio and Rook, touches no workspace or hosted
content, and creates only local temporary animation clips.
`expected/animation/` stays empty until a Studio recording exists: the files
under `observed/animation/` are Rook output, not baselines.

## Grounding

Creator Hub snapshot 2026-12-18T21:25:37Z documents
`AnimationClipProvider:GetClipEvaluatorAsync(assetId: ContentId): ClipEvaluator`
in `engine-api/classes/AnimationClipProvider.md` (SHA-256 `0c228bf6...`, lines
213-237): it fetches the clip, samples it at an arbitrary time to produce a
pose, loads through the same path as `GetAnimationClipAsync`, and uses the
local player animation priority.
Security is None, capabilities are Animation
and thread safety is Unsafe.
The pinned reflection is Roblox 0.744.0.7441077 (`members.json` SHA-256
`27cc3751...`): `GetClipEvaluatorAsync` takes `assetId: ContentId`, returns
datatype `ClipEvaluator` and has the Yields tag.

## Missing contract

`ClipEvaluator` is unresolved in the local Creator Hub: `ground ClipEvaluator`
returns status `unresolved` with no declaration, there is no
`engine-api/datatypes/ClipEvaluator.md` or class page, and full-text search
finds only the `GetClipEvaluatorAsync` prose.
The reflection database lists
only the return datatype name and has no member table for it.
No grounded implementation is possible until these are defined:

1. Public member names and signatures for sampling at a time and reading the
   resulting pose.
2. Pose shape: whether joints are keyed by part name, include the root pose,
   carry `CFrame` or `Transform`, how rest poses and missing joints appear,
   and what units or space apply.
3. Time semantics: negative, zero, duration, past-length, NaN and infinite
   inputs; whether `Loop`, `Priority`, easing or pose weights affect the
   sampled pose.
4. Which temporary and asset content ids are accepted, how missing or failed
   assets error, and whether the evaluator copies the clip or references it.
5. Lifecycle and value behavior: `typeof`, `tostring`, equality, mutation and
   destruction after the source clip or asset changes or is destroyed.

## Cases

| Case | Question |
| --- | --- |
| `clip_evaluator_local_ids` | Does `GetClipEvaluatorAsync` accept a locally registered `rbxtemp://` or `active://` clip id, and what is its `type`, `typeof` and text if it returns a value |
| `clip_evaluator_invalid_inputs` | What does the method return or raise for missing, nil, table, number, malformed and empty arguments |

Neither case guesses member names on the returned value.
Positive pose sampling is withheld until the missing contract is supplied;
the local clip has two keyframes at 0 and 1 seconds with a `LowerTorso` pose
offset from 0 to 2 studs so a later fixture can sample them.

## Running

```sh
cargo run --locked --offline -j 3 --quiet --bin xtask -- conformance run --filter animation/ --observe
```

To record Studio later, run `cargo xtask conformance record --filter animation/`
in a Studio playtest, keep the result under `expected/animation/`, and compare
it with the observed trace.
Never copy an observed trace into `expected/`.
