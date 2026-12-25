# 14: Other players' stars

**What to build:** "Show other player stars" marks the stars that other players of the Room collected.

**Blocked by:** 13 — Join a Room

**Status:** completed

- [x] Stars that arrived from the Room are shown in inverted colours (`Sprite::OtherPlayerStar`)
- [x] "Clear other player stars" forgets them
- [x] They survive the emulator closing

Note: tried together with ticket 13. The stars are kept in `Desk::others` until they are cleared, also after leaving the Room, as in C#.
