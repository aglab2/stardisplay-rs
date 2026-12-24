# Sync matches the C# client exactly

Rust and C# players share **Rooms** on the same Go server, so the client copies the original's protocol and its merge rules byte for byte. That includes two behaviours that look like bugs: joining a Room wipes the player's **Save File** without warning, and incoming files are merged by ORing every byte, which garbles coin scores (50 and 77 become 127) and checksums.

## Considered Options

- **Merge only stars and progress flags, or take the higher coin score.** Rejected: players in a mixed Room would see different results depending on their client.
- **Combine progress on joining instead of wiping.** Rejected: joining is meant to replace the player's progress with the Room's.
