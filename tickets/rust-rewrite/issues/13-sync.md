# 13: Join a Room

**What to build:** The player joins a Room and shares stars with players using this or the C# version.

**Blocked by:** 09 — Edit the Save File

**Status:** ready-for-agent

- [ ] The protocol of `SyncManager` is matched exactly: login form, `Auth` cookie, `sd/longpoll` with `since_time`, `sd/post` with the category as the field name (ADR 0001)
- [ ] Joining clears the Save File without a warning and sends an all-zero file, then takes in the Room's progress
- [ ] Received files go through `SaveFile::merge`. Our file is sent again when the merge says the sender lacks something, and whenever our own changes
- [ ] The refreshed `Auth` cookie of every reply is used, so a Room lasts longer than the 12 hours of the first one
- [ ] Sync is one more branch of the Session task's `select!` (ADR 0002). It survives the emulator closing, and lost connections are retried with a growing delay
- [ ] Server, port, password and category are entered in a separate OS window. A failed login says why
- [ ] Tested against the Go server in `SM64StarDisplay/SyncServer`, with the C# client in the same Room if it runs under Wine or mono

Note: Net64 is dropped, so nothing is polled or sent for the `net` category. Never test against a public server.
