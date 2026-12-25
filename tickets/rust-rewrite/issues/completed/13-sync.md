# 13: Join a Room

**What to build:** The player joins a Room and shares stars with players using this or the C# version.

**Blocked by:** 09 — Edit the Save File

**Status:** completed

- [x] The protocol of `SyncManager` is matched exactly: login form, `Auth` cookie, `sd/longpoll` with `since_time`, `sd/post` with the category as the field name (ADR 0001)
- [x] Joining clears the Save File without a warning and sends an all-zero file, then takes in the Room's progress
- [x] Received files go through `SaveFile::merge`. Our file is sent again when the merge says the sender lacks something, and whenever our own changes
- [x] The refreshed `Auth` cookie of every reply is used, so a Room lasts longer than the 12 hours of the first one
- [x] Sync is one more branch of the Session task's `select!` (ADR 0002). It survives the emulator closing, and lost connections are retried with a growing delay
- [x] Server, port, password and category are entered in a separate OS window. A failed login says why
- [x] Tested against the Go server in `SM64StarDisplay/SyncServer`, with the C# client in the same Room if it runs under Wine or mono

Note: Net64 is dropped, so nothing is polled or sent for the `net` category. Never test against a public server.

Note: tried with a real game, the Go server and the unchanged `SyncManager.cs` under mono in one Room, all in a sandbox without a network (see ticket 09). The server asks `api.ipify.org` for its address when it starts, so its `main.go` was replaced for that.

- `sync.rs` speaks the protocol in its own tasks and hands over `RoomEvent`s, one more branch of the `select!`. `Session::share` clears, sends and merges.
- Nothing may be sent between "Login" and the answer, or the old file ends up in the Room and comes back.
- A reply can carry several files. All are merged, while C# keeps only the last. An expired login is renewed with the password, C# retries forever without a pause.
- While another Hack runs, nothing is shared. C# mixes the stars of both. A Room belongs to the ROM name and checksum it was joined with; `Display::sharing_paused` says why sharing is paused.
