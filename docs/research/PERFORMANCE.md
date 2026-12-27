# Rendering and latency research
Sources reviewed 2026-12-27:
https://docs.godotengine.org/en/4.6/tutorials/performance/pipeline_compilations.html
https://docs.godotengine.org/en/stable/tutorials/physics/interpolation/physics_interpolation_introduction.html
Godot 4.4+ modern renderers mitigate pipeline stutter through ubershaders and precompilation. Compatibility renderer requires different warmup. Instantiate representative effects and materials before combat, monitor compilation counters, test cold and warm caches. Canvas elements can still incur first-draw compilation.
Interpolation smooths motion but may add latency; compare direct fighter rendering and custom visual smoothing. Never interpolate authoritative hitboxes or input timing.
Candidate benchmark: 60 Hz simulation independent of 60/120/144/240 Hz rendering; 16.67 ms simulation interval, not a measured input latency. Measure p50/p95/p99 frame times, rollback burst cost, first-use shader stalls, CPU/GPU memory and input-to-display latency. Test modern and compatibility renderers on actual hardware. DLSS/FSR/XeSS/Reflex/DirectStorage not validated; defer integrations until baseline profiling.
