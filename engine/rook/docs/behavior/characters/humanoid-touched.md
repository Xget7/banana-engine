# Humanoid.Touched

Measured in Studio 0.751 on 2026-12-25, with R6 and R15 characters, on the server and the client.

- It fires with `(otherPart, humanoidPart)` when a part that is a direct child of the Humanoid's model begins a touch: limbs, the torso, the head, `HumanoidRootPart` and parts glued on.
- It runs right after that limb's own `Touched`, so before the other part's when the limb was made first.
- The model's own parts and its accessory handles are never reported as `otherPart`. A held tool's `Handle` is.
- A part inside an accessory or a tool does not report as `humanoidPart`.
- `CanTouch` off on either part reports nothing. `CanCollide` off on the limb changes nothing.
- A dead Humanoid still reports.
- Standing still reports nothing. Walking on an R15 rig reports many brief floor contacts, which Rook does not imitate.
- A rig with HipHeight 0 repeats its floor contacts in Studio, and Rook reports each once.
- A rig walking into a wall touches it with the same limbs in both.
  How many times each limb repeats differs, also between two sessions of Studio (set `joints-touched`).
  The states of a HipHeight 0 rig are the same in both, with and without leg parts (set `be626-hip0`).
  Both rest at the same height, in Freefall, and neither jumps, so what repeats in Studio is the floor contact of a rig at rest.
- In `joints-touched` the feet and lower legs of the HipHeight 2 rig end exactly on the floor's surface.
  Rounding decides which of them touch: Studio names the lower legs, Rook also the feet.

## The floor a humanoid stands on

A humanoid's `HumanoidRootPart` touches the part it stands on, although `HipHeight` or its legs hold it above.
`HumanoidRootPart.Touched`, the floor's `Touched` and `Humanoid.Touched` all fire for it, and a jump ends it with `TouchEnded` until the landing.

In Rook a humanoid this world simulates stands on the floor its states feel.
For a character another machine simulates, the floor is felt under where its root is.
