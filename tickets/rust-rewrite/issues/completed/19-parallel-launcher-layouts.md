# 19: Show Parallel Launcher Layouts

**What to build:** Layouts in Parallel Launcher's advanced format are shown the way Parallel Launcher does, or fitted into the rows of Star Display. The user decides.

**Blocked by:** 05 — Open and save Layouts

**Status:** completed

- [x] Top, bottom, left and right Groups, labels of any length and Courses of several bytes are shown
- [x] The Layout menu switches between both Arrangements, and the choice is remembered
- [x] Clicks, the last star, other players' stars and the star count cover every byte
- [x] Saving keeps the format of the Arrangement that is shown
- [x] Real Layouts are compared with `golden.tsv`

Note: `placement.rs` decides where every row goes, for drawing and clicking alike. `Layout::fitted` converts. The `Document` in `session.rs` keeps the `source` next to the Layout that is shown, so switching back loses nothing.

- The `parallel` lines of `golden.tsv` were computed by a separate Python script from the rules of the format: star total, order of the stars, rows after fitting.
- Tried on images of the Scene, not in the window with a running game.
