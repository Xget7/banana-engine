#!/usr/bin/env python3
import os
import re
import sys

here = os.path.dirname(os.path.abspath(__file__))
args = [a for a in sys.argv[1:] if "NODERAWFS" not in a and "EXIT_RUNTIME" not in a]
# Compile upstream C++ at link time so the normal offline build needs no
# additional package manager or runtime fetch.
opt = here + "/vendor/meshoptimizer/"
args += [
    "-O1" if os.environ.get("FAST") == "1" else "-O3",
    "-DNDEBUG",
    opt + "simplifier.cpp",
    opt + "vcacheoptimizer.cpp",
    "-sMAXIMUM_MEMORY=4GB",
]
# What the page may call: main and every function browser.rs exports, read from the source, so a new
# `#[unsafe(no_mangle)] pub fn` is exported without a second list to keep.
with open(here + "/browser.rs") as source:
    names = re.findall(
        r'#\[unsafe\(no_mangle\)\]\s*pub\s+(?:unsafe\s+)?(?:extern\s+"C"\s+)?fn\s+(\w+)',
        source.read(),
    )
if not names:
    sys.exit("link.py: browser.rs exports no functions; has the attribute changed?")
exports = ["_main"] + ["_" + name for name in names]
os.execvp(
    "em++",
    [
        "em++",
        *args,
        "--js-library",
        here + "/host.js",
        "-sENVIRONMENT=worker",
        "-sMODULARIZE=1",
        "-sEXPORT_NAME=Rook",
        "-sEXIT_RUNTIME=0",
        "-sFORCE_FILESYSTEM=1",
        "-sEXPORTED_RUNTIME_METHODS=HEAPU8,UTF8ToString,FS",
        "-sEXPORTED_FUNCTIONS=" + ",".join(exports),
    ],
)
