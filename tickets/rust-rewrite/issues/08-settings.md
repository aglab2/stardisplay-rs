# 08: Settings

**What to build:** A settings window controls what the display shows, and the choices are kept.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] It is a separate OS window, so capturing the main window in OBS does not show it
- [ ] It covers every field of `scene::Options`, the background image and the font, as in the `DrawConfigs` methods of `DrawActions.cs`
- [ ] The background covers the display without distortion, dimmed as by `GraphicsManager.SetBackground`
- [ ] A missing or damaged background or font falls back to none and to the built-in font, without an error on every start
- [ ] Settings are saved in the user's config folder in a new format. `settings.cfg` is not read
