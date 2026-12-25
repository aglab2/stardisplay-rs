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
- [ ] **MIPS interpreter:** used only to find the save buffer. Its flaws are copied: load and store offsets are multiplied by 4, `LH`/`LHU` read the wrong half, `LB` and `ANDI` handle the sign wrong, `DIV` swaps quotient and remainder, `SLL` is missing, register 0 can be written, and stores never arrive. With all but the last corrected, the result is the same for all 5 dumps in `fixtures`. Correct them?
- [ ] **Last star outline:** the blur of C# counts the upper left pixel twice and skips the lower left one, so the glow is slightly lopsided. Copied. Correct it?
- [ ] **Space for collectables:** when deciding between icons and numbers, C# checks the panels twice and forgets the red coins. Copied. Correct it?
