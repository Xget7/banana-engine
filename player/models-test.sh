#!/bin/sh
set -eu
cd "$(dirname "$0")"
export WORLD="${WORLD:-$PWD/../web/baseplate.rbxlx}"
. ./world.sh
exec node tests/city.mjs models
