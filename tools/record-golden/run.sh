#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
orig=$(realpath "$1"); json=$(realpath "$2")
build=$(mktemp -d); trap 'rm -rf "$build"' EXIT
cp "$json" "$build/Newtonsoft.Json.dll"
sm=$orig/StarManager; mi=$orig/MIPSInterpreter
{
  echo 'using System; using System.Linq; namespace StarDisplay { public partial class SaveWriter { static int countStars(byte s, int m) => MemoryManager.countStars(s, m);'
  tr -d '\r' < "$sm/Managers/MemoryManager.cs" |
    awk '/public .*(FixStarCount|WriteToFile|CompleteFile|GetEEPROMFileData|WriteWarp)\(/ { on = 1 } on { print } /^        }/ { on = 0 }'
  echo '} }'
} > "$build/SaveWriter.cs"
# The original blurs the outline with one neighbour counted twice and another left out
sed 's/+ mr + br + bm + br;/+ mr + bl + bm + br;/' "$sm/ViewHelper/ImageProcessing.cs" > "$build/ImageProcessing.cs"
grep -q 'mr + bl + bm + br;' "$build/ImageProcessing.cs"
csc -nologo -nowarn:0168,0169,0414,0649,8632 -unsafe -out:"$build/rec.exe" \
  -r:"$build/Newtonsoft.Json.dll" -r:System.Drawing.dll -r:System.IO.Compression.dll -r:System.IO.Compression.FileSystem.dll -r:Facades/netstandard.dll \
  "$root"/tools/record-golden/{Stubs,Recorder}.cs "$build/SaveWriter.cs" \
  "$sm"/{LevelInfo,Managers/Manager,Managers/ROMManager}.cs \
  "$sm"/ViewHelper/{LayoutDescriptionEx,LayoutAdvanced,ImageConverter,Color}.cs "$build/ImageProcessing.cs" \
  "$mi"/{Converter,DecompManager,Types,Instruction,Decompiler,Memory,Interpreter}.cs >&2
rec() { mono "$build/rec.exe" "$orig" "$@"; }
out=$build/out; mkdir "$out"
rec icons "$root/crates/core/tests/hard_edged_star.png" > "$out/1" & jobs=($!)
rec dump "$root"/fixtures/dumps/*.bin > "$out/2" & jobs+=($!)
# One process per ROM: the original keeps segment addresses in statics that leak between ROMs
n=100
for f in "$root"/fixtures/roms/*; do n=$((n + 1)); rec rom "$f" > "$out/3-$n" & jobs+=($!); done
rec layout "$root"/fixtures/layouts/*.jsml > "$out/4" & jobs+=($!)
for job in "${jobs[@]}"; do wait "$job"; done
cat "$out"/*
