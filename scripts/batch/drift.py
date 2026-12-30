import pathlib
import re
import sys

PLAYED = pathlib.Path("/data/runner/studio/out/regress")
NUMBER = re.compile(r"(?<![\w.])-?\d+\.?\d*(?:e-?\d+)?")
LEAST = 0.3
SHARE = 0.03
GROWTH = 1.3
MARGIN = 0.02
RESTLESS = "be633-radius"


def rows(path):
    if not path.exists():
        return []
    return [
        line.rstrip()
        for line in path.read_text(errors="replace").splitlines()
        if not line.startswith("-- ")
    ]


def split(row):
    return NUMBER.sub("#", row), [float(n) for n in NUMBER.findall(row)]


def apart(a, b):
    return max((abs(x - y) for x, y in zip(a, b, strict=False)), default=0.0)


def moved(studio1, studio2, before, now):
    if now == before or now in (studio1, studio2):
        return None
    (words1, one), (words2, two), (was, old), (words, new) = map(
        split, (studio1, studio2, before, now)
    )
    if was != words1:
        return None
    if words != words1:
        return None if words == words2 else float("inf")
    far, near, spread = (
        min(apart(one, new), apart(two, new)),
        min(apart(one, old), apart(two, old)),
        apart(one, two),
    )
    size = max(map(abs, one), default=0)
    if far > near * 2 + LEAST and far > spread * 2 + LEAST and far > SHARE * size:
        return far - near
    return None


def distance(studio1, studio2, native):
    (words1, one), (_, two), (words, new) = map(split, (studio1, studio2, native))
    if words != words1 or not one or len(one) != len(two):
        return None
    return min(
        sum(abs(a - b) for a, b in zip(side, new, strict=True)) / len(one)
        for side in (one, two)
    )


def played(key):
    return {
        folder.name.rsplit("-", 2)[0]: folder
        for folder in (PLAYED / key).iterdir()
        if folder.is_dir()
    }


def compare(old, new):
    before, now = played(old), played(new)
    for name in sorted(before.keys() & now.keys()):
        for path in now[name].glob("*/*/native1/**/*.txt"):
            native = next(p for p in path.parents if p.name == "native1")
            row = path.relative_to(native)
            last = next(before[name].glob(f"*/*/native1/{row}"), None)
            if not last:
                continue
            sides = [
                rows(native.parent / "studio1" / row),
                rows(native.parent / "studio2" / row),
                rows(last),
                rows(path),
            ]
            if len({len(side) for side in sides}) != 1:
                continue
            for lines in zip(*sides, strict=True):
                yield name, lines


def main():
    accepted = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else None
    allowed = accepted.read_text().split() if accepted and accepted.exists() else []
    moves, spans = [], {}
    for name, lines in compare(*sys.argv[1:3]):
        further = moved(*lines)
        if further is not None:
            moves.append((further, name, lines))
        studio1, studio2, before, now = lines
        pair = [distance(studio1, studio2, native) for native in (before, now)]
        if None not in pair:
            spans.setdefault(name, []).append(pair)
    found = {}
    for further, name, lines in sorted(moves, key=lambda f: -f[0]):
        found.setdefault(name, []).append((further, lines))
    for name, moves in found.items():
        further, (studio, _, before, now) = moves[0]
        print(f"FURTHER {name:28} {len(moves)} rows, worst by {further:.2f}")
        for side, line in (("studio", studio), ("before", before), ("now", now)):
            print(f"        {side:7}{line[:150]}")
    print(
        f"further from Studio: {sum(map(len, found.values()))} rows in {len(found)} sets"
    )
    away = []
    for name, pairs in sorted(spans.items()):
        before, now = (sum(side) / len(pairs) for side in zip(*pairs, strict=True))
        if now > before * GROWTH + MARGIN and not name.startswith(RESTLESS):
            known = name in allowed
            print(
                f"AWAY {name:28} {before:.3f} -> {now:.3f}{' accepted' if known else ''}"
            )
            away += [] if known else [name]
    sys.exit(3 if away else 0)


main()
