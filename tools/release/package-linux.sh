#!/usr/bin/env bash
# Usage: package-linux.sh <folder with the release build> <LICENSES.html> <output.tar.gz>
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
folder=$work/stardisplay; mkdir "$folder"
install -m755 "$1"/{stardisplay,stardisplay-elevator} "$root/tools/release/install-elevator.sh" "$folder"
install -m644 "$root/LICENSE" "$2" "$folder"
install -m644 "$root/crates/app/assets/LiberationMono-LICENSE" "$folder"
tar -C "$work" --owner=0 --group=0 -czf "$3" stardisplay
