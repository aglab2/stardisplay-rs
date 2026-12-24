# 03: Attach on Windows

**What to build:** The live display works on Windows 10 and later with Project64 and RetroArch.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] Emulators are found by the names in `MainWindow.processNames`, without the legacy mupen64-rerecording variants
- [ ] Memory is found with the same scan as on Linux, through `VirtualQueryEx` and `ReadProcessMemory`
- [ ] A failed read or an exited process ends the Session. A reused process number is never read
- [ ] The emulator is raised to High priority and Star Display lowered to BelowNormal, as in the `MemoryManager` constructor
- [ ] `stardisplay-emulator` exposes the same interface on both systems
- [ ] Tried on Windows with a running emulator, or in Wine if there is no Windows machine. Say which in the ticket
