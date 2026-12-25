#!/usr/bin/env bash
# Usage: licenses.sh <LICENSES.html>, with cargo-about installed
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cargo about generate --fail --manifest-path "$root/crates/app/Cargo.toml" -c "$root/tools/release/about.toml" "$root/tools/release/about.hbs" |
  FONT=$root/crates/app/assets/LiberationMono-LICENSE perl -pe '
    BEGIN { local $/; open my $f, "<", $ENV{FONT} or die; $font = <$f>; $font =~ s/&/&amp;/g; $font =~ s/</&lt;/g }
    s/\@FONT_LICENSE\@/$font/' > "$1"
