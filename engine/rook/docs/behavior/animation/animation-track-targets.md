# AnimationTrack targets

Measured against Studio 0.751.0.7511598 on 2026-12-22, two Play sessions with equal rows (`track-targets`).

`AnimationTrack` declares `GetTargetNames`, `GetTargetInstance` and `SetTargetInstance`, and that build refuses every valid call to them.

| Member | Error after the argument checks |
| --- | --- |
| `GetTargetNames` | `AnimationTrack:GetTargetNames is not available yet!` |
| `GetTargetInstance` | `AnimationTrack:GetTargetInstance is not available yet!` |
| `SetTargetInstance` | `AnimationTrack:SetTargetInstance is not available yet!` |

Rook raises the same texts and keeps no targets, so a clip always drives the joint it names.

## Validation

- `GetTargetInstance` without a name, and `SetTargetInstance` without arguments, raise `Argument 1 missing or nil`.
- A number or a table passes the cast of `name`.
- `SetTargetInstance` without a target raises `Argument 2 missing or nil`, and a string target raises `Unable to cast value to Object`.
- A nil target, a Folder and a part outside the rig all pass the checks and get the refusal.

## Limits

One Studio build.
A later build or a flag may switch the members on.
