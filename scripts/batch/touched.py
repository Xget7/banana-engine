#!/usr/bin/env python3
import pathlib
import re
import sys

USES = (
    (r"humanoid|rook-lua-characters|characters/", r"Humanoid"),
    (r"ownership|rook-net/", r"SetNetworkOwner|GetNetworkOwner"),
    (r"rook-physics/src/contacts|vendor/rapier3d", r"\.Touched|TouchEnded|CollisionSummar|Friction|Elasticity"),
    (r"rook-physics/src/(joints|assembly|step|lib)|vendor/rapier3d", r"Constraint|ApplyImpulse|Assembly(Linear|Angular)Velocity"),
    (r"sensing", r"Sensor"),
    (r"rook-navigation|pathfinding", r"PathfindingService"),
    (r"animat", r"LoadAnimation|AnimationTrack"),
    (r"rook-gui/|rook-lua-interface", r"ScreenGui|SurfaceGui|BillboardGui"),
    (r"rook-lua/src/api/luau", r"coroutine\."),
)


def touched(changed, sets):
    code = [path for path in changed if path.endswith((".rs", ".luau")) and "/tests" not in path]
    uses = [used for area, used in USES if any(re.search(area, path) for path in code)]
    if not uses:
        return []
    wanted = re.compile("|".join(uses))
    names = set()
    for probe in sets.rglob("probes/*.luau"):
        parts = probe.relative_to(sets).parts
        name = "_".join(parts[: parts.index("cases")])
        if name not in names and wanted.search(probe.read_text(errors="replace")):
            names.add(name)
    return sorted(names)


if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/data/runner/studio/sets")
    print(*touched(sys.stdin.read().split(), folder))
