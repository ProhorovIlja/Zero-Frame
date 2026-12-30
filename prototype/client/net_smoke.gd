extends SceneTree
# Manual, bounded, independent Godot client process against a second process.
const TARGET := 180
const CHECK_TARGET := 176
var bridge: Object
var reference: Object
var linger := 0
var custom_mode := false
var late_mode := false
var command_mode := false
var modern_mode := false
var special_mode := false
var alternate_mode := false
var profile_mode := false
var appearance_mode := false

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 4 and (args.size() != 5 or args[4] not in ["custom","late","commands","modern","specials","alternates","profiles","appearance"]):
		push_error("Expected local_port remote_port session player")
		quit(2)
		return
	bridge = ClassDB.instantiate("CombatBridge")
	reference = ClassDB.instantiate("CombatBridge")
	command_mode = args.size() == 5 and args[4] == "commands"
	special_mode = args.size() == 5 and args[4] == "specials"
	alternate_mode = args.size() == 5 and args[4] == "alternates"
	appearance_mode = args.size() == 5 and args[4] == "appearance"
	profile_mode = args.size() == 5 and (args[4] == "profiles" or appearance_mode)
	if appearance_mode:
		var looks := PackedInt32Array([95,24])
		if not bridge.configure_appearances(looks) or not reference.configure_appearances(looks):
			push_error("Appearance setup failed")
			quit(23)
			return
	if profile_mode:
		var profiles := PackedInt32Array([1,2])
		if not bridge.configure_profiles(profiles) or not reference.configure_profiles(profiles):
			push_error("Physical profile setup failed")
			quit(21)
			return
	modern_mode = args.size() == 5 and (args[4] == "modern" or special_mode)
	if modern_mode:
		var styles := PackedInt32Array([1,0])
		if not bridge.configure_styles(styles) or not reference.configure_styles(styles):
			push_error("Modern styles setup failed")
			quit(15)
			return
	if special_mode or alternate_mode:
		var variant_ids := PackedInt32Array([0,2,4,6,8,12,11,0,2,4,6,8,10,13])
		if not bridge.configure_loadouts(variant_ids) or not reference.configure_loadouts(variant_ids):
			push_error("Special variant config failed")
			quit(17)
			return
	custom_mode = args.size() == 5 and not command_mode and not modern_mode and not alternate_mode and not profile_mode
	late_mode = custom_mode and args[4] == "late"
	if custom_mode:
		var ids := PackedInt32Array([1,2,4,6,8,10,11,0,3,5,7,9,10,11])
		if not bridge.configure_loadouts(ids) or not reference.configure_loadouts(ids):
			push_error("Custom loadout setup failed")
			quit(11)
			return
	if not bridge.start_loopback(int(args[0]),int(args[1]),int(args[2]),int(args[3])):
		push_error("Loopback bind failed")
		quit(3)
		return
	for i in range(TARGET):
		var bits := input_pair(i)
		reference.step(bits[0],bits[1])
		if profile_mode:
			if appearance_mode and reference.fighter_appearances() != PackedInt32Array([95,24]):
				push_error("Profile setup changed appearance")
				quit(24)
				return
			if (i == 0 and (reference.snapshot()[2] != -90 or reference.snapshot()[7] != 94 or reference.snapshot()[4] != 900 or reference.snapshot()[9] != 1100)) or (i == 11 and reference.snapshot()[7]-reference.snapshot()[2] != 48) or (i == 15 and reference.snapshot()[9] != 1020) or (i == 63 and reference.snapshot()[4] != 820):
				push_error("Profile trace failed to verify movement, pushboxes and damage")
				quit(22)
				return
			continue
		if alternate_mode:
			if (i == 12 and reference.alternate_command_status()[0] != 1) or (i == 13 and reference.active_move_id(0) != 12) or (i == 19 and reference.snapshot()[9] != 918) or (i == 89 and reference.alternate_command_status()[4] != 30) or (i == 90 and reference.active_move_id(1) != 13) or (i == 100 and reference.snapshot()[4] != 875):
				push_error("Alternate reference failed to execute DP and charge")
				quit(19)
				return
			continue
		if special_mode:
			if (i == 12 and (reference.active_move_id(0) != 12 or reference.execution_status()[0] != 1)) or (i == 18 and reference.snapshot()[9] != 935) or (i == 62 and (reference.active_move_id(1) != 13 or reference.execution_status()[2] != 0)) or (i == 72 and reference.snapshot()[4] != 875):
				push_error("Special variant reference did not verify both selected commands")
				quit(18)
				return
			continue
		if modern_mode:
			if (i == 12 and (reference.active_move_id(0) != 10 or reference.execution_status()[0] != 1)) or (i == 20 and reference.snapshot()[9] != 916) or (i == 62 and (reference.active_move_id(1) != 11 or reference.execution_status()[2] != 0)) or (i == 69 and reference.snapshot()[4] != 910):
				push_error("Modern reference did not verify shortcut vs manual damage")
				quit(16)
				return
			continue
		if command_mode:
			if (i == 14 and reference.active_move_id(0) != 10) or (i == 22 and (reference.snapshot()[9] != 895 or reference.strike_window()[2] != 9)) or (i == 62 and reference.active_move_id(1) != 11) or (i == 69 and (reference.snapshot()[4] != 910 or reference.strike_window()[5] != 8)):
				push_error("Command reference did not execute both motion strikes")
				quit(14)
				return
			continue
		if late_mode:
			if (i == 10 and (reference.snapshot()[9] != 1000 or reference.strike_window()[2] != 0)) or (i == 11 and (reference.snapshot()[9] != 925 or reference.strike_window()[2] != 6 or reference.impact_data()[0] != 1 or reference.impact_data()[1] != 0)) or (i == 15 and (reference.snapshot()[9] != 925 or reference.strike_window()[2] != 6)):
				push_error("Late reference did not exercise delayed contact and spent active frame")
				quit(13)
				return
			continue
		if custom_mode:
			if (i == 16 and (reference.snapshot()[9] != 925 or reference.active_move_id(0) != 1)) or (i == 26 and reference.snapshot()[9] != 806) or (i == 65 and (reference.snapshot()[4] != 890 or reference.active_move_id(1) != 3)):
				push_error("Custom reference did not exercise both selected strikes")
				quit(12)
				return
			continue
		if (i == 15 and (reference.input_buffer_status()[0] != 3 or reference.impact_data()[0] != 1 or reference.impact_data()[1] != 0)) or (i == 16 and reference.input_buffer_status()[1] != 2) or (i == 25 and reference.snapshot()[9] != 801):
			push_error("Reference trace did not exercise hitstop and buffered combo")
			quit(7)
			return
		if (i == 52 and reference.movement_data()[1] != 2) or (i == 65 and reference.movement_data()[1] != 3):
			push_error("Reference trace did not exercise ground and air dash")
			quit(8)
			return
		if (i == 117 and (reference.snapshot()[9] != 711 or reference.frame_data()[3] != 8)) or (i == 136 and (reference.snapshot()[9] != 666 or reference.ground_status()[3] != 1)) or (i == 139 and reference.ground_status()[4] != 1):
			push_error("Reference trace did not exercise ground-game sequence")
			quit(9)
			return
		if (i == 168 and (reference.snapshot()[9] != 467 or reference.escape_status()[4] != 1)) or (i == 169 and reference.escape_status()[5] != 1) or (i == 177 and (reference.frame_data()[14] != 12 or reference.escape_status()[3] != 0)):
			push_error("Reference trace did not exercise combo escape")
			quit(10)
			return
	physics_frame.connect(tick)

