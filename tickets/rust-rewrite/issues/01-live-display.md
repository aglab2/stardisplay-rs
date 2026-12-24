# 01: Live display on Linux

**What to build:** Start Star Display while a Hack runs in Parallel Launcher and see the stars, collectables and current course update live.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] One tokio task owns the Session (ADR 0002): it ticks every 30 ms while attached and every second while searching, takes commands from the GUI and stops when the window closes
- [ ] The GUI thread only receives plain data and repaints only when it changed
- [ ] Until attached, the intro of `GraphicsManager.DrawIntro` is shown, its steps turning green one by one
- [ ] If Linux denies access, the window says so and says how to install the elevator
- [ ] When the emulator exits or loads another Hack, the display returns to the intro and attaches again by itself
- [ ] The Layout is `<ROM name>.jsml` in the user's data folder, or the default one. A ROM name cannot lead outside that folder
- [ ] File A to D can be picked, the mouse wheel scrolls long Layouts, "Reset Highlight" works (`LastStar::reset`)
- [ ] The window's height follows its content and its width scales it, on X11 and Wayland
- [ ] Checked in a level with a real save: the star count, level, red coins and secrets match the game

Note: the core already has `Snapshot::capture`, `Collectables`, `LastStar` and `scene::build`. `crates/emulator/examples/probe.rs` shows every step from finding the emulator to a Snapshot. `crates/app` has the dependencies, images and font but no code.

- Attaching takes about 0.3 s (scan, locate, read the ROM), so run it with `spawn_blocking`. Retrying all of it every second is simpler than keeping half-attached states.
- `Snapshot::capture` returns `None` while the game boots and `HackChanged` when the code moved. A changed `rom_checksum` also means another Hack. Drop the Session in the last two cases.
- Read the ROM at 64, 48, 32, 24, 16, 8 and 1 MB until one succeeds, as in `MemoryManager.GetROM`.
- `.NET` pads text by 1/6 em on each side, and `FontMetrics` assumes that. Text outlines are 3 px wide.
- Only ask for a new window size when the wanted size changes, or it fights the window manager.
- `xvfb-run` and `import` are installed, for screenshots without a desktop.
- The live test so far found ASA's memory and its ROM byte for byte, but the game was not in a level and all four Save Files were filled with `FF`. Reading a real save and a level is still unproven. The game timer also moved only about once per second, so check that it is the right one.
