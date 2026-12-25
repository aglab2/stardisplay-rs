#!/bin/sh
set -eu
source=$(cd "$(dirname "$0")" && pwd)/stardisplay-elevator
target=/usr/local/bin/stardisplay-elevator
echo "Installing $target, which lets Star Display open the memory of your emulators."
sudo sh -c 'install -m755 "$1" "$2" && setcap cap_sys_ptrace=ep "$2"' sh "$source" "$target"
echo "Done."
