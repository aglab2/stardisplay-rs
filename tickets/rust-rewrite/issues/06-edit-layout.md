# 06: Edit the Layout by clicking

**What to build:** With "Edit Layout" on, clicking the display changes the Layout.

**Blocked by:** 05 — Open and save Layouts

**Status:** ready-for-agent

- [ ] Clicking a star toggles it in the Layout. Clicking a label or a line of text opens its editor, as in `MainWindow.EditDisplay` and `SettingsDialog`
- [ ] Lines can be added past the end, and the stars per row changed
- [ ] "Import star masks" fills the Layout from a ROM (`Rom::import_star_masks`), and is refused for decomp Hacks
- [ ] Edit Layout, Edit File and Click to Warp exclude each other
- [ ] Finding the row and star under the mouse is done and tested in the core
