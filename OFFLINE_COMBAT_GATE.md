# Offline combat feel — owner acceptance gate
2026-12-30. Owner direction: first deliver an offline playable combat/training build for personal evaluation. If combat is not enjoyable, other features do not justify further development. This gate takes priority over the ordering in PREDEVELOPMENT_REVIEW.md. This is a preparation document, not a claim that a build exists.

## Evidence
- https://fornace.medium.com/dan-fornaces-10-tips-for-making-a-fighting-game-e2c982da2396 — Rivals creator advocates fun before balance.
- https://supercombo.gg/2026/03/26/indie-fighting-prototypes-rush/ — developer prioritizes movement feel and motion curves.
- https://80.lv/articles/creating-a-sequel-to-indie-fighting-rivals-of-aether-in-unreal-engine — frame advance, pose/timing/FX alignment and iterative playtesting.
- https://www.reddit.com/r/Fighters/comments/1d8qwvq — anecdotal game-feel discussion highlights weight, sound and animation.
- https://www.reddit.com/r/Fighters/comments/16wt776 — diverse movement preferences; no universal winner.
- https://www.reddit.com/r/Fighters/comments/1w3h49x — concern about universal conversions reducing neutral variety.
- https://www.reddit.com/r/Fighters/comments/1nl59xw/ — practice and discovering combos can be enjoyable.
These sources motivate experiments, not final balance numbers or representative popularity claims.

## Scope of first playable candidate (proposal)
One arena, one coherent mirrored reference moveset, shared combat geometry; retain experimental variants in developer lab, not mandatory player-facing choices. Existing Rust/Godot core is the starting point. Offline without accounts, network, external service or asset downloads at runtime. Windows x64 portable build with native extension, keyboard and controller, clear launch instructions, controls screen, reset and quit. No final art requirement; readable poses and meaningful audio/visual feedback are required to judge feel. Use only verified free assets or original procedural presentation.
Training: idle/guard/attack dummy, recording/playback, reset positions, optional health refill and unlimited timer, hitbox/input/frame display toggles, frame step. Active local sparring partner with observable-state reactions, no input reading; local versus if practical. Existing features must be inventoried before implementation. No need for final ghost AI.
Combat: walk, stop, reverse, dash, jump and air movement; light/heavy/low, anti-air, throw, special, grounded and aerial routes, guard/parry/dodge, punish and recovery. Verify what existing moves actually support before promising routes. Tune input buffer, acceleration, recovery, hitstop, knockback, camera, pose timing and sound together. Compare a small number of parameter variants one at a time; no arbitrary final values.
Defer network expansion, ranked, servers, monetization, progression, editor, roster expansion, story, social features, advanced graphics integrations and final asset production until owner accepts combat. Preserve existing code rather than deleting working systems.

## Manual playtest protocol
1. Move without attacking for 2–3 minutes: starts/stops, reversals, jump arcs, dashes, landing, responsiveness.
2. Attack idle dummy: light/heavy/low, special, throw, spacing, contact and whiff, sound and impact.
3. Discover short combos, air routes and cancels; test deliberate and mistimed inputs.
4. Switch dummy to guard/recorded attacks: punish, block, parry, dodge, escape, corner and wakeup.
5. Spar against active opponent for several rounds; check whether neutral, attack and defense remain enjoyable.
6. Repeat with controller and keyboard. Record build ID, device, display refresh, observed bugs and subjective feedback.
Suggested feedback per category: 1–5 movement, responsiveness, impact, combo freedom, defense, readability, desire to keep playing; note specific actions that feel wrong. No numeric score overrides owner judgment.
Owner verdict: accept / revise / reject. If revise or reject, identify causes and iterate only combat; do not expand product scope. A pass requires explicit owner acceptance, not automated tests alone.

## Technical delivery gates
Existing baseline 172 Rust tests in each debug/release, headless Godot and loopback verified historically. Not evidence of enjoyable combat. Before candidate delivery: run deterministic regression and training tests, verify offline launch and clean exit, package correct Windows native library, test real Windows and controller where available, measure simulation and frame pacing, identify unverified items. If Windows cannot be tested in development environment, label candidate unverified and provide manual test instructions. No claim of tested rendered pixels or hardware latency without measurement.
No scheduled tasks, background work, CI changes or Codex escalation. This preparation changes documentation only.
