#!/bin/sh
# Sourced by the player scripts after changing into player/.
export WORLD="${WORLD:-$PWD/../fixtures/clearview.rbxl}"
case "$WORLD" in
/*) ;;
*) WORLD="$PWD/$WORLD" ;;
esac
if [ ! -r "$WORLD" ]; then
  echo "Place missing at $WORLD. Set WORLD to the path of a local .rbxl or .rbxlx file." >&2
  exit 1
fi
mkdir -p ../out/clearview ../out/tab
