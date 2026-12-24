# 16: Self-update

**What to build:** Star Display offers a new version, and installs it when the user agrees.

**Blocked by:** 15 — Release builds; the user has given the release repository (ticket 18)

**Status:** ready-for-agent

- [ ] The changelog is shown with the choices update, not now and skip this version
- [ ] A skipped version is not offered again, a later one is
- [ ] The running program is moved aside, replaced and restarted, as in `UpdateManager.UpdateAndRestart`. If anything fails, the old version keeps working
- [ ] The elevator is left alone, since replacing it would clear its capability (ADR 0003)
- [ ] There is no signature check: plain download from GitHub

Note: the C# version lists releases of `aglab2/SM64StarDisplay` but asks `aglab2/SM64StarManager` for their files.
