# Property writes

Written on 2026-12-22 from saved Studio captures and the pinned API dump.

## References to an instance of another class

A property that holds an instance accepts only the class the dump declares for it.
Anything else raises `Expected <class> got <class given> for <owner>.<property>.` and leaves the property as it was.
Studio showed this text for `Sound.SoundGroup`; the other properties follow it by Inference.
The queued harness probes `part-properties/joints`, `model`, `constraint-properties` and `workspace-lighting/camera_terrain_time` cover joints, `Model.PrimaryPart`, constraint attachments and `Workspace.CurrentCamera`.

## Text and booleans on a number property

Text that is no number and a boolean both become 0.
Studio showed this in the conformance case `instance/property_coercion`.

## nil on a number property

The property becomes 0 and the script goes on.
The output gets a warning, `value of type nil cannot be converted to a number`, followed by the stack as information rows, and `LogService.MessageOut` hears each of them.
Two Studio 0.751.0.7511605 sessions showed this for float, double and integer properties, from a direct write and inside `pcall` (probe `log_cast`, set `stack`).
The stock A-Chassis Tune names no `RAntiRoll`, which a `BodyGyro`'s `D` takes, so its cars rely on the script going on.

## Frames that are not finite

A part given a NaN position goes to a height of -1,000,000, as observed in Studio 0.744.
The queued probe `part-properties/part_frames` measures the other components.
`C0` or `C1` written with a position that is not finite, or a rotation holding NaN, is identity.
A non-finite `Motor6D.Transform` is kept and leaves `Part1` with no position, and moving `Part1` then sends the root to that same height (Observed: `studio-queue-5/avatar`, `non_finite_joints`).

## NUL in Instance.Name

Writing a `Name` that holds a NUL character keeps only what comes before the first one, so `"A\0B"` becomes `"A"` and `"\0"` becomes empty.
A Script named that way still runs (two Studio 0.751.0.7511605 Play sessions, 2026-12-28).
