# Pre-development review — 2026-12-30

Status: research and proposals only. Gameplay implementation remains paused. DECISIONS.md is the historical owner-approved baseline; this document does not silently replace it.

## Owner direction and decision conflicts
The owner requested identical physical dimensions for created fighters, with sex and appearance customizable. Proposed implementation: a shared combat skeleton and authoritative collision geometry independent of cosmetic meshes, with no cosmetic effect on health, reach, timing or movement. This supersedes the physical-customization premise of DEC-05/49 in direction, but exact implementation needs approval. DEC-02/03/04/10/18 require review: fixed authored styles and immediate competitive access are proposals, not yet approved replacements for free movesets and unlocks. Preserve experimental loadouts in the lab until a migration decision. DEC-01 Modern damage penalty remains provisional; test reaction advantage separately.

## Product and design candidate
2.5D hand-to-hand fighter, 60 Hz authoritative simulation, 99-second rounds, ranked FT2, casual rematches. Cosmetic creator separated from combat style. Start with three contrasting authored styles (balanced, pressure, counter/control); expand only after playtests. No style is approved by this document. Keep distinct strengths, punishable weaknesses, grounded and aerial neutral, readable attacks, throws, standing/low defense, movement and meaningful counterplay. Compare scaling, juggle budget, repetition detection and risky combo escape separately. Avoid automatic low-health damage buffs, mandatory grind, pay-to-win and excessive cinematic downtime. Resource count, costs, cancel rules, wakeup, corner escape, air guard and exact inputs remain experimental.

## Evidence and limits
- https://blog.playstation.com/2011/10/27/skullgirls-dev-diary-skullgirls-perfected-pugilism/ — developer describes loop detection and defensive escape; motivates a bounded combo experiment.
- https://www.ultra-combo.com/how-to-play/ and https://ki.infil.net/ — combo breakers and optional input assistance; compare interaction and accessibility without copying rules.
- https://www.reddit.com/r/Fighters/comments/1t98i0n — anecdotal difficulty with pressure, anti-air and fundamentals; motivates contextual training.
- https://www.reddit.com/r/2XKO/comments/1nj733g — anecdotal newcomer overload; motivates progressive optional lessons.
- https://www.reddit.com/r/AvatarFighters/comments/1up850s — anecdotal defense and matchmaking discussion; not a representative survey.
- https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md and https://docs.rs/ggrs/latest/ggrs/index.html — deterministic state, save/load/advance and separation of presentation; compare with existing transport before adopting dependencies.
- https://docs.godotengine.org/en/stable/tutorials/performance/pipeline_compilations.html — renderer-specific precompilation limitations and first-use hitch testing.
No copied source/assets. Community evidence is qualitative, not a population estimate. Earlier conversation research is not independently revalidated here.

## Technical and validation contract (proposed)
Keep Rust authoritative and Godot presentation-only. Version combat rules, replay and wire schemas together when compatibility changes. Separate cosmetic IDs from gameplay identity while preserving replay presentation. Confirm terminal network outcomes before scoring; authenticate transport and verify ranked results before public play. No rating changes on unverified results. Compare existing transport with GGRS before replacement. Use manual foreground tests only.
- Geometry: exhaustive cosmetic equivalence for identical input traces, mirrored facing, collision and animation timing.
- Combat: test each attack's startup/active/recovery, block/hit advantage, punish windows, corner/air interactions, cancel graph, bounded combos, simultaneous hits and KO. Search for loops with bounded deterministic exploration; absence of found loops is not a proof.
- Balance: record matchup and skill-stratified wins with sample sizes and uncertainty; damage per opening, time without control, attack usage, defense success, rematches. No automatic balance changes. Compare Classic/Modern reaction and execution outcomes.
- Network: identical confirmed state across peers; loss, jitter, duplication, reordering, disconnect, predicted KO correction, round transitions and rematch; Windows/Linux cross-platform verification. Test actual WAN before claiming readiness.
- Performance: 60 Hz simulation deadline 16.67 ms; measure simulation, rollback catch-up, frame-time percentiles, input-to-display latency and first-use shader hitches on real hardware. Numeric acceptance budgets beyond the simulation deadline are pending hardware baselines. Optional upscalers/Reflex/DirectStorage only after measured need; no frame generation by default for competitive play.
- Presentation: readable silhouettes, consistent pose/contact timing, distinct sound cues, adjustable effects, scalable UI, remapping, controller navigation and accessibility. Verify on real display and controllers.
- AI: delayed observable state, no private input reading; seeded reproducible behavior, distinct ghost model with consent/delete controls.
- Product: local versus and training first; replay takeover, private matches, then matchmaking/ranked; avoid queue fragmentation. Optional academy, arcade/survival and cosmetic progression after core quality. Server authority, privacy, reports, appeals and abuse controls before public ranked.
- Assets: verify exact package license, provenance, attribution, redistribution rights and rig compatibility before import. Free licensed assets only; no generated images or paid assets.

## Ordered readiness gates
A. Owner resolves fixed styles vs free loadouts, unlocks vs immediate access, and exact scope of shared geometry. Record approved revisions without deleting historical decisions.
B. Preserve current prototype baseline; inventory compatibility changes and design three style candidates with frame-data sheets and explicit counterplay.
C. Implement minimal geometry/style migration only after A; run existing and new deterministic tests.
D. Local human playtests and measured balance experiments; revise one subsystem at a time.
E. Real Windows/controller/rendering tests, then private WAN and confirmed multi-round networking.
F. Training, accessibility, AI, content and public service work gated by prior evidence.
Open blockers: no representative community survey, no real human balance dataset, no verified Windows/physical controller/GPU/WAN baseline, no final asset packages, no final resource or combo parameters. Research cannot settle these without experiments.
