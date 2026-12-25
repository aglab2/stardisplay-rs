# 11: Delete file on reset

**What to build:** With "Delete file on reset" on, resetting the console clears the picked Save File.

**Blocked by:** 09 — Edit the Save File

**Status:** completed

- [x] The file is cleared when the game timer is between 60 and 200, as in `MemoryManager.DeleteStars`
- [x] If writing fails, the option turns itself off and says so
- [x] Decomp Hacks are not supported (user's decision): the option is disabled there and never clears anything
- [x] Tested in the core without an emulator

Note: on decomp Hacks the C# code skips the timer check, so it clears the file at every redraw. That looks like a bug: a star would be wiped right after it is collected.

Note: tried on ASA, see ticket 09 for how. The option is not kept between runs, as in C#.
