extends SceneTree

func check(condition: bool, message: String) -> bool:
	if not condition: push_error(message)
	return condition

func _initialize() -> void:
	if not check(ClassDB.class_exists("CombatBridge"), "native class missing"):
		quit(1)
		return
	var c: Object = ClassDB.instantiate("CombatBridge")
	var s: PackedInt32Array = c.snapshot()
	var ok := check(s.size() == 12 and s[0] == 0, "initial snapshot")
	for i in range(12): c.step(2,1)
	ok = check(c.snapshot()[7] - c.snapshot()[2] == 48, "grounded pushboxes") and ok
	c.step(4,16)
	for i in range(3): c.step(0,16)
	s = c.snapshot()
	ok = check(s[0] == 16 and s[9] == 1000 and s[5] == 4, "native guard mismatch") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(4,0)
	for i in range(3): c.step(0,0)
	ok = check(c.snapshot()[9] == 920, "unguarded hit mismatch") and ok
	c.reset()
	c.step(8,0)
	ok = check(c.snapshot()[3] > 0, "jump mismatch") and ok
	c.reset()
	ok = check(c.snapshot()[0] == 0 and c.snapshot()[9] == 1000, "reset mismatch") and ok
	# Compare the full native state, not just displayed coordinates.
	var local: Object = ClassDB.instantiate("CombatBridge")
	c.set_latency_lab(true)
	for i in range(600):
		var a := 4 if i % 19 == 0 else (8 if i % 21 == 0 else 2)
		var b := 4 if i % 17 == 0 else (16 if i % 5 == 0 else 1)
		ok = check(local.step(a,b) and c.step(a,b), "latency step") and ok
	ok = check(c.flush_latency_lab(), "latency drain") and ok
	var stats: PackedInt64Array = c.rollback_stats()
	ok = check(c.checksum() == local.checksum() and stats[1] == 600 and stats[2] == 600 and stats[3] > 0 and stats[5] == 0, "rollback convergence") and ok
	print("ROLLBACK_LAB frame=%d corrections=%d replayed=%d pending=%d" % [stats[1],stats[3],stats[4],stats[5]])
	c.reset()
	ok = check(c.rollback_stats()[0] == 1 and c.rollback_stats()[1] == 0, "latency reset") and ok
	c.set_latency_lab(false)
	ok = check(not c.step(-1,0) and c.rollback_stats()[1] == 0, "invalid input rejection") and ok
	# Load the actual scene and drive the native simulation via its physics callback.
	var scene: Node = load("res://lab.tscn").instantiate()
	root.add_child.call_deferred(scene)
	await process_frame
	await physics_frame
	await physics_frame
	ok = check(scene.snapshot[0] > 0, "client physics did not advance native state") and ok
	scene.queue_free()
	if ok: print("NATIVE_BRIDGE_SMOKE=PASS")
	quit(0 if ok else 1)
