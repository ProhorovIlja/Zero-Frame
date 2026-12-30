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

## Rollback lab (experimental)

Press **T** to toggle a deterministic local simulated link and reset the match.
P1 remains immediate; P2 input arrives 3–6 simulation frames later (50–100 ms at
60 Hz), with every seventh frame's initial copy modeled as missing and its
replacement delivered six frames later. This deliberately creates out-of-order
arrival. The test harness does not use a socket, physical network, real packet
loss detection or retransmission protocol.

The Rust peer predicts the last known remote input, replays a corrected suffix
once when an authoritative input changes the predicted timeline, rejects
conflicting duplicates and stalls rather than evict unconfirmed frames. The
32-frame history and delay values are test settings, not final online settings.
The HUD distinguishes match-state ticks from session frame and displays
confirmation progress and rollback counters. Predicted round ends are not
treated as final while the corresponding game frames remain unconfirmed.

Tests compare complete states of two peers and an authoritative trace, including
a predicted KO reversed by late guard input. The Godot smoke test separately
runs 600 frames through both native local and simulated modes and compares their
canonical-state diagnostic checksums after draining delayed input. This is not
a proof of arbitrary cross-platform convergence or an online-ready netcode.

Research: [GGPO](https://github.com/pond3r/ggpo/blob/master/doc/README.md) for
speculative inputs, state restore and replay without presentation side effects.
No GGPO source code was copied; this is a small independent prototype.
Future transport must handle frame/session identity, bounded future buffering,
loss/retry, handshake/checksum exchange, disconnect and resync policy, and
latency-aware pacing. Effects and audio must avoid duplicate playback on replay.

## Experimental input datagram

`wire::Packet` defines a bounded, versioned little-endian UDP payload (32-byte
header + 1–32 frame inputs). It validates magic/version, reserved byte, length,
session/sender context, input mask and frame-range overflow before returning
decoded data. The acknowledgement field is not a trusted statement: future
transport must validate it against sent history. Session identity is not
authentication; encryption, handshake, rate limiting, retransmission, robust
packet scheduling and resync remain pending.

The test suite includes a real UDP loopback test: two bound local sockets exchange
input batches, apply predictions/corrections and each match the authoritative
state every four frames over 120 frames. The Godot lab still has no live socket
mode. No public network or remote endpoint is contacted.

Further reference: [GGRS main loop](https://github.com/gschup/ggrs/blob/main/docs/main-loop.md)
and [Rust UDP sockets](https://doc.rust-lang.org/std/net/struct.UdpSocket.html).
GGRS is a candidate for comparison, not an installed dependency.

## Private two-client loopback (experimental)

The transport exchanges a small version/rules/initial-state control message,
then resends its bounded window of unacknowledged input frames. Cumulative
acknowledgements are validated against the offered boundary, older ACKs are
ignored, and future inputs are buffered within 32 frames. The control messages
carry acknowledgements even if simulation is stalled. Both send and prediction
windows stall rather than silently drop required inputs. Old confirmed frames
outside history are ignored, including conflicting copies that can no longer
be checked. Input packets are preflighted before mutation.

Build as above, then manually run a bounded integration test (Python 3 required):

```sh
python3 prototype/test_two_clients.py
```

This launches two independent Godot headless processes using two transient
localhost ports and a fresh session number. Both run 180 frames, compare the
native checksum against an offline reference, and wait for both input
boundaries to confirm before exiting. The parent cleans up both child
processes on success or failure.

For an interactive test, start two separate terminals in the repository root:

```sh
godot --path prototype/client -- --net=32101,32102,97531,0
```

```sh
godot --path prototype/client -- --net=32102,32101,97531,1
```

Use a new matching positive session number each match and two available ports.
Each client uses P1 keyboard controls or its first connected pad for its
assigned fighter. R/T/Escape do not change simulation state in direct mode;
exit both clients and restart to play another match. Only one focused window
can receive keyboard input normally, so two physical players on one computer
may need a separate arrangement. The loopback listener binds only 127.0.0.1.

The loss/reorder test models a 20% periodic drop pattern plus a 45-tick complete
outage, delayed and duplicate packets. It verifies eventual convergence and
acknowledgement drain. The independent-client test uses actual localhost UDP
without modeled network loss. Neither is proof of public Internet reliability.
Handshake identity is not authentication; the rules revision is manually
maintained; there is no secure session negotiation, NAT traversal, congestion
control, disconnect timeout, pacing, desync recovery or matchmaking yet.
GGRS design references: [main loop](https://github.com/gschup/ggrs/blob/main/docs/main-loop.md),
[changelog](https://github.com/gschup/ggrs/blob/main/CHANGELOG.md). This
implementation does not include GGRS code.
