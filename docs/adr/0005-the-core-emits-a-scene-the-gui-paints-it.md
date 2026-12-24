# The core emits a Scene, the GUI paints it

The original mixed reading the game, deciding what to show and drawing it. Here the core turns a Snapshot, a **Layout** and the user's options into a `Scene`: a flat list of positioned sprites, texts and rectangles. The GUI paints the list in order and decides nothing, so what is shown can be tested without a window, and egui can be replaced.

Full Parallel Launcher layouts, with free positioning, are planned. They need a different way of building a Scene, not a different painter.

## Considered Options

- **Build the display from egui widgets.** Rejected: positions would depend on egui, and free positioning works against its automatic arrangement.
