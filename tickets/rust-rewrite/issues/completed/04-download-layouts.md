# 04: Download Layouts

**What to build:** A Hack without a Layout on disk gets its Layout from github.com/StarDisplayLayouts/layouts by itself.

**Blocked by:** 01 — Live display on Linux

**Status:** completed

- [x] Order: the user's own Layout, then the downloaded one, then the default
- [x] The user's Layouts and the downloaded ones are in separate folders, so a download never replaces the user's work
- [x] The default Layout is shown while downloading and replaced when done. Reading the emulator never waits for the network
- [x] A Layout is downloaded once and never refreshed. A failed download is tried again only in the next Session
- [x] Requests carry nothing about the user

Note: compare `DownloadManager`. Names contain spaces and other characters that need escaping.

Note: `layouts.rs` finds, downloads and keeps Layouts. Five real ones with awkward names were byte for byte those in `fixtures/layouts`. Tried on ASA: its Layout was downloaded and replaced the default while playing.

- Folders in `~/.local/share/stardisplay`: `layouts` for the user's own, `downloaded-layouts` for downloads. Nothing writes to `layouts` yet, ticket 05 will.
- Plain files are fetched from raw.githubusercontent.com, not through the GitHub API as in C#, which allows only 60 requests per hour.
- An own Layout that cannot be read is reported on stderr and skipped, never overwritten. An answer that is not a Layout is not kept.
- The download is a branch of the Session's `select!` and ends with the Session. `Session::use_layout` replaces the Layout: ticket 05 must not let a late download replace one that the user opened or edited.
- `reqwest` is meant for Sync (13) and self-update (16) too.
