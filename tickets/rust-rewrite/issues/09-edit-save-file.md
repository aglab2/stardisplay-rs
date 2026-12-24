# 09: Edit the Save File

**What to build:** With "Edit File" on, clicking a star gives or takes it in the running game. "100% File" and "Edit Flags" work too.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] `N64Memory` can write, on every system attached to so far (ADR 0004)
- [ ] Clicking a star toggles it. Clicking a label toggles every star of its row, as in `MainWindow.EditFile`
- [ ] "100% File" uses `SaveFile::complete`. "Edit Flags" is a separate window with the flags of `FlagsEditForm`
- [ ] After every edit the game's own star count is updated as in `MemoryManager.FixStarCount`: a halfword at `0x33B21A`. Decomp Hacks skip this
- [ ] Commands carry the number of their Session, so a late click never writes to another emulator
- [ ] With the obs-emuspy elevator, which cannot write, editing is disabled and the window says why
- [ ] `SaveFile` edits have golden records from the C# code
- [ ] Tried on a running emulator with our elevator installed

Note: a mistake here destroys the user's save. Before testing on the user's game, ask them, and use a slot they name.

Installing our elevator needs the user's password:

    sudo install -m755 target/release/stardisplay-elevator /usr/local/bin/ && sudo setcap cap_sys_ptrace=ep /usr/local/bin/stardisplay-elevator
