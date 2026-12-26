# 15: Release builds

**What to build:** Pushing a version tag publishes Star Display for Windows and Linux.

**Blocked by:** 03 — Attach on Windows

**Status:** completed

- [x] GitHub Actions runs all checks of `AGENTS.md` on every push. Golden tests skip without fixtures
- [x] A tag builds one `.exe` for Windows 10+ x64 and one `.tar.gz` for Linux x64, and attaches both to a release
- [x] The Linux build runs on an older glibc, on X11 and Wayland
- [x] The `.tar.gz` contains the elevator and a script that installs it, asking for the password once
- [x] The licenses of the bundled font and of the dependencies are included

Note: the workflows have never run on GitHub, since nothing is pushed yet. They pass `actionlint`, and their steps were tried here:

- Built on Ubuntu 22.04, the program needs glibc 2.35. It ran under X11 and in a headless Wayland session.
- The install script was tried in a container, not on the user's system. It calls `sudo` once.
- All tests were run as Windows programs in Wine. The release itself is built with MSVC, which was not tried.
- A release needs the tag to match `version` in `Cargo.toml`: `v0.1.0` for `0.1.0`.
- `LICENSES.html` comes from `cargo-about`. A new license fails the release until it is accepted in `tools/release/about.toml`. The `.exe` has no license file with it, the list is attached to the release.

Note: since 2026-12-26 a release has only the `.exe` and `stardisplay-linux-x64.zip` with the two Linux programs and `install-elevator.sh`, by decision of the user. `LICENSES.html` and the `cargo-about` scripts are gone.
