# 08: Settings

**What to build:** A settings window controls what the display shows, and the choices are kept.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] It is a separate OS window, so capturing the main window in OBS does not show it
- [x] It covers every field of `scene::Options`, the background image and the font, as in the `DrawConfigs` methods of `DrawActions.cs`
- [x] The background covers the display without distortion, dimmed as by `GraphicsManager.SetBackground`
- [x] A missing or damaged background or font falls back to none and to the built-in font, without an error on every start
- [x] Settings are saved in the user's config folder in a new format. `settings.cfg` is not read

Note: tried on ASA, with a background, a broken font and each window. Settings are in `~/.config/stardisplay/settings.json` and saved on every change, so there are no Load and Save entries as in C#.

- egui panics on a broken font, so `settings::read_font` checks it first.
- A file that cannot be used is reported once and switched off, as in C#.
- The window grows while its menu is open, or the menu would not fit when only collectables are shown.
- All dialogs are separate OS windows through `dialogs::child_window`.
