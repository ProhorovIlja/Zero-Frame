# Zero Frame — local combat lab

Experimental presentation of the existing deterministic Rust simulation through a native Godot GDExtension. Godot samples input and displays snapshots at 60 physics ticks/second. Rust owns the match state. No assets, network transport, final controls or final gameplay balance are implied.

## Linux x86_64

Install Rust/Cargo (verified with 1.97.1), a C linker, and Godot 4.8 (verified headless). From the repository root:

```sh
bash prototype/build_lab.sh
godot --path prototype/client
```

The build pins godot-rust 0.5.6 and its dependency lockfile, targeting the Godot 4.4 API. The first Cargo build downloads dependencies unless they are already cached. For an existing verified offline vendor setup, configure Cargo accordingly and pass `--offline` to the build script. Do not fetch or commit proprietary assets.

## Windows x86_64 (unverified)

Install 64-bit Godot, Rust with the MSVC toolchain and the MSVC C++ build tools. From PowerShell in the repository root:

```powershell
cargo test --locked --manifest-path prototype/Cargo.toml
cargo build --locked --release --manifest-path prototype/bridge/Cargo.toml
New-Item -ItemType Directory -Force prototype/client/bin | Out-Null
Copy-Item prototype/bridge/target/release/zero_frame_bridge.dll prototype/client/bin/
godot --headless --path prototype/client --editor --quit-after 120
godot --headless --path prototype/client --script res://smoke.gd
godot --path prototype/client
```

Use the Godot executable path if it is not on PATH. Windows compilation and physical input testing are pending.

## Temporary controls

| Action | Player 1 | Player 2 | Gamepad |
|---|---|---|---|
| Move | A/D | Left/Right | D-pad/left stick |
| Jump | W | Up | A / south |
| Attack | F | K | X / west |
| Guard | G | L | RB / right shoulder |

R resets; Escape toggles pause. The first two currently connected pads are assigned in connection-list order; keyboard remains active. Device assignment, remapping, disconnect handling, onboarding and real hardware checks are future work. The lab uses primitive debug shapes, not final character models.

## Verification

The headless script tests actual native class registration, snapshot values, grounded pushboxes, guarded and unguarded hits, jumping, reset and the main scene's physics callback. No rendering, pad hardware, online matches or cross-platform determinism are validated by this script.

References: [godot-rust](https://github.com/godot-rust/gdext), [Godot API-version selection](https://godot-rust.github.io/book/toolchain/godot-version.html).
