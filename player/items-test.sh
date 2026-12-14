#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./world.sh
exec node tests/city.mjs items
