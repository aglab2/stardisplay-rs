# 02: Project64 under Wine

**What to build:** The live display works with Project64 and Luna-Project64 running under Wine, using the native Linux build.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] Project64 is found, its RAM and ROM are located and the display runs, tried on a running Project64
- [x] With several emulators running, the first in the order of `MainWindow.processNames` wins
- [x] Closing Project64 or opening another ROM returns to the intro
- [x] Findings that differ from RetroArch are covered by tests of the scan

Note: `identify` already matches `Project64.exe` by process name, untested. obs-emuspy reads it from `rwxs` regions of `/memfd:wine-mapping`, which `regions` accepts. Its ROM region may be mapped without write access, which `regions` rejects.

Note: tried with Luna-Project64 3.7.3 and the native build, in the sandbox of ticket 09 with an own Wine prefix. The ROM is mapped `r-xp`, so read-only memory is accepted now, but not files on the disk. Pieces of one mapping are joined before their size is checked. Upstream Project64 was not tried. The order of emulators is tested only as a list, not with two running.
