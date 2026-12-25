# 11: Delete file on reset

**What to build:** With "Delete file on reset" on, resetting the console clears the picked Save File.

**Blocked by:** 09 — Edit the Save File, 18 — Decisions for the user

**Status:** ready-for-agent

- [ ] The file is cleared when the game timer is between 60 and 200, as in `MemoryManager.DeleteStars`
- [ ] If writing fails, the option turns itself off and says so
- [ ] It works on decomp Hacks too, clearing only on a reset. How to notice a reset there is open (ticket 18)
- [ ] Tested in the core without an emulator

Note: on decomp Hacks the C# code skips the timer check, so it clears the file at every redraw. That looks like a bug: a star would be wiped right after it is collected. The user wants decomp Hacks supported. The file's size is known from `SaveLocation`, but the timer address is not valid there.
