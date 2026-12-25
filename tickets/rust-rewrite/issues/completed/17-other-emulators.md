# 17: RMG, ares and mupen64plus

**What to build:** The display works with the remaining emulators as far as reasonable.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] RMG, ares, mupen64plus and mupen64 are each tried, and the result is written in this ticket
- [x] The special cases of `MagicManager` are ported only for emulators that the common scan misses
- [x] ares keeps two copies of the ROM in different byte orders, and the right one is chosen

Note: best effort. An emulator that does not work is reported, not a reason to hold up a release.

Note: all were tried with ASA up to the title screen, and every byte of the ROM matched the file. None needs a special case of `MagicManager`.

| Emulator | Tried | Result |
| --- | --- | --- |
| mupen64plus 2.6.0 | Linux bundle | works |
| Luna-Project64, native Linux build (`Project64`) | copy of the user's build | works, also editing and `.eep` export |
| RMG 0.9.1 | Linux AppImage, unpacked | works |
| ares v148 | Windows build in Wine, black picture without a GPU | works |
| mupen64-rr-lua 1.5.0 x86, `mupen64.exe` | Windows build in Wine | works after two fixes |

- The ROM contains the exception handler as well, so RAM could be "found" inside the ROM. RAM must now have it at all four exception vectors, as all dumps in `fixtures` do.
- `mupen64.exe` keeps RAM at a multiple of 8, not 16.
- The second ROM of ares is big-endian, so its first word does not match and it is passed over.
- ASA does not clear a blank save: where the emulator starts it with ones, a new file shows all stars.
- The native Linux build of ares, simple64 and the old mupen64 0.5 were not tried.
- The native Luna-Project64 keeps its saves in `~/.dows/Luna-Project64/Save`, so `Process::project64` tells it apart from the one in Wine.
