# Zero Frame — offline training and developer combat lab

Experimental presentation of the existing deterministic Rust simulation through a native Godot GDExtension. Godot samples input and displays snapshots at 60 physics ticks/second. Rust owns the match state. The current transport is private localhost only. Final assets, controls, gameplay balance and public online play are not implied.

## Player-first offline training (default scene)

The default startup is now the free training scene: no local versus, CPU match, lobby or network connection. Both fighters use the same Balanced profile and default move set. Choose a stationary dummy, standing/crouching guard, repeat attacks, or a simple reactive sparring bot (12-tick delayed observations, no access to live player input). Health refills after a quiet interval; KO resets after 45 ticks; timer never expires. All actions run through the same authoritative Rust simulation.

Keys 1–5 select bot, R resets, Esc pauses, period advances one tick while paused, H toggles boxes, M switches Classic/Modern (resets), Z toggles the optional animation preview, V mutes the bundled CC0 impact audio. Gamepad Start pauses, Back resets, right-stick click cycles bot. Use the existing P1 action bindings below. The procedural rig is the default for all moves; the optional CC0 mannequin previews locomotion, jump, crouch, punches and reactions, falling back to the procedural rig for unmatched moves. It is not final animation or hitbox calibration.

Optional one-time asset setup before importing/building (requires internet and Python 3):
```sh
python prototype/fetch_practice_assets.py
```
See client/assets/README.md for attribution and hash. Runtime does not access the internet. To open the retained developer lab, run `godot --path prototype/client res://lab.tscn`.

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
godot --headless --path prototype/client --import
godot --headless --path prototype/client --script res://smoke.gd
godot --headless --path prototype/client --script res://practice_smoke.gd
godot --path prototype/client
```

Use the Godot executable path if it is not on PATH. Windows compilation and physical input testing are pending.

## Temporary controls

| Action | Player 1 | Player 2 | Gamepad |
|---|---|---|---|
| Move | A/D | Left/Right | D-pad/left stick |
| Jump | W | Up | A / south |
| Forward/back/air dash | Double tap A or D | Double tap Left or Right | Double tap horizontal direction |
| Light | F | K | X / west |
| Heavy overhead | E | J | Y / north |
| Guard | G | L | RB / right shoulder |
| Crouch | S | Down | B / east, d-pad down, stick down |
| Low attack | S + F | Down + K | Crouch + light |
| Sweep | S + E | Down + J | Crouch + fresh heavy |
| Ground strike | F + E | K + J | Fresh light + heavy together |
| Quick rise / recovery roll | W / A or D + W | Up / Left or Right + Up | Fresh jump with optional direction while downed |
| Low guard | S + G | Down + L | Crouch + guard |
| Parry | G + F | L + K | Guard + fresh light press |
| Throw / throw break | G + E | L + J | Guard + fresh heavy press |
| Spot dodge | G + W | L + Up | Guard + fresh jump press |
| Combo escape (eligible hitstun only) | G + W | L + Up | Guard + fresh jump press, no other attack/crouch |

R resets; Escape toggles pause. The first two currently connected pads are assigned in connection-list order; keyboard remains active. Device assignment, remapping, disconnect handling, onboarding and real hardware checks are future work. The default view uses original procedural 3D models; Z toggles the retained 2D debug view. Neither is final character art.

## Verification

The headless script tests actual native class registration, snapshot values, grounded pushboxes, guarded and unguarded hits, jumping, reset and the main scene's physics callback. The script also verifies the 3D scene graph, framing, projected hitboxes, profile scaling, snapshot-driven poses, replay seek and view transitions. It does not validate rendered pixels, GPU performance, pad hardware, public online matches or cross-platform determinism.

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
session/sender context and frame-range overflow before returning
decoded data. The acknowledgement field is validated against the offered boundary by the
experimental transport below. Session identity is not authentication; secure
negotiation, encryption, rate limiting and resync remain pending.

The test suite includes a real UDP loopback test: two bound local sockets exchange
input batches, apply predictions/corrections and each match the authoritative
state every four frames over 120 frames. The subsequent Godot loopback mode also uses actual sockets. No public
network or remote endpoint is contacted.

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

This launches two independent Godot headless processes per run, first with default
loadouts and then with distinct customized loadouts, using transient localhost ports
and fresh session numbers. Both run 180 frames per run, compare the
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
For customized rounds, pass identical absolute P1-then-P2 loadout IDs to both
clients, for example `--loadouts=1,2,4,6,8,10,11,0,3,5,7,9,10,11` before or after the net
argument. Different pairs fail the initial-state handshake and do not advance.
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
control, automatic desync recovery or matchmaking yet. See the following
section for experimental liveness, frame pacing and confirmed checksums.
GGRS design references: [main loop](https://github.com/gschup/ggrs/blob/main/docs/main-loop.md),
[changelog](https://github.com/gschup/ggrs/blob/main/CHANGELOG.md). This
implementation does not include GGRS code.

## Confirmed checksums, pacing and timeout (control protocol v2)

The control datagram is now 64 bytes, incompatible with v1. The input datagram
layout is unchanged but input version is now 2. Current rules revision is 18. Clients must run the same build.
Every 8 confirmed simulation frames, the endpoint records a diagnostic checksum
of the state at that boundary, never the predicted state. A stop-and-wait
exchange repeats each checkpoint until the other client reports verification;
both peers retire only checkpoints acknowledged in both directions. A backlog
of 64 frames causes a stall rather than silently abandoning checks. A mismatch
is terminal for the detecting endpoint; neither speculative state nor an
unverified checksum advances its confirmation boundary. This is diagnostic
desync detection, not cryptographic authentication, evidence for ranked
results, or automatic state recovery.

The sender also advertises its session frame. The client cannot advance more
than eight frames beyond the most recent accepted remote frame. This simple
hard cap is a conservative prototype, not adaptive time synchronization. All
I/O continues during a pacing stall.

During active loopback polling, five seconds without an accepted datagram
causes a sticky timeout (also applies while waiting for handshake). The client
halts instead of assigning a winner. It uses a monotonic clock and no threads.
The Godot HUD shows verified boundary, peer frame, and explicit timeout or
desync status. Restart both clients after an error.

The manual two-client test now requires both peers to verify checkpoints
through frame 176 during a 180-frame match, then compares the full final
checksum to an offline reference. It additionally runs one client against a
silent localhost socket to validate the real wall-clock timeout. Unit tests
inject a corrupted confirmed checksum, hold a check until its inputs are
confirmed, and verify pacing stall/resume. These tests are not proof of
cross-platform determinism or resistance to malicious peers.

References: [GGRS main loop](https://github.com/gschup/ggrs/blob/main/docs/main-loop.md),
[bevy_ggrs desync debugging](https://github.com/gschup/bevy_ggrs/blob/main/docs/debugging-desyncs.md),
[Rust Instant](https://doc.rust-lang.org/std/time/struct.Instant.html).
No external code copied. Timing and checkpoint constants remain experimental.

## Local training and replay

Local mode records the actual inputs of both fighters from the selected match
start, up to round end (maximum 5,940 frames). Dummy playback and takeover are
also recorded as the actual inputs used, so exported branches reproduce exactly.
Recording is independent of the current combat rules. Network/latency modes reject these local-only
tools, and no training input is injected into network matches.

| Key | Action |
|---|---|
| F2 | Start/stop a P2 dummy input recording (up to 600 frames, 10 seconds) |
| F3 | Start/stop loop of the recorded dummy clip, with P1 still controlled |
| F5 | Save current recording or takeover branch to the single local replay slot |
| F6 | Play the current recording (or restart an ordinary loaded replay) |
| F7 / F8 | Take over P1 / P2 during replay; other fighter follows original trace |
| F9 | Load the saved replay slot and pause |
| , / . | Seek back/forward 60 frames during ordinary replay; pause at result |
| Escape / N | Toggle pause / advance one frame while paused |
| H | Toggle authoritative strike/hurtbox overlay |
| F12 | Select attack slot for customization |
| F10 / F11 | Cycle P1 / P2 compatible strike and start a paused new local round |
| R | Reset to live match, keep dummy clip in memory, stop recording/loop |
| T | Switch latency mode; resets local training state |

The dummy uses recorded absolute left/right input, not a facing-relative AI or
reactive script; its recording is in memory only. Takeover branches stop at the
source end or an earlier round end, and can be saved separately before resetting.
Save the original first if needed. Frame display reports the actual input mask
and current attack phase, stun, result and latest received combo; no measured
frame advantage or animation-driven per-limb hitboxes are implemented yet. H shows
the actual current integer strike and hurt volumes. Special eligibility rules still apply.

Replay format `ZFRP` v6, combat revision 17: a fixed little-endian 48-byte header
(including fourteen strike IDs, two control style IDs, two physical profile IDs and two appearance IDs) and two input bytes per frame, capped at 11,928 bytes. Length, magic/version,
input masks, no frames after round end, trace and final diagnostic checksums are
validated before replacing live state. The file contains no executable scripts,
assets or personal data. Checksums are diagnostics, not signatures. F5 explicitly
overwrites `user://zero_frame_last.zfr`; there is no replay browser, atomic
save, multi-slot system or online replay capture yet. A malformed load leaves
current match state unchanged. Future incompatible combat changes must bump
the replay combat revision.

