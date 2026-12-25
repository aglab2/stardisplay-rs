# 07: Star icons

**What to build:** The Icons menu changes the star icons of the Layout.

**Blocked by:** 05 — Open and save Layouts

**Status:** completed

- [x] Icons can come from an image file, the running game (`star_texture`) or a ROM file (`Rom::star_icon`). The extra star can come from an image
- [x] SVG works as well. Imported images are reduced as in `importFromImageToolStripMenuItem_Click`
- [x] Recolor, saturate and "Switch empty stars" work as in the C# version
- [x] Taking icons from a decomp Hack is refused with a message
- [x] New image processing has golden records

Note: recoloring has golden records, made from the loops of `ColorPicker` copied into the recorder. Reducing an image to 20x20 has none: mono does not resample like Windows, so a record would prove nothing. It uses a bicubic filter on premultiplied colors.

- As in C#, importing icons or an extra star turns "empty stars" off (asked in ticket 18).
- SVG needs no special case, `Icon::decode` handles it.
