# 01: Live display on Linux

**What to build:** Start Star Display while a Hack runs in Parallel Launcher and see the stars, collectables and current course update live.

**Blocked by:** None (can start immediately)

**Status:** completed

- [x] One tokio task owns the Session (ADR 0002): it ticks every 30 ms while attached and every second while searching, takes commands from the GUI and stops when the window closes
- [x] The GUI thread only receives plain data and repaints only when it changed
- [x] Until attached, the intro of `GraphicsManager.DrawIntro` is shown, its steps turning green one by one
- [x] If Linux denies access, the window says so and says how to install the elevator
- [x] When the emulator exits or loads another Hack, the display returns to the intro and attaches again by itself
- [x] The Layout is `<ROM name>.jsml` in the user's data folder, or the default one. A ROM name cannot lead outside that folder
- [x] File A to D can be picked, the mouse wheel scrolls long Layouts, "Reset Highlight" works (`LastStar::reset`)
- [x] The window's height follows its content and its width scales it, on X11 and Wayland
- [x] Checked in a level with a real save: the star count, level and red coins match the game
- [ ] Secrets match the game in a level (not tried on a running game, closed without it by the user's choice)

Note: the core already has `Snapshot::capture`, `Collectables`, `LastStar` and `scene::build`. `crates/emulator/examples/probe.rs` shows every step from finding the emulator to a Snapshot. `crates/app` has the dependencies, images and font but no code.

- Attaching takes about 0.3 s (scan, locate, read the ROM), so run it with `spawn_blocking`. Retrying all of it every second is simpler than keeping half-attached states.
- `Snapshot::capture` returns `None` while the game boots and `HackChanged` when the code moved. A changed `rom_checksum` also means another Hack. Drop the Session in the last two cases.
- Read the ROM at 64, 48, 32, 24, 16, 8 and 1 MB until one succeeds, as in `MemoryManager.GetROM`.
- `.NET` pads text by 1/6 em on each side, and `FontMetrics` assumes that. Text outlines are 3 px wide.
- Only ask for a new window size when the wanted size changes, or it fights the window manager.
- `xvfb-run` and `import` are installed, for screenshots without a desktop.
- The live test so far found ASA's memory and its ROM byte for byte, but the game was not in a level and all four Save Files were filled with `FF`. Reading a real save and a level is still unproven. The game timer also moved only about once per second, so check that it is the right one.

Note: ASA with a complete save shows 146/146 with its own Layout and 182/182 with the default one, and its ROM matches the file byte for byte. In course 3 the marker and 2 of 8 red coins matched the game. Secrets are untested live: course 13 is the best place, with 8 secrets and 10 red coins, as totals other than 8 take a separate path. Leaving and reattaching was only tested with a fake game, and scaling by width only on X11.

- `session.rs` is the Session task and is generic over the memory, so it is tested with a fake game. `attach.rs` does the blocking search, `window.rs` is the egui side and `painter.rs` paints a Scene. The intro is a Scene too (`scene::Intro`).
- Layouts are read from `layouts` in the data folder (`~/.local/share/stardisplay/layouts`). An unreadable one is reported on stderr and replaced by the default.
- As in C#, the menu is a context menu, and scrolling or picking a file resets the highlight. A new Session starts unscrolled.
- The row limit is `Options::default().max_rows` in both `session.rs` and `window.rs`. Ticket 08 has to pass the user's choice to both.
- `crates/emulator/src/unsupported.rs` stands in for other systems until ticket 03.
- The timer moved exactly once per second in ASA. The emulator's window being hidden on Wayland, and so slowed to 1 fps, is the likely cause but unproven.
- To see "access denied" without changing the system: run the app under `bwrap` with `--tmpfs /usr/local/bin` next to a copy of `sleep` named `retroarch`.
