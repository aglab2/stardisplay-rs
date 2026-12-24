# A separate elevator opens emulator memory

Most Linux distributions only let a process access the memory of its own children. A small program, `stardisplay-elevator`, is installed once with the `cap_sys_ptrace` capability. It opens `/proc/PID/mem`, passes the open file back over a socketpair and exits, so Star Display itself never has extra rights and the capability survives self-updates.

The capability allows opening any process, including root's, and any local program can run the elevator. So it only opens emulators belonging to the user who runs it, and it checks this *after* opening: checking first would let a process pass and then turn into a privileged program.

If only the elevator of obs-emuspy (`/usr/local/bin/linux_elevator`) is installed, Star Display uses that instead. It relays reads and cannot write, so the display works but editing the game does not.

## Considered Options

- **`setcap` on Star Display itself.** Rejected: every self-update would clear it, and the GUI, image and network code would all run with the capability.
- **An elevator that performs each read on request**, as in obs-emuspy. Rejected: it needs a protocol and a running process, and it addresses emulators by a number that can be reused.
- **Lowering `ptrace_scope`.** Rejected: it opens every program of the user to every other.
