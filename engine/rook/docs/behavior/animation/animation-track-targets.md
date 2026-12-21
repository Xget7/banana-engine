# AnimationTrack targets

Not yet checked against Studio: written on 2026-12-20 from the pinned reflection database and the local Creator Hub snapshot (updated 2026-12-18), with every behavior marked Inference.

`AnimationTrack` declares `GetTargetNames`, `GetTargetInstance` and `SetTargetInstance` in the pinned reflection for Roblox 0.744.0.7441077 (`members.json`, SHA-256 `27cc3751...`), but the local Creator Hub snapshot does not document them on [AnimationTrack](https://create.roblox.com/docs/en-us/reference/engine/classes/AnimationTrack) (`engine-api/classes/AnimationTrack.md`, SHA-256 `e3eeffb3...`).
No declaration, description or example exists for them in the library, so what they mean is inferred from their names and signatures.
The implementation lives in `rook_lua`'s `animation::track` (the per-track store and pose matching) and `methods::animation::tracks` (the Luau members), tested inline in `animation::tests`.

## Members

| Member | Signature | Behavior |
| --- | --- | --- |
| `GetTargetNames` | `(): Array` | The names that have a target, as a sorted Lua array of strings. |
| `GetTargetInstance` | `(name: string): Instance` | The instance bound to `name`, or nil. |
| `SetTargetInstance` | `(name: string, target: Instance): ()` | Binds `name` to `target`; an explicit nil clears the name. |

## Stored state

- Targets are runtime state kept per AnimationTrack by instance id, as its parameters are; they are not a DOM property, not serialized and not replicated.
- One target per name: setting a name again replaces it, and clearing removes it (Inference: the setter's name and the getter's single result).
- The names are kept ordered, so `GetTargetNames` returns the same array on every call (Inference: the declaration only says `Array`).
- Targets survive `Play`, `Stop` and replay, and are forgotten with the track when it or its Animator is destroyed.
- `GetTargetInstance` returns the stored instance even after it is destroyed, because an Instance reference stays valid; a destroyed target then matches no live joint (Inference).

## Pose evaluation

A KeyframeSequence's Pose names are matched to a Motor6D's `Part0` and `Part1` names when a joint is posed.
A target set for a name stands in for that name on that track:

- with no target for the name, the clip's name must equal the part's `Name`;
- with a target, the target must be the joint's `Part0` or `Part1` instance instead.

Because the store is per track, two tracks can map the same name to different instances, and each is matched with its own map.
A remapped joint is posed by the normal blend, and the joint that the name used to reach goes back to its rest pose when no other track poses it.
Matching still covers Motor6D joints only.
Animation graphs are not implemented, so a target drives no graph node and `GetParameterDefaults` stays empty.

## Validation

- `name` is cast as a string; a missing or non-string argument uses the standard argument error.
- `target` is cast as an Object: a missing argument raises `Argument 2 missing or nil`, an explicit nil is accepted and clears the name, and anything but an Instance raises `Unable to cast value to Object`.
- On a track Rook did not load, `GetTargetNames` returns an empty array, `GetTargetInstance` returns nil and `SetTargetInstance` does nothing.

## Known limits

- No Studio comparison was run, so no behavior is measured; the semantics above are Inference.
- The Creator Hub snapshot documents none of the three members, so there is no published behavior to compare against.
- Whether Studio accepts a nil target, and what its error text is for a bad name or target, is unmeasured.
- Targets are per track and are not replicated to other clients.
- The guide is not yet listed in `docs/README.md`, which another session is editing.

## Verification

`cargo test --locked --offline -p rook-lua --lib animation::tests -j 3` is 31 passed, including four new cases:

- `targets_read_back_sorted_and_clear_by_name` covers sorted names, a missing name, replacement, clearing, and the empty list.
- `a_target_stands_in_for_its_name_when_matching_a_joint` covers name matching with and without a target, and a target that does not match.
- `a_target_remaps_the_joint_a_pose_goes_to` poses a synthetic two-joint rig, remaps the pose to the other joint, and verifies both the new joint's pose and the old joint's return to rest after clearing.
- `targets_read_back_across_playback_and_go_with_a_forgotten_track` covers Play, Stop, replay and track destruction.

The full `cargo test --locked --offline -p rook-lua --lib -j 3` run is 681 passed and 5 failed, all five in `api::methods::gui::chat_window` from another session's untracked `chat_window.rs`.
`cargo clippy -p rook-lua --lib -- -D warnings` reports nothing in the files changed here, and fails only on other sessions' in-flight files.
Scoped `rustfmt --edition 2024 --check` passes on the changed files.
