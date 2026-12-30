#!/usr/bin/env python3
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

silent, total, log, command = (
    float(sys.argv[1]),
    float(sys.argv[2]),
    sys.argv[3],
    sys.argv[4:],
)


def members(group):
    found = []
    for pid in filter(
        str.isdigit, os.listdir("/proc") if os.path.isdir("/proc") else []
    ):
        try:
            if os.getpgid(int(pid)) == group:
                found.append(int(pid))
        except (ProcessLookupError, PermissionError):
            pass
    return found


def stacks(group):
    with open(log + ".stacks", "w") as out:
        for pid in members(group):
            try:
                command = Path(f"/proc/{pid}/cmdline").read_text().replace(chr(0), " ")
                out.write(f"== {pid} {command[:200]}\n")
                for task in os.listdir(f"/proc/{pid}/task"):
                    at = f"/proc/{pid}/task/{task}/"
                    name = Path(at + "comm").read_text().strip()
                    fields = Path(at + "stat").read_text().rsplit(")", 1)[1].split()
                    out.write(
                        f"  {name}: state {fields[0]}, cpu {(int(fields[11]) + int(fields[12])) / 100:g} s, in {Path(at + 'wchan').read_text()}\n"
                    )
            except OSError:
                pass


def end(group):
    for sign in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(group, sign)
        except (ProcessLookupError, PermissionError):
            return
        time.sleep(2)


with open(log, "wb") as out:
    child = subprocess.Popen(
        command,
        stdout=out,
        stderr=subprocess.STDOUT,
        stdin=subprocess.DEVNULL,
        start_new_session=True,
    )
for sign in (signal.SIGTERM, signal.SIGINT):
    signal.signal(sign, lambda *_: (end(child.pid), sys.exit(130)))
start = moved = time.monotonic()
size = 0
while child.poll() is None:
    time.sleep(0.5)
    now = time.monotonic()
    if os.path.getsize(log) != size:
        size, moved = os.path.getsize(log), now
    why = (
        f"silent for {silent:g} s"
        if now - moved > silent
        else f"over {total:g} s"
        if now - start > total
        else None
    )
    if why and child.poll() is None:
        try:
            stacks(child.pid)
        finally:
            end(child.pid)
        with open(log, "a") as out:
            out.write(f"\nGUARD ended it: {why}\n")
        print(
            f"GUARD {why}: {' '.join(command)[:120]}; last line: "
            + (
                [
                    line
                    for line in Path(log).read_text(errors="replace").splitlines()
                    if line.strip()
                ][-2:]
                or [""]
            )[0][:160]
        )
        sys.exit(124)
sys.exit(child.returncode if child.returncode >= 0 else 128 - child.returncode)
