#!/bin/bash
set -eu
gitdir=$(git -C "${1:?checkout}" rev-parse --absolute-git-dir)
exec python3 - "$gitdir/studio-build.lock" <<'PY'
import os
import signal
import sys
from pathlib import Path

lock = Path(sys.argv[1])
try:
    pid = int(lock.read_text())
    handle = os.pidfd_open(pid)
    process = Path("/proc", str(pid))
    if not (process / "fd/7").samefile(lock) or (process / "comm").read_text().strip() != "timeout":
        sys.exit("refusing to signal an unrelated process")
    signal.pidfd_send_signal(handle, signal.SIGTERM)
except (OSError, ValueError):
    sys.exit("no active build in this checkout")
PY
