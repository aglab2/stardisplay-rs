# 10: Warp to level

**What to build:** The player can be sent to any level, from a window or by clicking a course.

**Blocked by:** 09 — Edit the Save File

**Status:** completed

- [x] "Warp to level" offers level, area and warp, as in `WarpDialog`, with warp 10 and area 1 by default
- [x] With "Click to Warp" on, clicking a course goes to its level, or to the next course below a line of text, as in `MainWindow.EditWarps`
- [x] Refused on decomp Hacks with the C# message
- [x] Tried on a running emulator

Note: `MemoryManager.WriteWarp` converted to real addresses (ADR 0004). Check it against the decomp before use:

| Address | Size | Value |
|---|---|---|
| `0x33B24A` | byte | area |
| `0x33B24B` | byte | warp |
| `0x33B249` | byte | level |
| `0x33B248` | byte | `02`, starts the warp |
| `0x33B21E` | half | `0880`, full health |
| `0x33B238` | half | `0004` |
| `0x33B268` | half | `0000` |

The first four share one word and should be written together.

Note: compared with the decomp: `0x33B248` is `sWarpDest`, `0x33B238` is `sCurrPlayMode` (4 is changing the level). The play mode is written last, so the game never sees a half-written destination. It ignores warps in the file menu and while choosing a star.

- C# offers "The End" but warps to level 1, because no level has its number in `LevelInfo`. Ours goes there.
