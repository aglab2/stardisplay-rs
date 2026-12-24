# 04: Download Layouts

**What to build:** A Hack without a Layout on disk gets its Layout from github.com/StarDisplayLayouts/layouts by itself.

**Blocked by:** 01 — Live display on Linux

**Status:** ready-for-agent

- [ ] Order: the user's own Layout, then the downloaded one, then the default
- [ ] The user's Layouts and the downloaded ones are in separate folders, so a download never replaces the user's work
- [ ] The default Layout is shown while downloading and replaced when done. Reading the emulator never waits for the network
- [ ] A Layout is downloaded once and never refreshed. A failed download is tried again only in the next Session
- [ ] Requests carry nothing about the user

Note: compare `DownloadManager`. Names contain spaces and other characters that need escaping.
