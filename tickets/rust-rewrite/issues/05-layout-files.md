# 05: Open and save Layouts

**What to build:** The Layout menu loads, saves and resets Layouts.

**Blocked by:** 04 — Download Layouts

**Status:** ready-for-agent

- [ ] Load, Load from, Load Default, Save and Save As behave like their handlers in `MainWindow`
- [ ] `.jsml` and Parallel Launcher layouts can be opened, only `.jsml` is written (ADR 0006). `.sml` is dropped
- [ ] A Layout that cannot be read says why and leaves the current one in place
- [ ] Unsaved edits survive the emulator closing. If another Hack loads, the user is asked before they are discarded
- [ ] The C# version opens a saved Layout
