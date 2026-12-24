# 12: Save File to .eep

**What to build:** "Save File to .eep" writes the picked Save File into an emulator's save, for starting from it later.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] Only the picked slot changes. A missing or short file is extended as in `saveFileToEEPToolStripMenuItem_Click`
- [ ] Luna-Project64's save folder is used if it has this Hack's save. Otherwise the user picks a file
- [ ] An existing file is written in place, since the emulator may have it open
- [ ] `SaveFile::to_eeprom` has golden records
- [ ] Tried by loading the result in an emulator

Note: the C# version silently does nothing unless the emulator is Project64 and Luna's save folder exists. On Linux that folder is inside the Wine prefix.
