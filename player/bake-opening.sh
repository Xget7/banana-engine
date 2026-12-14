#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./world.sh
BAKE_OPENING=1 TIMEOUT=120000 node run.mjs 'play-paced-look-fill-bake&steps=60' >../out/clearview/bake.log 2>../out/clearview/bake.err
