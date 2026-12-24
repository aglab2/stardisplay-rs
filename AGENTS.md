I am learning how to use skills in `.claude/skills` folder.

This project is a Rust rewrite of Star Display. The golden implementation is the C# code in `SM64StarDisplay` (gitignored). You must cross reference your implementation with it. Golden means matching behaviour, not pixels. When the original looks buggy, ask me instead of silently copying or fixing it.

Vocabulary is in `GLOSSARY.md`. Decisions are in `docs/adr`; read them before touching Sync, the session task or the elevator.

Tickets are in `tickets/rust-rewrite/issues`. Whenever a ticket is finished, check its boxes, set its `Status` to `completed`, add what the next agent should know as a `Note:`, and move it to `issues/completed`. Pick any ticket whose blockers are completed. `ready-for-human` tickets are for me.

Prefer direct file edits over passive analysis or read-only stalling.

Never edit `Cargo.toml` files to add dependencies. Use `cargo add` always.

Avoid using comments in the code, doc comments included. We are experts - I know Rust well enough to read it. Only if code is impossible to understand without a comment, add one: a copied quirk of the original, a magic number, an ordering that security depends on.

`crates/core` is pure logic: no OS, GUI or network. `crates/emulator` accesses emulator memory. `crates/elevator` is the only code that runs with extra rights, so keep it tiny. `crates/app` is everything else.

Real-data testing is mandatory: anything that reads a ROM, a RAM dump or a layout must be recorded from the C# code into `crates/core/tests/golden.tsv` and compared in `crates/core/tests/golden.rs`. Unit tests on synthetic bytes alone are not enough. Inputs live in `fixtures/{dumps,roms,layouts}` (gitignored; the golden tests skip what is missing). To record, with mono and `csc` installed:

    tools/record-golden/run.sh SM64StarDisplay <Newtonsoft.Json.dll> > crates/core/tests/golden.tsv

Review the diff of `golden.tsv`: every changed line must be explained by your change.

Emulator changes must be tried on a running emulator with `cargo run --release -p stardisplay-emulator --example probe <rom>`.

Before finishing a ticket, these must be green: `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `cargo check --workspace --target x86_64-pc-windows-gnu`.

Feel free to make commits as you go when tickets are completed.
