# 09: Edit the Save File

**What to build:** With "Edit File" on, clicking a star gives or takes it in the running game. "100% File" and "Edit Flags" work too.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] `N64Memory` can write, on every system attached to so far (ADR 0004)
- [x] Clicking a star toggles it. Clicking a label toggles every star of its row, as in `MainWindow.EditFile`
- [x] "100% File" uses `SaveFile::complete`. "Edit Flags" is a separate window with the flags of `FlagsEditForm`
- [x] After every edit the game's own star count is updated as in `MemoryManager.FixStarCount`: a halfword at `0x33B21A`. Decomp Hacks skip this
- [x] Commands carry the number of their Session, so a late click never writes to another emulator
- [x] With the obs-emuspy elevator, which cannot write, editing is disabled and the window says why
- [x] `SaveFile` edits have golden records from the C# code
- [x] Tried on a running emulator (without the elevator, see the note)

Note: a mistake here destroys the user's save. Before testing on the user's game, ask them, and use a slot they name.

Installing our elevator needs the user's password:

    sudo install -m755 target/release/stardisplay-elevator /usr/local/bin/ && sudo setcap cap_sys_ptrace=ep /usr/local/bin/stardisplay-elevator

Note: tried on ASA in an own RetroArch inside `bwrap` (`--ro-bind / / --unshare-user --unshare-pid --unshare-net --cap-add CAP_SYS_PTRACE`), where `find` sees only that emulator and memory can be opened without the elevator. This is a safe way to test writes: the user's game and saves are out of reach. The installed elevator itself has only been tried for refusing, so the first real use needs the two commands above.

- `core::edit` writes only the words that change. C# writes the whole file as it was at the last redraw, which can undo a star collected in between.
- The golden records come from the real functions: `run.sh` cuts them out of `MemoryManager.cs`.
- `Target` holds the Session's number and the slot that was shown when the user clicked.
- "Edit Flags" sends only the flags that were changed. C# writes the whole file as it was when the window was opened.
- Clicks do nothing while only collectables are shown. C# edits the hidden rows.
