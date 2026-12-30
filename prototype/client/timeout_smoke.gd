extends SceneTree
# One client with a silent remote socket. No other tasks or listeners.
var bridge: Object

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 2:
		quit(2)
		return
	bridge = ClassDB.instantiate("CombatBridge")
	if not bridge.start_loopback(int(args[0]),int(args[1]),11021,0):
		quit(3)
		return
	physics_frame.connect(tick)

func tick() -> void:
	if bridge.step(0,0): return
	var net: PackedInt64Array = bridge.net_stats()
	if net[9] != 1 or bridge.rollback_stats()[1] != 0 or bridge.net_poll():
		push_error("Expected sticky timeout without match advancement")
		quit(4)
		return
	print("GODOT_TIMEOUT=PASS")
	quit(0)
