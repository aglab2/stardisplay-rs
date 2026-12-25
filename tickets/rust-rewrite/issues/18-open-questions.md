# 18: Decisions for the user

**What to build:** No code: the user answers these, and the answers are moved into the tickets they affect.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [ ] **Last star:** the C# version shows a gold star instead of the red outline for Layouts loaded from a file. We draw the outline. Keep?
- [ ] **Extra star:** if a Layout has none, C# uses the default star. We use the Layout's own star. Keep?
- [ ] **Damaged icons:** C# rejects a Layout with a damaged icon. We load it without the icon. Keep?
- [ ] **Missing star icon:** we use `missingStarIcon` of Parallel Launcher layouts, C# ignores it. Keep?
- [ ] **Font:** Courier New may not be redistributable under GPLv3. Bundle Liberation Mono instead?
- [x] **Delete on reset (ticket 11):** not supported on decomp Hacks, whose timer is unknown
- [x] **Release repository (ticket 16):** https://github.com/aglab2/stardisplay-rs for now
- [x] **Picked file after a restart:** C# goes back to reading File A when the emulator restarts, while its menu still marks the picked one. A bug, fixed: we keep the picked file.
- [ ] **Warp window:** "The End" warps to level 1 in C#, ours to the real level (0x19). Keep?
- [ ] **Empty stars:** C# turns "empty stars" off when icons, or even only an extra star, are imported. We do the same. Is that a bug to fix?
- [ ] **Recolor:** after recoloring, C# keeps the old color for the extra star of Layouts without their own. We recolor it too. Keep?
- [x] **Room and another Hack:** C# keeps sharing after another Hack is loaded, so one Hack's stars end up in the save of the other. Ours pauses until the Room's Hack is back. Kept: the ROM name and checksum must both match, and the user is told that sharing is paused.
- [ ] **RetroAchievements hardcore:** C# reads Luna's hardcore flags (`0x800000`, `0x800010` after RAM) and never uses them. Should editing, warps and Sync be off in hardcore mode?
- [ ] **First release:** push to https://github.com/aglab2/stardisplay-rs and tag `v0.1.0`. The workflows have never run on GitHub (ticket 15).
- [x] **Star count:** C# pads it to `  2/182`, which centers the slash instead of the text. The user found that wrong, ours centers the text.
- [ ] **Only collectables:** C# counts the totals down while measuring the height, then draws from what is left, such as `0/-4`. Seen when its drawing code was run under mono. Ours shows the real numbers. Keep?
- [x] **MIPS interpreter:** used only to find the save buffer. C# scales load and store offsets by 4, reads the wrong half in `LH`/`LHU`, gets signs wrong in `LB`, `ANDI` and `SLTIU`, swaps the results of `DIV`, lacks `SLL`, can write register 0 and loses stores. All corrected in ours. The result is the same as in C# for all 5 dumps in `fixtures`.
- [x] **Last star outline:** the blur of C# counts one neighbour twice and skips another. Corrected in ours, and the same line of C# was corrected before `golden.tsv` was recorded.
- [x] **Space for collectables:** C# checks the panels twice instead of the red coins. This never changes the result, so only our code was tidied.
- [ ] **Course 0 of basic Parallel Launcher layouts:** we read `courseId` 0 at byte 0, as C# does. Parallel Launcher reads it at byte 8, the castle stars. Is that a bug to fix?
- [ ] **Last star of shared bytes:** if two Courses use the same byte, a new star in one can hide the outline in the other, as in C#. Corrected in the Parallel Launcher Arrangement only (ticket 19). Correct it everywhere?
