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

## Frames that are not finite

A part given a NaN position goes to a height of -1,000,000, as observed in Studio 0.744.
The queued probe `part-properties/part_frames` measures the other components.
