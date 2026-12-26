# 16: Self-update

**What to build:** Star Display offers a new version, and installs it when the user agrees.

**Blocked by:** 15 — Release builds

**Status:** completed

- [x] The changelog is shown with the choices update, not now and skip this version
- [x] A skipped version is not offered again, a later one is
- [x] The running program is moved aside, replaced and restarted, as in `UpdateManager.UpdateAndRestart`. If anything fails, the old version keeps working
- [x] The elevator is left alone, since replacing it would clear its capability (ADR 0003)
- [x] Releases come from https://github.com/aglab2/stardisplay-rs, a placeholder for now, kept in one constant
- [x] There is no signature check: plain download from GitHub

Note: the C# version lists releases of `aglab2/SM64StarDisplay` but asks `aglab2/SM64StarManager` for their files.

Note: tried against a local stand-in for GitHub, on Linux and with the Windows build in Wine: failed download, update and restart. Skipping was tried on Linux.

- The file names in `release.yml` and `ASSET` in `update.rs` must stay the same.
- Versions are compared as three numbers. Tags of another form are never offered.
- The skipped version survives resetting the settings.
- Until the repository has a release, GitHub answers 404 and nothing is shown.

Note: since 2026-12-26 the Linux update comes from a `.zip`, whose top level must contain `stardisplay`.
