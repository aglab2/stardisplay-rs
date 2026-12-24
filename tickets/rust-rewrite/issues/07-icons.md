# 07: Star icons

**What to build:** The Icons menu changes the star icons of the Layout.

**Blocked by:** 05 — Open and save Layouts

**Status:** ready-for-agent

- [ ] Icons can come from an image file, the running game (`star_texture`) or a ROM file (`Rom::star_icon`). The extra star can come from an image
- [ ] SVG works as well. Imported images are reduced as in `importFromImageToolStripMenuItem_Click`
- [ ] Recolor, saturate and "Switch empty stars" work as in the C# version
- [ ] Taking icons from a decomp Hack is refused with a message
- [ ] New image processing has golden records