func input_pair(frame: int) -> Array[int]:
	if profile_mode:
		if frame < 12: return [2,1]
		if frame == 12: return [4,0]
		if frame == 60: return [0,4]
		if frame < 100: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if alternate_mode:
		if frame < 12: return [2,1]
		if frame == 12: return [64,0]
		if frame == 13: return [98,0]
		if frame >= 60 and frame < 90: return [0,66]
		if frame == 90: return [0,5]
		if frame < 120: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if modern_mode:
		if frame < 12: return [2,1]
		if frame == 12: return [128,0]
		if frame == 60: return [0,64]
		if frame == 61: return [0,66]
		if frame == 62: return [0,6]
		if frame < 100: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if command_mode:
		if frame < 12: return [2,1]
		if frame == 12: return [64,0]
		if frame == 13: return [66,0]
		if frame == 14: return [34,0]
		if frame == 60: return [0,64]
		if frame == 61: return [0,66]
		if frame == 62: return [0,6]
		if frame < 100: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if late_mode:
		if frame < 6: return [0,1]
		if frame == 6: return [4,0]
		if frame == 11: return [0,1]
		if frame == 17: return [32,0]
		if frame < 60: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if custom_mode:
		if frame < 12: return [2,1]
		if frame == 12: return [4,0]
		if frame == 17: return [32,0]
		if frame == 60: return [0,32]
		if frame < 90: return [0,0]
		return [4 if frame % 17 == 0 else 2, 68 if frame % 23 == 0 else 1]
	if frame < 12: return [2,1]
	if frame == 12: return [4,0]
	if frame == 16: return [32,0]
	if frame < 50: return [0,0]
	if frame == 50 or frame == 52: return [1,0]
	if frame == 62: return [8,0]
	if frame == 63 or frame == 65: return [2,0]
	if frame < 85: return [0,0]
	if frame < 110: return [2,1]
	if frame < 146: return [96 if frame == 110 else (36 if frame == 133 else 0),10 if frame == 139 else 0]
	if frame < 155: return [2,1]
	if frame < 185: return [4 if frame == 155 else (32 if frame == 159 else 0),24 if frame == 169 else 0]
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
