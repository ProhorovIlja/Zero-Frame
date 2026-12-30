# Project state

Concept baseline: DEC-001 through DEC-055. Read AGENTS.md and DECISIONS.md. No background work.

Research: rollback, performance, prototype contract, combat systems, moveset design, replay/ghost/training and validation plan recorded. Free character/animation/environment candidates registered; Freesound license policy reviewed. Asset imports and playtests remain pending.

2026-12-30: initial experimental P0 headless Rust prototype added under prototype/. Reused existing Beyond the Jungle Drive toolchains: Rust/Cargo 1.97.1 installed and executed on Linux x86_64; Godot 4.8 headless version command succeeded. Archive sizes matched Drive metadata; upstream cryptographic provenance not verified. Offline cargo test and cargo test --release each passed three tests (replay/restore equality, simultaneous single hit, timer/bounds). No external dependencies. Placeholder combat numbers are not balance decisions. P0 remains incomplete: vertical movement, velocity, collision, reset, canonical serialization/hash, robust rollback divergence tests and broader input validation pending. Godot integration not yet implemented. No playable build. Next: finish P0/P1, verify dependencies and assets, then Godot adapter and local prototype.

P0/P1 follow-up: added jump/gravity, grounded pushboxes, height contact, reset, canonical encoding/checksum, input masking and bounded local rollback correction. Seven tests passed in debug and release offline on Linux. Pending: canonical decoding, rollback across predicted round end, network transport, broader combat and cross-platform validation, Godot adapter. Values remain experimental.

Experimental grounded guard added: blocks normal damage while idle and grounded, cannot cancel active attacks. Nine tests passed in each offline debug and release build. Guard input and damage behavior are temporary, not final balance or control decisions. Standing/low distinction, blockstun and other defenses remain pending.

Frame-indexed rollback::Session added alongside legacy Timeline. Tested reversal of predicted KO, out-of-order corrections and expired/future rejection. Local Linux offline debug and release each passed 12 tests. New Session is preferred for future integration; legacy Timeline remains for now. Network transport, prediction policy, round transitions and Godot adapter remain pending.
