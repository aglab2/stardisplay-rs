# 18: Decisions for the user

**What to build:** No code: the user answers these, and the answers are moved into the tickets they affect.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

- [ ] **Last star:** the C# version shows a gold star instead of the red outline for Layouts loaded from a file. We draw the outline. Keep?
- [ ] **Extra star:** if a Layout has none, C# uses the default star. We use the Layout's own star. Keep?
- [ ] **Damaged icons:** C# rejects a Layout with a damaged icon. We load it without the icon. Keep?
- [ ] **Missing star icon:** we use `missingStarIcon` of Parallel Launcher layouts, C# ignores it. Keep?
- [ ] **Font:** Courier New may not be redistributable under GPLv3. Bundle Liberation Mono instead?
- [ ] **Delete on reset (ticket 11):** decomp Hacks should be supported (answered). Still open: C# wipes the file at every redraw there, as it cannot see a reset. Clear only on a detected reset instead?
- [x] **Release repository (ticket 16):** https://github.com/aglab2/stardisplay-rs for now
- [x] **Picked file after a restart:** C# goes back to reading File A when the emulator restarts, while its menu still marks the picked one. A bug, fixed: we keep the picked file.
