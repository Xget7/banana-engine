#!/usr/bin/env python3
import argparse
import hashlib
import os
import re
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
INTEGRATE = "/data/runner/integrate"
TOOLS = "/data/runner/evidence/tools"
SSH = [
    "ssh",
    "-o",
    "ConnectTimeout=10",
    "-o",
    "ServerAliveInterval=15",
    "-o",
    "ServerAliveCountMax=4",
]


def say(text):
    print(time.strftime("%H:%M:%S"), text, flush=True)


def run(work, *stages):
    running = {}
    try:
        for name, silent, total, command in stages:
            log = work / f"{name}.log"
            say(f"{name}: ends within {total / 60:g} min, log {log}")
            guard = [
                sys.executable,
                str(HERE / "guard.py"),
                str(silent),
                str(total),
                str(log),
                *command,
            ]
            running[name] = subprocess.Popen(guard), log, time.monotonic()
        while running:
            time.sleep(0.2)
            for name, (process, log, start) in list(running.items()):
                if process.poll() is None:
                    continue
                del running[name]
                if process.returncode:
                    lines = [
                        line
                        for line in log.read_text(errors="replace").splitlines()
                        if line.strip()
                    ]
                    say(
                        f"STOPPED at {name}, exit {process.returncode}, nothing was left waiting"
                    )
                    print("\n".join(line[:200] for line in lines[-15:]), flush=True)
                    sys.exit(1)
                say(f"{name}: ok in {time.monotonic() - start:.0f} s")
    finally:
        for process, _, _ in running.values():
            process.terminate()
        for process, _, _ in running.values():
            process.wait()


def shell(text):
    return ["bash", "-o", "pipefail", "-c", text]


def fill(record, files):
    text = record.read_text()
    for slot, name in (("SIM", "browser.wasm"), ("DRAW", "draw_bg.wasm")):
        digest = hashlib.sha256((files / name).read_bytes()).hexdigest()[:16]
        text = re.sub(f"`{slot}`", f"`{digest}`", text)
    record.write_text(text)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("number", type=int)
    parser.add_argument("record", type=Path)
    parser.add_argument("commits", nargs="*")
    parser.add_argument("--sets", required=True)
    parser.add_argument("--resume", action="store_true")
    given = parser.parse_intermixed_args()
    if bool(given.commits) == given.resume:
        parser.error("name the commits of a new batch, or --resume one that was placed")
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    host, engine, results = (
        os.environ["BANANA_RUNNER"],
        os.environ["BANANA_ENGINE"],
        Path(os.environ["WORK"]),
    )
    batch, branch = f"b{given.number}", f"studio-batch{given.number}-wip"
    work = results / f"{batch}-land"
    work.mkdir(parents=True, exist_ok=True)
    mirror = f"ssh://{host}/data/runner/banana-engine.git"
    page = ["bash", str(HERE / "page.sh")]
    ship = [
        "bash",
        str(HERE / "ship.sh"),
        str(given.number),
        batch,
        str(given.record.resolve()),
    ]
    sets = shlex.join(given.sets.split())

    run(
        work,
        ("ready", 60, 60, [*page, "ready"]),
        (
            "record",
            60,
            60,
            shell(
                f"[ -s {shlex.quote(str(given.record))} ] && [ ! -e {shlex.quote(engine)}/web/graphics-before-batch{given.number} ]"
            ),
        ),
        (
            "editor",
            60,
            60,
            ["curl", "-sSf", "-m", "10", "-o", "/dev/null", "http://127.0.0.1:4197/"],
        ),
    )
    if not given.resume:
        run(
            work,
            (
                "mirror",
                60,
                120,
                shell(
                    f"cd {shlex.quote(engine)} && git fetch -q origin +main:refs/tmp/github-main && git push -q {mirror} refs/tmp/github-main:refs/heads/main"
                ),
            ),
        )
        place = shlex.join(
            [
                *SSH,
                host,
                shlex.join(["bash", "-s", "--", str(given.number), *given.commits]),
            ]
        )
        run(
            work,
            (
                "place",
                300,
                600,
                shell(f"{place} < {shlex.quote(str(HERE / 'place.sh'))}"),
            ),
        )
    run(
        work,
        (
            "build",
            1500,
            1800,
            [*SSH, "-n", host, f"timeout 1700 bash {INTEGRATE}/{batch}-build.sh"],
        ),
    )
    gate = (
        f"flock -w 3500 {INTEGRATE}/batch.lock true && cd /data/runner/agents/solids && "
        f'{{ grep -qs "^ok " {INTEGRATE}/{batch}-gate || timeout 3500 nice bash {TOOLS}/batch.sh {batch} {sets} > {INTEGRATE}/{batch}-batch.log 2>&1; '
        f"cat {INTEGRATE}/{batch}-gate {INTEGRATE}/{batch}-further.log; tail -n 12 {INTEGRATE}/{batch}-regress.log; "
        f'grep -E "FAILED|panicked|exit [1-9]" {INTEGRATE}/{batch}-check.log {INTEGRATE}/merge/test.log; grep -q "^ok " {INTEGRATE}/{batch}-gate; }}'
    )
    run(
        work,
        ("gate", 3600, 3600, [*SSH, "-n", host, gate]),
        ("page", 600, 900, [*page, batch, branch]),
    )
    fill(given.record, results / batch)
    run(work, ("ship", 300, 900, ship))
    say(f"batch {given.number} is installed")


main()
