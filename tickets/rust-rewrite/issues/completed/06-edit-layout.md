# 06: Edit the Layout by clicking

**What to build:** With "Edit Layout" on, clicking the display changes the Layout.

**Blocked by:** 05 — Open and save Layouts

**Status:** completed

- [x] Clicking a star toggles it in the Layout. Clicking a label or a line of text opens its editor, as in `MainWindow.EditDisplay` and `SettingsDialog`
- [x] Lines can be added past the end, and the stars per row changed
- [x] "Import star masks" fills the Layout from a ROM (`Rom::import_star_masks`), and is refused for decomp Hacks
- [x] Edit Layout, Edit File and Click to Warp exclude each other
- [x] Finding the row and star under the mouse is done and tested in the core

Note: tried on ASA by clicking. `scene::hit` finds the row and star, `layout/edit.rs` changes them, and `Mode` in `window.rs` makes the modes exclude each other: tickets 09 and 10 add theirs there.

- The stars per row can be 1 to 8. C# offers a checkbox for 8 and turns any other number into 7 on every save.
- Clicks on rows that the row limit hides do nothing. In C# a click on the caption can edit a hidden row.
