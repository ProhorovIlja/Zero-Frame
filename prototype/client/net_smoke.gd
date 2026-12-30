extends SceneTree
# Manual, bounded, independent Godot client process against a second process.
const TARGET := 180
const CHECK_TARGET := 176
var bridge: Object
var reference: Object
var linger := 0

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 4:
		push_error("Expected local_port remote_port session player")
		quit(2)
		return
	bridge = ClassDB.instantiate("CombatBridge")
	reference = ClassDB.instantiate("CombatBridge")
	if not bridge.start_loopback(int(args[0]),int(args[1]),int(args[2]),int(args[3])):
		push_error("Loopback bind failed")
		quit(3)
		return
	for i in range(TARGET):
		var bits := input_pair(i)
		reference.step(bits[0],bits[1])
	physics_frame.connect(tick)

func input_pair(frame: int) -> Array[int]:
	return [48 if frame % 41 == 0 else (68 if frame % 19 == 0 else 2), 24 if frame % 29 == 0 else (20 if frame % 37 == 0 else (80 if frame % 7 == 0 else 1))]

func tick() -> void:
	var stats: PackedInt64Array = bridge.rollback_stats()
	if stats[1] < TARGET:
		var bits := input_pair(int(stats[1]))
		if not bridge.step(bits[0],bits[1]):
			quit(4)
			return
	elif not bridge.net_poll():
		quit(5)
		return
	stats = bridge.rollback_stats()
	var net: PackedInt64Array = bridge.net_stats()
	if stats[1] == TARGET and stats[2] == TARGET and net[2] == TARGET and net[3] == 0 and net[5] == CHECK_TARGET and net[6] == CHECK_TARGET:
		if bridge.checksum() != reference.checksum():
			push_error("Authoritative checksum mismatch")
			quit(6)
			return
		linger += 1
		# Keep acknowledging briefly to allow the other process to drain.
		if linger == 20:
			print("NET_CLIENT_PASS player=%d frames=%d checksum=%s corrections=%d rejected=%d checked=%d peer_checked=%d" % [net[1],stats[1],bridge.checksum(),stats[3],net[4],net[5],net[6]])
			quit(0)
