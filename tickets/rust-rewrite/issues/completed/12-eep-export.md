# 12: Save File to .eep

**What to build:** "Save File to .eep" writes the picked Save File into an emulator's save, for starting from it later.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] Only the picked slot changes. A missing or short file is extended as in `saveFileToEEPToolStripMenuItem_Click`
- [x] Luna-Project64's save folder is used if it has this Hack's save. Otherwise the user picks a file
- [x] An existing file is written in place, since the emulator may have it open
- [x] `SaveFile::to_eeprom` has golden records
- [x] Tried by loading the result in an emulator

Note: the C# version silently does nothing unless the emulator is Project64 and Luna's save folder exists. On Linux that folder is inside the Wine prefix.

Note: a file exported into slot B of a RetroArch save was loaded by the game with the right stars, the other slots stayed empty. Luna's folder was tried with the Windows build in Wine, and Luna loaded the stars. The folder is only used if the running emulator is Project64, and under Wine it is looked for in `$WINEPREFIX` or `~/.wine`.

- RetroArch's `.srm` starts with the EEPROM, so exporting into one works too.
- The dialog of the desktop asks whether to replace an existing file, although only one slot changes. C# turns that question off, the portal cannot.
