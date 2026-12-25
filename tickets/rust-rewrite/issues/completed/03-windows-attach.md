# 03: Attach on Windows

**What to build:** The live display works on Windows 10 and later with Project64 and RetroArch.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] Emulators are found by the names in `MainWindow.processNames`, without the legacy mupen64-rerecording variants
- [x] Memory is found with the same scan as on Linux, through `VirtualQueryEx` and `ReadProcessMemory`
- [x] A failed read or an exited process ends the Session. A reused process number is never read
- [x] The emulator is raised to High priority and Star Display lowered to BelowNormal, as in the `MemoryManager` constructor
- [x] `stardisplay-emulator` exposes the same interface on both systems
- [x] Tried on Windows with a running emulator, or in Wine if there is no Windows machine. Say which in the ticket

Note: tried in Wine, not on Windows: the Windows build beside Luna-Project64 3.7.3 displayed, edited stars, exported into Luna's save and noticed the emulator closing. RetroArch for Windows was not tried.

- `Console` is shared by both systems, `linux.rs` and `windows.rs` only find, open, read and write. The stub for other systems is gone.
- The open handle keeps the process number from being reused, and the program's name is checked again after opening.
- `xdotool windowmove` confuses Wine: clicks then land elsewhere. Leave the window where it is.
