# One tokio task owns the Session

A single tokio task owns the emulator **Session** and waits on whichever comes first: the tick timer, a Sync message, a user command or shutdown. The original polled the network from its tick loop, and a separate emulator thread would have had to do the same with its channels. Any failed memory access drops the whole Session, so no address or ROM data from a dead emulator can be reused.

## Consequences

- Memory reads are blocking calls made directly inside the task. This is deliberate: they take microseconds, and wrapping them in async would add nothing.
- The initial memory scan is long CPU work, so it runs through `spawn_blocking`.
