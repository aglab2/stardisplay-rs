# 02: Project64 under Wine

**What to build:** The live display works with Project64 and Luna-Project64 running under Wine, using the native Linux build.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] Project64 is found, its RAM and ROM are located and the display runs, tried on a running Project64
- [ ] With several emulators running, the first in the order of `MainWindow.processNames` wins
- [ ] Closing Project64 or opening another ROM returns to the intro
- [ ] Findings that differ from RetroArch are covered by tests of the scan

Note: `identify` already matches `Project64.exe` by process name, untested. obs-emuspy reads it from `rwxs` regions of `/memfd:wine-mapping`, which `regions` accepts. Its ROM region may be mapped without write access, which `regions` rejects.