The native smoke test verifies save/load using a unique temporary user file,
cleans up that file, compares replay and takeover checksums, and checks dummy
looping against an independent local trace. No real user save is modified.

Research: [Ikemen GO replay API](https://github.com/ikemen-engine/ikemen-go/wiki/Lua),
[Ikemen GO dummy module](https://github.com/saintjr2004/Ikemen-GO-RecordReplay),
[Godot persistent data path](https://docs.godotengine.org/en/stable/tutorials/io/data_paths.html).
No external code copied. For future higher-detail licensed 3D models and animation, investigate the
free subsets of [Quaternius Universal Animation Library](https://quaternius.com/packs/universalanimationlibrary.html)
and [UAL2](https://quaternius.com/packs/universalanimationlibrary2.html) (CC0);
the full animation libraries are not necessarily free. Neither has been
downloaded, inspected at file level or integrated in this milestone.

## Extended combat rules (experimental)

Combat rules are defined in `src/combat.rs` and the strike catalog in `src/moveset.rs`. All ages are inclusive, 1-based at
60 Hz; a new action may start immediately after its final recovery age.

| Default move | Startup | Active | Recovery | Damage | Hitstun | Blockstun | Reach |
|---|---:|---:|---:|---:|---:|---:|---:|
| Light mid | 3 | 2 | 7 | 80 | 10 | 6 | 120 |
| Heavy overhead | 6 | 3 | 15 | 140 | 18 | 10 | 145 |
| Crouching low | 4 | 2 | 12 | 65 | 12 | 7 | 105 |

Numbers are prototype values, not balance targets. Light can be performed in
the air; heavy and low must start grounded. Low attacks require a grounded
target. Standing and low guard block light; overhead requires standing guard
and low requires low guard. Blocks deal zero chip damage. Hitstun prevents
movement, jump, attacks and guard; blockstun prevents movement and attacks but
allows changing guard stance. Stun duration counts subsequent locked ticks.

Guard + a **fresh** light input while grounded and not crouching starts parry.
Its ages 1–4 can parry a strike, then ages 5–18 are vulnerable recovery.
Success stops the attacker for 16 frames and clears the defender's parry action.
The attacker cannot guard-cancel an active attack. Light can cancel to heavy, low
or either provisional motion strike on fresh input immediately after the actual contact age
through contact age + 2 (three possible next unfrozen ticks), or via a strike buffered during the confirmed hitstop, never on block/whiff. Heavy, low and motion strikes cannot themselves cancel. Consecutive
hits scale damage by 15 percentage points per prior hit with a 35% floor and
reduce hitstun by two ticks per prior hit with a four-tick floor. This is a
limited chain prototype, not proof against all infinite sequences.

All contacts use the same immutable post-movement fighter snapshot, so
simultaneous hits trade independently of iteration order. Catalog strikes now
use directional integer rectangle overlaps against pose-dependent hurtboxes.
HUD H shows current authoritative volumes, not animated mesh collision. Numeric combo damage is
damage received during the latest hit sequence, retained until the next hit
sequence or reset. No general offensive meter, chip, air combos, character progression or final balance are implemented by this stage.

Input bits 5 and 6 represent heavy and crouch. Bit 7 represents Special in
Modern only, rejected in Classic by style-aware peer/replay/training checks. Canonical state serialization is v17; replay combat
revision is 17 and transport rules revision is 18. Previous combat replays and
previous build handshakes are rejected rather than silently misinterpreted.
The replay header contains both loadouts, control styles, physical profiles and appearance IDs; the UDP packet layout remains unchanged (input version 2).

References: [Ikemen GO guard flag documentation](https://github.com/ikemen-engine/Ikemen-GO/wiki/State-controllers-%28new%29)
and [Godot move-data example](https://github.com/aminRX/shoto-fighter-godot/blob/main/core/move_data.gd).
No source code or game assets were copied; only generic design patterns informed
this original ruleset.


## Throw, throw break, spot dodge and knockdown

The grounded, non-crouching chord priority is throw, parry, then spot dodge.
A throw has one contact at age 5 (range 80 inclusive, both fighters grounded);
a miss recovers through age 22. Throws bypass guard, parry and spot dodge but
cannot grab airborne or stunned fighters. A simultaneous landed strike against
the grabber prevents the throw. Simultaneous valid throws break each other.

At contact both fighters become locked. The defender can break immediately
on contact or during any of the following five ticks using guard + a **fresh**
heavy press. Holding heavy before the break does not count. A break inflicts
no damage and locks both fighters for ten subsequent ticks. An unbroken throw
deals 120 damage, locks the attacker for 12 subsequent ticks and knocks the
defender down for up to 18 ticks followed by six wakeup ticks. Ordinary strikes
and throws cannot hit knockdown or wakeup; the ground-only strike and early
recovery rules below are the explicit exceptions. Normal actions resume on
the next tick after wakeup.
The round clock continues, and any unresolved throw is canceled on expiration.

Spot dodge (guard + fresh jump, grounded and standing) lasts 16 ticks; ages
2–6 evade strikes but not throws. It does not change lateral position. Startup
and recovery are vulnerable. All durations and damage remain provisional;
there is no free-form 3D sidestep.

The pending throw attacker and break countdown are included in rollback state
and diagnostic checksums. The native bridge exposes them in throw_status()
and the HUD shows a break prompt plus debug poses for knockdown/wakeup.

Reference for terminology: [Fighting Game Glossary](https://glossary.infil.net/).
Only generic mechanics were studied; no source or assets were copied.


## Impact stop and bounded strike input buffer

Strike contact triggers a shared deterministic impact freeze on the following
ticks: light hit 3, heavy hit 5, low/sweep hit 4, ground hit 2, block 2, parry 3. Simultaneous
contacts use the maximum, not the sum. Whiffs, dodges and throws add no
impact stop. Movement, gravity, move age and stun countdowns freeze for both
fighters; the 60 Hz session and round clock still advance. The active contact
is not repeated and damage is applied once. A terminal round clears freeze
and any pending strikes rather than delaying the result.

The single-slot strike buffer remembers a fresh light, heavy, crouching low, sweep or ground strike
during recovery, stun or impact stop, except the pending throw-break window. The newest strike replaces the previous
one, expires after five non-frozen ticks (including capture on a normal tick)
and is consumed once when legal. Freeze does not age the buffer; releases
still update previous inputs. Held attacks never generate repeat presses.
Guard or a fresh jump without a simultaneous strike clears the pending strike,
as does a newly inflicted stun. Heavy and low require ground at capture and execution. Defensive chords,
jump, movement and throw-tech inputs themselves are not buffered.

A confirmed light may use a heavy/low/motion strike buffered during its confirmed hitstop
on the first legal cancel tick. A strike entered before confirmation or on
block/whiff cannot automatically use the cancel window; it may only execute
as a normal move if still valid when recovery ends. Hitstop is not part of
startup/active/recovery measurements. This is a fixed provisional buffer,
not a motion-input parser, option-select system or finalized accessibility
policy.

Freeze, buffered move, remaining lifetime and cancel eligibility are in
canonical state v17. The native bridge exposes input_buffer_status() with
[stop, P1 move, P1 lifetime, P2 move, P2 lifetime]; the debug HUD shows
impact stop and, when H diagnostics are enabled, queued strikes.

Reference: [Fighting Game Glossary: Hitstop](https://glossary.infil.net/?t=Hitstop).
Reviewed the public [Ikemen GO project](https://github.com/ikemen-engine/Ikemen-GO/)
as an engine reference; no code or assets were imported.


## Planar mobility

Movement stays on the side-view plane. A double tap of the same absolute
horizontal direction, separated by raw neutral input, within nine subsequent
non-frozen ticks starts a dash. Opposite direction, both directions, guard,
crouch, a started action, jumping or stun interrupt the pending tap. Holding a
direction does not repeat the command. Dash detection is only on actionable
ticks, with attacks and jumps taking priority. Hitstop pauses movement and tap
lifetime but continues tracking raw input edges; taps during freeze do not start
dashes. Direction is locked in world space at dash start, not changed by a
subsequent facing reversal.

Ground forward dash: 7 ticks at 14 units/tick. Backdash: 8 at 12.
Walk remains 8 units/tick. Dashes start moving on their activation tick and
are committed, vulnerable and cannot guard or strike until complete (including
the final dash tick). The existing strike buffer can queue a late attack.
All movement uses the same arena clamp and low-altitude pushbox resolution.
The prototype dash does not grant invulnerability or attack-cancel privileges.

Air movement accelerates toward ±8 at 2 units/tick, with 1 unit/tick neutral
drag when actionable. Directional takeoff inherits walking velocity. Aerial
attack retains horizontal drift, while a landed hit interrupts motion.
One air dash per airtime: 6 ticks at 16 units/tick, gravity continues; landing
interrupts the dash, resets horizontal velocity and restores availability.
Being hit does not restore an airborne dash. After a dash the next actionable
air tick returns to the ordinary steering speed range. No free flight, sidestep,
wavedash or additional jump mechanic is implemented. No new input bits.

Motion's velocity, dash kind/direction/ticks, tap history and air-dash
availability are serialized with combat state. The native bridge
movement_data() returns seven integers per fighter: commanded horizontal
velocity, dash type (0 none, 1 forward, 2 back, 3 air), remaining ticks,
dash direction, tap direction, tap lifetime and air dash spent flag. The HUD
shows active dash state and H displays movement diagnostics. Values and input
timings are experimental, not final balance or accessibility policy.

Research references: [Fighting Game Glossary: Dash](https://glossary.infil.net/?t=Dash),
[Ikemen GO character features](https://github.com/ikemen-engine/ikemen-go/wiki/Character-features).
No external code or game assets were copied.


## Sweep, ground strike and recovery options

| Move | Active ages | Total ages | Base damage | Reach |
|---|---:|---:|---:|---:|
| Sweep (crouch + fresh heavy) | 8–10 | 19 | 90 | 110 |
| Ground strike (fresh light + heavy together, standing) | 4–5 | 18 | 45 | 105 |

Sweep is a grounded low with ten ticks of blockstun. It cannot hit airborne
targets; a clean hit causes the same knockdown as an unbroken throw. Ordinary
strike scaling still applies to sweep damage; knockdown duration itself is
fixed. Neither new strike can be a light-confirm cancel destination. Ground
strike requires both attack edges on the same tick (existing guard and crouch
chord priorities still apply) and does not automatically select a move from
the opponent's current state.

Ground strike can only hit a grounded, still-knocked-down target in range.
The single allowed ground hit per knockdown deals up to 45 remaining HP,
records a separate damage sequence, triggers two ticks of global impact stop,
and does **not** reset knockdown, relaunch or impose new stun. Normal moves
and throws cannot hit downed or waking targets. Standing, airborne, already-hit
or recovering targets are missed by ground strike. Both pre-tick and
post-movement snapshots must indicate knockdown, so early rise or automatic
wakeup on the exact contact tick wins. A new knockdown resets the one-hit cap.

The first six completed unfrozen knockdown ticks cannot be skipped; after
that a fresh jump input without guard/crouch starts six invulnerable wakeup
ticks immediately. An earlier held button does not queue the rise. No input
means automatic in-place recovery at the end of 18 knockdown ticks. A fresh
jump with one horizontal direction chooses a recovery roll, moving 9 units
per subsequent wakeup tick (54 total in open space), with the usual arena
clamp and pushboxes; simultaneous left/right selects in-place rise. Movement
direction is fixed, normal actions are locked until the tick after wakeup,
and the final locked tick remains protected. Hitstop samples raw input but
does not advance or initiate recovery. Round termination cancels further
roll movement. There is no ground relaunch, repeated ground hit or invulnerability after
wakeup. Overall infinite-combo safety and final balance remain unproven.

The ground-hit cap and roll direction are part of canonical state v17.
The native bridge ground_status() returns three integers for each fighter:
ground hit consumed, recovery roll direction, early rise available.
The HUD shows recovery prompts and the ground-hit limit. Input bits and
packet layouts are unchanged, but replay combat revision 17 and transport
rules revision 18 reject old versions.

Research references: [Fighting Game Glossary: Knockdown](https://glossary.infil.net/?t=Knockdown),
[Quick Rise](https://glossary.infil.net/?t=Quick+Rise),
[Ikemen GO HitDef compatibility notes](https://github.com/ikemen-engine/Ikemen-GO/wiki/Updating-to-1.1).
Only generic design concepts were used; no source or assets were imported.


## Experimental defensive resource: Combo Escape

Each fighter starts the round with one charge, independent of health, damage
received or elapsed time. There is no recharge during the round, no offensive
use, automatic activation, damage bonus or healing. This is a bounded test
resource, not an approved meter count, carryover or economy.

While in ordinary hitstun after at least two consecutive hits with four or
more unfrozen stun ticks left, hold guard and freshly press jump (without
crouch/light/heavy). The same chord remains the ordinary spot dodge outside
hitstun. No use in neutral, blockstun, grab/throw recovery, knockdown, wakeup,
or after the charge was spent. A valid edge during hitstop queues one request
until the first unfrozen tick; it survives release, costs nothing until
activation, and is cleared by new stun/terminal round. A held edge cannot
trigger later by itself.

Activation spends the charge and replaces hitstun with three subsequent
vulnerable startup ticks. On the final startup tick a damage-free pulse tests
center horizontal distance (140 inclusive) and vertical distance (48
inclusive), using the same immutable post-movement snapshot as strikes:

- A normal strike hitting the escaping fighter during startup, including the
  pulse tick, interrupts the attempt. The old combo sequence remains active
  for damage/stun scaling, and the charge stays spent.
- Out-of-range, protected, active parry/dodge targets cause a whiff.
- A grounded, actionable guarding opponent (including legal blockstun guard)
  blocks the pulse. There is no damage or opponent stun.
- Success interrupts opponent action/motion and places both fighters in ten
  subsequent vulnerable recovery/recoil ticks. Both move 48 units apart in
  world space, bounded by the arena walls, without healing or damage.
- Whiff/block leave the escaping fighter in 18 subsequent vulnerable recovery
  ticks, with the opponent free to punish. There is no guard during recovery.
- Simultaneous successful pulses resolve together with only one separation.

Airborne hitstun is eligible; gravity continues, horizontal movement is
interrupted, and a spent air dash is not restored. No extra hitstop is
introduced by the pulse. The resource does not remove previously taken
damage; success is an escape attempt, not guaranteed safety. No claim is made
that all possible future combo loops are eliminated.

Charge and pending input are serialized in canonical state v17 along with
startup/recovery/recoil and outcomes. Native escape_status() exposes three
integers per fighter: charge available, currently eligible, queued in hitstop.
Godot shows charge/ready/queued/spent and escape phase. The input layout is
unchanged; replay combat revision 17 and transport rules revision 18 reject
previous versions. All timings, availability and risk values are provisional.

Research: [Fighting Game Glossary: Burst](https://glossary.infil.net/?t=Burst),
[Combo](https://glossary.infil.net/?t=Combo), and
[Ikemen GO](https://github.com/ikemen-engine/Ikemen-GO/). Generic counterplay
patterns informed this original resource, without importing code or assets.


## Compatible strike loadouts (experimental)

The fixed, versioned catalog in src/moveset.rs decouples command slots from
strike definitions. Every fighter chooses one strike for each of seven
compatible slots, independently, for 128 combinations per fighter. No points
budget, archetype requirement, progression lock or imported executable
configuration. These are original debug move names and provisional tradeoffs,
not final animations, performance balance or character selection.

| Slot | ID | Definition | Active ages / total | Damage | Reach |
|---|---:|---|---|---:|---:|
| Light | 0 | Quick jab (default) | 4–5 / 12 | 80 | 120 |
| Light | 1 | Long straight | 5–7 / 15 | 75 | 145 |
| Heavy | 2 | High hammer (default) | 7–9 / 24 | 140 | 145 |
| Heavy | 3 | Close elbow | 6–7 / 22 | 110 | 105 |
| Low | 4 | Low poke (default) | 5–6 / 18 | 65 | 105 |
| Low | 5 | Long low kick | 6–8 / 20 | 55 | 130 |
| Sweep | 6 | Wide sweep (default) | 8–10 / 19 | 90 | 110 |
| Sweep | 7 | Short sweep | 7–8 / 20 | 80 | 90 |
| Ground | 8 | Ground palm (default) | 4–5 / 18 | 45 | 105 |
| Ground | 9 | Ground heel | 5–7 / 21 | 55 | 95 |
| Forward special | 10 | Arc drive (default) | 9–11 / 30 | 105 | 165 |
| Forward special | 12 | Drive palm | 7–8 / 25 | 82 | 112 |
| Back special | 11 | Return kick (default) | 8–9 / 28 | 90 | 135 |
| Back special | 13 | Turning heel | 11–13 / 34 | 125 | 155 |

The slot's defense / contact semantics are unchanged (mid, overhead, low,
knockdown or down-only strike). The chosen definition controls actual active
age, recovery, reach, damage and stun data used in simulation. Light confirms
use the actual first resolved hit age, including a late active frame. Universal
throw, parry, dodge, movement and combo-escape mechanics are not loadout slots yet.
The preceding sections' numeric strike examples describe default moves. Forward specials retain mid defense semantics; back specials retain overhead semantics. Full motion and Modern shortcut resolve the same equipped definition. Drive palm offers faster startup and shorter reach (82 manual / 65 shortcut damage); Turning heel offers a slower, longer overhead (125 manual / 100 shortcut).

F12 selects the slot, F10/F11 cycle the chosen fighter's compatible strike and
explicitly start a paused new local round. Escape resumes. Recording or
playback must be exited via R before changing a playback loadout; changing a
live round restarts it and discards the unsaved current trace, so save first
if needed. The core configuration API accepts only a validated pair before
a live round advances, never in replay, latency or direct network mode.
Reset and latency-mode transitions preserve the selected pair. Saved replays
restore the recorded pair and interactive takeover retains it.

Canonical state v17 includes all seven stable IDs for both fighters. Replay
format v6 stores them at bytes 28–41 in P1-then-P2 slot order, following the
existing magic/format/revision/count/final-hash/trace-hash prefix. Malformed
IDs, wrong slots, changed valid IDs inconsistent with the final state checksum,
and old versions are rejected. Control protocol layout is unchanged;
rules revision 18 and initial-state checksum bind both agreed loadouts.
Private peers must configure the same pair out of band before connection;
there is no negotiation, server validation, matchmaking or ranked set lock yet.
Replay hashes are diagnostic, not authentication.

The bridge exposes loadouts(), configure_loadouts(ids), strike_name(id),
next_strike_id(id), active_move_id(player), and strike_info(id). H displays the currently selected slot statistics for both fighters. The HUD and range/phase data
use the selected definitions. A manual two-process custom match verifies
selected strikes for both players against an offline reference.

Research: [Ikemen GO character features](https://github.com/ikemen-engine/Ikemen-GO/wiki/Character-features)
and its [common configuration](https://github.com/ikemen-engine/Ikemen-GO/blob/develop/src/resources/defaultConfig.ini).
No external code or game assets were imported.


## Directional collision geometry (experimental)

The authoritative core uses closed integer rectangles, with Y up, no floating
point or physics-engine dependency. Each selectable strike exposes
an authored profile of two or three active-age rectangles, each with its own
horizontal tip and vertical band.
The target pose has three standing/air volumes, two crouching volumes, or one
downed volume. A normal standing torso retains nominal center-based reach;
actual limb/pose overlaps can be shorter or longer than the old distance test.
Coordinates mirror with the existing automatic facing update. This is not
facing lock, animation-driven geometry, multihit, or final character anatomy.

Crouch pose updates on unfrozen simulation ticks, including committed low and
sweep attacks; the explicit pose bit is frozen through hitstop and serialized
in canonical v17. Low strikes still require a grounded target; ground strikes
still require the old and current downed state and one-hit cap. Dodge, parry,
guard, wakeup, throw and combo-escape priorities are unchanged. Throws,
escape pulses and body push remain separate existing center-distance rules.

H toggles teal physical hurtboxes, gold live strike rectangles and gray spent
strike rectangles.
The native collision_boxes() API emits flat [player,kind,left,bottom,right,top]
records (kind 0 hurt, 1 live strike, 2 spent strike). crouch_status exposes both pose bits.
strike_window() emits first/last active age and contact age for each player.
The overlay shows the *current* post-resolution state, not the pre-contact
snapshot; a trade can clear the attack volume immediately. Hurtboxes alone
do not imply vulnerability. There is no separate eligibility/pushbox display.

Replay format v6 with combat revision 17; wire layouts unchanged with
rules revision 18; previous versions are deliberately rejected. Geometry and
pose behavior remain provisional. Research: [Ikemen GO collision triggers](https://github.com/ikemen-engine/Ikemen-GO/wiki/Triggers-%28new%29)
and [collision configuration](https://github.com/ikemen-engine/Ikemen-GO/wiki/State-controllers-%28changed%29).
Only generic design concepts were used; no source or assets copied.


## Authored multi-active strike windows

All fourteen strike profiles now contain two or three active ticks, each with a
unique geometric profile; the first tick retains the previous volume. Total
duration and first active age are unchanged, so extra active ticks replace
some recovery. Each profile is static original data in moveset.rs; active
duration is derived from profile length. The nominal reach is the first-frame
standing-torso baseline; later tips may retract.

A whiff can connect on a subsequent eligible active tick. First resolved
contact (hit, block, parry, dodge, ground hit) consumes the swing for this
opponent, even if an active rectangle remains. A purely ineligible target
(e.g. airborne against low, protected wakeup) does not consume it. Contact
age is zero until contact, assigned from the immutable snapshot before either
fighter's effects, serialized in canonical state v17 and cleared with a new
action or interrupted action. Hitstop freezes ages; it never duplicates damage.
Light hit-confirm cancellation (including motion strikes) uses the actual contact age through +2, not
the first declared active age. No true multihit attacks or damage changes.

H displays actual active windows and first resolved contact age. A gray
rectangle is an authored active volume that cannot hit again; gold does not
guarantee eligibility. Recovery removes the rectangle. Replays use format v6
and combat revision 17; input lengths remain unchanged, rules
revision 18 rejects old builds. Test-only network mode "late" deliberately
exercises a second-frame Long straight hit and its spent final frame.

Research: [Fighting Game Glossary: Active](https://glossary.infil.net/?t=Active)
and [Ikemen GO active HitDef configuration](https://github.com/ikemen-engine/Ikemen-GO/wiki/State-controllers-%28new%29).
Original geometry/timings; no external source or assets copied.


## Facing-relative motion command prototype

Two original command slots with defaults shown below; compatible variants are listed in the loadout catalog.

| Input (relative to current facing) | Move | Active ages | Total | Damage | Nominal reach |
|---|---|---|---:|---:|---:|
| D, DF, F + fresh Heavy | Arc drive (ID 10) | 9–11 | 30 | 105 | 165 |
| D, DB, B + fresh Light | Return kick (ID 11) | 8–9 | 28 | 90 | 135 |

D is the existing crouch input, DF/DB hold down plus the appropriate
horizontal direction, then release down and hold F/B with the attack edge.
On keyboard P1 facing right: S, S+D, D+E or S, S+A, A+F. P2 facing left:
Down, Down+Left, Left+J or Down, Down+Right, Right+K. Reverse horizontal
directions when fighters switch sides. The same raw bits support pad d-pad
and analog down/direction. Full motion uses the existing raw direction/attack bits, no scripted macro.

Exact down must be a fresh directional edge. Each ordered direction must
be sampled, repeated held samples allowed; no neutral gaps, shortcuts,
opposite horizontal inputs or ambiguous attack chords. Completion within
14 inclusive session ticks (including hitstop). A held down cannot restart
an expired attempt. A side switch invalidates partial history rather than
reinterpreting old world inputs; sampling uses start-of-tick facing. Guard,
jump, airborne state, an invalid direction, attack buttons, new action,
new stun and reset clear partial motion. Failed commands fall through to
the existing normal/chord resolver. Valid motion consumes its history
and uses the existing five-unfrozen-tick strike buffer; contact-confirmed
light may cancel to either motion strike, including input entered during
hitstop. No pre-hit or block-confirm cancel. Command strikes have normal
single-contact geometry, no projectile, invulnerability or auto movement
beyond existing steering.

Motion stage/remaining/facing and alternate command history are serialized in canonical state v17.
command_status() exposes both fighters' partial history; H shows it.
IDs 10/11 are the default equipped forward/back special strikes; IDs 12/13 are compatible alternatives.
Replay format v6 header includes both control styles, physical profiles and appearance IDs, combat revision 17 and transport
rules revision 18 reject incompatible builds; raw input trace reconstructs
motion progress and commands. The manual "commands" two-client test
explicitly executes one move per fighter, comparing both to the offline
reference. Dynamic catalog expansion, accessibility tuning and final balance remain future work.

Research: [Ikemen GO command syntax](https://github.com/ikemen-engine/Ikemen-GO/wiki/Character-features)
and [command buffer documentation](https://github.com/ikemen-engine/Ikemen-GO/wiki/Lua).
Original strict parser and move data; no external source or assets copied.


## Experimental Classic / Modern control styles

Both players choose an independently validated style before the round.
Classic preserves the original 7-bit input; Modern adds a dedicated Special
bit (128) with a fresh edge. Neutral or forward + Special executes the equipped forward special;
back + Special executes the equipped back special. No automatic combos, simulated input
sequences or automatic selection based on an opponent. Guard, jump, crouch,
ordinary attack buttons, conflicting left/right or airborne state prohibit
the shortcut; normal chords still resolve as before. Holding Special does
not repeat. Manual motion execution stays available in either style.

An explicit provenance bit accompanies both buffered and current actions.
The provisional shortcut damage multiplier is 80%, integer rounded down,
before ordinary combo scaling. Arc drive 105 -> 84; Return kick 90 -> 72.
Manual motion retains 100% in Classic and Modern; startup, active, recovery,
stun and geometry are identical. A buffered shortcut may confirm from a
landed light via the existing limited cancel rules; no cancel on whiff or
block. Replacement, expiry, new action, interruption and reset clear the
appropriate provenance. No final competitive balance or ranked validation.

P1 Q / P2 U / pad left shoulder = Special (Modern only). F1/F4 switch
P1/P2 style with an explicit paused round reset in local lab; save an
unsaved trace first. Exit replay before changes. CLI
`--controls=modern,classic` (P1,P2) configures local and loopback initial
state. Both peers must agree on both styles and loadouts. Native
control_styles(), configure_styles(), execution_status() expose the mode
and provenance. Reset, latency changes, playback and takeover preserve
configuration. A dummy clip containing Special is rejected when looping
under Classic. Direct and simulated modes reject changing style.

Canonical v17 binds both styles and active/buffered provenance. ZFRP v6
stores style IDs at bytes 42–43 (0 Classic, 1 Modern), with fourteen
loadout IDs preceding them and two physical profile IDs followed by two appearance IDs. Invalid IDs and style-incompatible inputs are
rejected; hashes diagnose tampering rather than authenticate it. UDP
input packet version 2 accepts all raw byte values at framing level,
with per-sender style validation at endpoint preflight (including future
inputs) and peer advance/receive. Control packet layout unchanged,
rules revision 18 and initial-state checksum reject mismatched styles
and older builds. No network mode switch or secure ranked negotiation.

Research: [official control-type guide](https://game.capcom.com/manual/SF6/en/ps5/page/2/3)
and [Ikemen GO input options](https://github.com/ikemen-engine/Ikemen-GO/wiki/miscellaneous-info).
Only broad accessibility/priority concepts informed the original code;
the percentage and shortcut layout are provisional Zero Frame choices.

The seven-slot catalog is fixed and versioned, not downloadable move code.
The `specials` two-client test uses Modern Drive palm versus manual Classic Turning heel.
Research: [Ikemen GO](https://github.com/ikemen-engine/Ikemen-GO) common configuration and move-list conventions informed the original design; no external source or assets copied.


## Alternate manual commands (experimental)

The forward slot also accepts exact F, D, DF + fresh Heavy (DP motion).
The immediately preceding exact F sample arms D on the same facing, then
the ordinary inclusive 14-tick window begins on D. Holding D or DF is
allowed within the window; DF + Heavy completes the alternate. Without
the forward lead, DF + Heavy is not a special. The original quarter-circle
command remains available, including after a forward lead.

The back slot also accepts exact B or DB held for 30 consecutive session
ticks (0.5 seconds at 60 Hz), then immediate F + fresh Light. Switching
between B and DB during the hold preserves charge; all other directions
or buttons break it. Charge saturates at 30, does not transfer across a
side switch, and has no neutral grace or release buffer. A held attack,
ambiguous chord, jump, guard or airborne state cannot complete either
alternate. New actions and new stun clear history; like ordinary motion
parsing, charge and DP can be sampled during impact stop or recovery.
A completed move enters the existing strike buffer, which freezes during
impact stop. These are additional manual routes to the same equipped
strikes, not new attacks, invulnerable reversals, or projectiles.

Both control styles accept these exact paths at full damage. Modern
shortcut behavior is unchanged. For example, Drive palm deals 82 and
Turning heel 125 base damage when performed via either manual path.
The bridge alternate_command_status() exposes DP candidate, charge progress
and threshold per fighter; H shows this alongside motion stage and timing.
The temporary lab control legend lists both paths. Canonical encoding v17
includes every partial-history field (seven bytes per fighter). ZFRP v6
combat revision 17 and transport rules revision 18 reject older builds;
The replay header now has 46 bytes including two physical profile IDs; network packet lengths remain unchanged.
The manual two-client "alternates" scenario exercises DP Drive palm and
charged Turning heel in independent processes.

Research: [Ikemen GO command definitions](https://github.com/ikemen-engine/ikemen-go/wiki/Character-features)
and [DP motion glossary](https://glossary.infil.net/?t=DP+Motion).
Original implementation; no external source or content imported.
The strict input timing, charge duration and alternate routes are
provisional game-design choices, not final balance or character-specific
command mapping.


## Physical fighter profiles (experimental)

Independent versioned archetype selection, in P1/P2 order, with all fourteen
strike definitions and both control styles available to each. Original
Balanced values are unchanged. Agile trades health for mobility and a
smaller hurt volume; Power has more health, slower mobility and a larger
hurt volume. These are physical prototypes, not finished characters.

| Profile / stable ID | Max HP | Walk / air max | Jump impulse | F / B / air dash speed | Push half | Hurtbox scale |
|---|---:|---|---:|---|---:|---:|
| Balanced / 0 | 1000 | 8 / 8 | 24 | 14 / 12 / 16 | 24 | 100% |
| Agile / 1 | 900 | 10 / 10 | 26 | 16 / 14 / 18 | 22 | 90% |
| Power / 2 | 1100 | 6 / 6 | 22 | 12 / 10 / 14 | 26 | 110% |

All values integer world units or units per simulation tick as applicable.
Gravity, acceleration, dash durations, strike rectangles, damage, throw
range, wakeup roll and escape push remain unchanged. All physical hurt poses
scale about the fighter origin, with integer truncation. Actual strike
contact therefore depends on the target profile; catalog nominal reach
describes the Balanced target. Ground pushbox separation equals the sum of
both push halves (44–52 units); corrected centers are clamped at both walls.
Airborne crossing policy is unchanged. The display scales the debug body
and normalizes each health bar by that fighter's own maximum HP.

Local B/V cycle P1/P2 profiles and explicitly start a paused new round (save
the current trace first). CLI: `--profiles=agile,power`. Both peers must
provide the same absolute pair before connection. Bridge fighter_profiles(),
configure_profiles(ids), profile_name(id), profile_info(id) provide validated
selection and fixed profile data. Selection is locked after round start, in
replay, dummy recording/loop and network modes. Reset, latency changes,
loadout/style edits, saved replay, seek and takeover preserve the profile pair.
Canonical encoding v17 contains each profile ID; replay format v6/combat
revision 17 includes IDs at bytes 44–45, header 48 bytes, capped at 11,928 bytes.
Transport revision 18 binds profile IDs via initial checksum; packet formats
unchanged. Previous replays/builds are rejected. The independent two-client
"profiles" trace validates different initial life, movement, pushboxes and
real damage. No external code/assets copied; public [Ikemen GO character
constants](https://github.com/ikemen-engine/Ikemen-GO/wiki/Character-features)
were reviewed for broad design context. The numbers and tradeoffs are
provisional; no roster identity, art, ranked balancing or dynamic tuning yet.


## Original 3D arena and articulated presentation

The default presentation is an original industrial test chamber using Godot
SubViewport, a separate World3D, three directional lights, depth-aware
geometry and an orthographic combat camera. The procedural deck, panels,
rails, range markers, and two articulated armored rigs use locally authored
primitive meshes and materials; no imported assets or textures. The rigs have
pelvis, torso, head, shoulder/elbow and hip/knee pivots. Colors distinguish
players; profile scale follows the authoritative physical profile.

The camera tracks the midpoint and widens horizontally with fighter distance
and vertically with jump height. Positions map from authoritative integer
combat coordinates (X * 0.01, Y * 0.015 meters). Every sampled pose resets all
joints before applying the current phase, action age, move, velocity, stance,
facing and profile. Walking stride derives from position; jump/dash, crouch,
guard, strikes, throws, dodge, escape, stun and knockdown have provisional
visual poses. The rig is illustrative, not the collision mesh; combat boxes
remain the only authoritative collision volumes. No Godot physics bodies or
visual animation timestamps influence match state.

**Z** toggles the default 3D view and retained 2D lab without resetting the
match, including direct loopback mode; **H** shows debug volumes (camera
projection in 3D). `--view=2d` starts the original view and disables the
3D viewport's render updates. The initial 3D arena was presentation-only. The current impact markers are
canonical v17, replay v6/combat revision 17, and transport rules revision 18. Existing compatible replays reconstruct the same poses when
seeking; current poses are sampled rather than interpolated across corrections.

Headless smoke verifies viewport/camera setup, full-stage and high-jump
framing, profile scales, sample-to-pose consistency, projected coordinates,
action changes, replay seek, jump and checksum-invariant view toggles.
Graphical output and performance still need real-display/GPU validation;
the isolated Linux environment's dummy X server could not open display
sockets. No final skinned mesh, animation clips, textures, effects or arena
art polish yet. Godot compatibility renderer remains configured.

References: [Godot SubViewport](https://docs.godotengine.org/en/stable/classes/class_subviewport.html),
[Viewport](https://docs.godotengine.org/en/stable/classes/class_viewport.html),
and [Godot demonstration projects](https://github.com/godotengine/godot-demo-projects).
No external code/assets copied.


## Rollback-owned combat effects (experimental)

Four fixed impact lanes belong to the authoritative simulation snapshot:
two per-attacker strike contacts and two per-fighter throw/pulse outcomes.
Each marker stores kind, event tick, world X/Y and facing (14 canonical
bytes per lane; 56 bytes total). Strike anchors are the center of the first
intersecting authoritative hurt rectangle and strike rectangle, including
closed-edge contact; trade records both impacts even when actions are cleared.
Throw and pulse results use the pre-separation midpoint (escape whiff uses
caster center). A pending grab is replaced by its hit/break result.
Markers expire after 14 session ticks, including hitstop; they are sampled,
not emitted from client event callbacks. A new marker replaces that lane's
previous marker. As round time stops, the terminal sample remains fixed
until reset or seek; no independent wall-clock fade. No combat rule reads
the marker state. Canonical encoding v17, replay format v6/combat revision 17,
rules revision 18; current 48-byte replay header and unchanged packet layouts. Old
combat revision is intentionally rejected.

Godot `combat_fx.gd` preallocates four rings and 32 radial spark meshes
and two three-streak motion trails. Colors distinguish hit/ground-hit,
block, parry, dodge, throw pending/hit/break and escape outcomes. Motion
streaks sample current dash or active special phase without history.
The 2D view draws corresponding contact rings/rays. All transforms,
visibility and alpha derive from current authoritative sample; no free-running
particle simulations, tweens, timers or random state. Marker lifespan
counts simulation session ticks, so the ring expands/fades during impact stop
while fighter motion is frozen. No flash/camera shake or audio. **Y** toggles
the effect layer in either view, even direct mode; `--fx=off` starts disabled.
The toggle never changes a checksum.

Tests cover exact contact anchors and expiry, guard/parry/dodge/trade,
grab hit/break, escape and rollback correction removing a predicted hit,
replay seek restoring the correct effect, pool state, dash trail and checksum
invariance. Public [Godot StandardMaterial3D](https://docs.godotengine.org/en/stable/tutorials/3d/standard_material_3d.html)
documentation informed this original mesh/material implementation.
No third-party source or assets copied. Visual style is provisional;
real-display rendering and GPU performance still need validation.


## Fighter appearance palette (experimental)

Independent cosmetic-only palette selection per fighter: six armor colors
(Jade, Ember, Cobalt, Violet, Gold, Ivory), four shell colors (Graphite,
Titanium, Obsidian, Oxide), four visor colors (match armor, Ice, Amber, Lilac).
Stable validated IDs 0–95 encode `armor + 6*shell + 24*visor`, with default
P1 and P2 IDs 0 and 1 retaining the original colors. 96 combinations per
fighter. All profiles, move choices and control styles remain available.
No arbitrary file paths, material/shader source or untrusted assets enter
a match. Cosmetics do not affect any collision volume, movement, damage,
health or rule; player HUD/FX identity colors remain unchanged so even
identical armor selections can be distinguished by P1/P2 labels.

The local lab **C** cycles the selected color channel; **X/M** cycle that
channel on P1/P2, explicitly starting a paused new round (save the current
trace first). The current channel and both colors are displayed in the top
legend. CLI e.g. `--appearance=95,24` selects absolute P1/P2 IDs before
the match in either view. Each rig caches its own material resources;
armor/shell albedo and visor albedo/emission update when the selected ID
changes, without recreating meshes. The 2D view also shows the selected
armor, shell and visor colors.

Validated native APIs fighter_appearances(), configure_appearances(ids),
next_appearance(id,channel), appearance_colors(id), appearance_name(id,channel)
expose the catalog. Configuration is locked after advancement, during
replay/dummy and network modes. Reset, latency changes, loadout/profile/style
configuration, replay save/seek/takeover and checksum-bound loopback
handshake preserve the pair. Canonical encoding v17 adds one appearance ID
per fighter. ZFRP v6/combat revision 17 adds IDs at offsets 46–47 (48-byte
header, max 11,928 bytes); rules revision 18 binds appearance via initial
checksum, unchanged wire layout. Old replay/build versions rejected.
The actual two-client "appearance" trace configures asymmetric colors and
profiles before starting both clients. Public [Godot Material](https://docs.godotengine.org/en/stable/classes/class_material.html)
and StandardMaterial3D documentation informed the original palette mapping;
no external assets or code copied. Skin, hair, clothing meshes and final
character models are not yet available; actual graphical rendering and
GPU performance remain unverified in the headless environment.

## Local best-of-three / best-of-five matches

The training lab remains the default. Start a first-to-two or first-to-three
local match by pressing **P** or **O**, respectively (explicitly resets the
current round and discards an unsaved trace). Alternatively, launch with
`godot --path prototype/client -- --set=3` or `--set=5`. Profile, controls,
loadout and appearance CLI options can be combined with either set length.
They are locked until the set is exited; latency and replay/training modes
cannot be entered during a set.

- A KO wins the round; simultaneous zero HP is a draw.
- A timeout compares *exact remaining-health fractions* using integer cross
  multiplication, rather than raw HP (profiles have different starting HP).
- A drawn round awards neither player a win. The first player to two/three
  wins takes the match, so draws can extend the number of rounds played.
- The terminal round is frozen and scored once. Enter advances to a fresh
  round with the same fighter configuration, except after the match is won.
- R resets the whole set; either P or O exits to training and resets the
  current round. F5 saves the current individual round to the existing replay
  slot; save before advancing, since the current recording is replaced.

The match scoreboard is local session state outside the deterministic
single-round replay/network format. Round outcomes derive from the combat
snapshot. Existing replay format/revisions and wire checksums are unchanged;
replaying a round does not reconstruct the full set scoreboard. Networked
multi-round synchronization, round intro/outro timing, rematch negotiation
and persistent match history are not implemented yet.


### Windows cross-build candidate (Linux host)

The first portable candidate was compiled with the official Rust 1.97.1
`x86_64-pc-windows-gnullvm` standard library and LLVM-MinGW 20261215 MSVCRT.
With these tools in PATH and existing vendored Cargo dependencies configured:

```sh
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang \
  cargo build --locked --release --target x86_64-pc-windows-gnullvm \
  --manifest-path prototype/bridge/Cargo.toml
```

The resulting PE32+ DLL exports `gdext_rust_init` and imports `libunwind.dll`.
Place the DLL under client/bin and the matching x64 LLVM-MinGW libunwind.dll
next to the official Windows Godot executable. Run Godot with
`--headless --path client --import`, then `--path client`. Bundle the downloaded
CC0 asset, OGG files, and license notices before distributing. Windows runtime
testing remains pending; the Linux equivalent package passed import and training smoke.
