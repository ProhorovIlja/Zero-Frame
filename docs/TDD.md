# Technical design document — candidate architecture
Not a validated implementation. See DECISIONS.md.
## Platform
Native Windows x64 first candidate; Linux later. Godot 4 presentation and Rust deterministic simulation via GDExtension are candidates. Compare integration cost and portability before pinning versions.
## Simulation contract
Fixed 60 ticks/s candidate, integer or fixed-point authoritative state, deterministic RNG, stable iteration order, explicit input frames, no wall clock or render dependencies. Snapshot/restore, canonical state hashing and versioned serialization. Rendering interpolates independently; never feeds physics back into simulation.
## Modules
combat-core: movement, collision, state machine, damage and round rules; move-system: data-driven startup/active/recovery, hitboxes, cancel windows and validation; input-system: buffering, motions, device abstraction; rollback: prediction, snapshots and resimulation; replay: versioned inputs and initial state; godot-bridge: presentation adapter. AI consumes permitted observations and emits ordinary inputs.
## Network
Evaluate GGRS and alternatives. Test determinism and rollback before full multiplayer. Server validates ranked results and progression; investigate relay/NAT traversal, reconnect, bad connection adjudication and cheating. No backend dependency for local prototype.
## Performance
Measure input-to-display latency, frame times, rollback cost, memory and shader stalls. Research Vulkan/D3D12, upscaling, low-latency SDKs and DirectStorage; no promise of support until compatibility and benefit verified. Frame generation not a competitive priority.
## First prototype
Two placeholder fighters, one arena, movement, jump, block, basic attacks, hitstun, round timer, local inputs, debug frame display. Unit tests for state transitions, collision and replay determinism; simulated latency and rollback tests before online expansion. Placeholder visuals must use primitives or verified free assets.
## Security
No secrets in public repository. Treat client data as untrusted. No kernel anti-cheat unless justified later. No scheduled jobs or automated workflows.
