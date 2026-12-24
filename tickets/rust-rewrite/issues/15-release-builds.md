# 15: Release builds

**What to build:** Pushing a version tag publishes Star Display for Windows and Linux.

**Blocked by:** 03 — Attach on Windows

**Status:** ready-for-agent

- [ ] GitHub Actions runs all checks of `AGENTS.md` on every push. Golden tests skip without fixtures
- [ ] A tag builds one `.exe` for Windows 10+ x64 and one `.tar.gz` for Linux x64, and attaches both to a release
- [ ] The Linux build runs on an older glibc, on X11 and Wayland
- [ ] The `.tar.gz` contains the elevator and a script that installs it, asking for the password once
- [ ] The licenses of the bundled font and of the dependencies are included
