# 05: Open and save Layouts

**What to build:** The Layout menu loads, saves and resets Layouts.

**Blocked by:** 04 — Download Layouts

**Status:** completed

- [x] Load, Load from, Load Default, Save and Save As behave like their handlers in `MainWindow`
- [x] `.jsml` and Parallel Launcher layouts can be opened, only `.jsml` is written (ADR 0006). `.sml` is dropped
- [x] A Layout that cannot be read says why and leaves the current one in place
- [x] Unsaved edits survive the emulator closing. If another Hack loads, the user is asked before they are discarded
- [x] The C# version opens a saved Layout

Note: a Layout that C# opened after we saved it had the right rows and star count. The file dialogs go through the desktop portal (`rfd`) and were not tried, only what happens after a file is chosen.

- The open Layout is a `Document` in `session.rs`. It belongs to the `Desk`, which outlives Sessions, so edits survive the emulator closing. Every change is a function sent with `Command::Edit` and run by the Session task on the current Layout.
- A Layout from Load From or Load Default stays while the same Hack is running, but is dropped without a question when another one loads. Only edits ask.
- Failures go through the `Notices` channel and are shown in a small window.
