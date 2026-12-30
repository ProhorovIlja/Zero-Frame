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
	var profiles: Object = ClassDB.instantiate("CombatBridge")
	ok = check(not profiles.configure_profiles(PackedInt32Array([3,0])) and profiles.configure_profiles(PackedInt32Array([1,2])),"validated profile pair") and ok
	ok = check(profiles.snapshot()[4] == 900 and profiles.snapshot()[9] == 1100 and profiles.profile_info(1)[1] == 10,"profile health and speed metadata") and ok
	profiles.step(2,1)
	ok = check(profiles.snapshot()[2] == -90 and profiles.snapshot()[7] == 94 and not profiles.configure_profiles(PackedInt32Array([0,0])),"profile movement and lock") and ok
	var profiles_restore: Object = ClassDB.instantiate("CombatBridge")
	ok = check(profiles_restore.load_replay(profiles.replay_bytes()) and profiles_restore.seek_replay(1) and profiles_restore.checksum() == profiles.checksum(),"profile replay") and ok
	profiles.set_latency_lab(true)
	ok = check(profiles.fighter_profiles() == PackedInt32Array([1,2]) and profiles.snapshot()[4] == 900,"profile latency reset") and ok
	profiles.set_latency_lab(false)
	ok = check(profiles.fighter_profiles() == PackedInt32Array([1,2]) and profiles.snapshot()[9] == 1100,"profile local reset") and ok
	if ok: print("FIGHTER_PROFILE_SMOKE=PASS")
	# Local best-of-three: real combat and timer, configuration locks, reset.
	var match_core: Object = ClassDB.instantiate("CombatBridge")
	ok = check(match_core.configure_profiles(PackedInt32Array([1,2])) and match_core.configure_appearances(PackedInt32Array([95,24])), "set config") and ok
	ok = check(not match_core.start_set(4) and match_core.start_set(3) and not match_core.advance_set_round(),"set start validation") and ok
	ok = check(not match_core.configure_profiles(PackedInt32Array([0,0])) and not match_core.toggle_dummy_record() and not match_core.replay_current() and not match_core.start_loopback(30001,30002,1,0),"set modes locked") and ok
	match_core.set_latency_lab(true)
	for i in range(5940): match_core.step(0,0)
	ok = check(match_core.round_outcome() == 3 and match_core.set_status() == PackedInt64Array([1,3,1,0,0,1,3,0,1]),"asymmetric full health timeout draw") and ok
	var ended: String = match_core.checksum()
	match_core.step(0,0)
	ok = check(match_core.checksum() == ended and match_core.advance_set_round() and match_core.snapshot()[0] == 0 and match_core.fighter_appearances() == PackedInt32Array([95,24]),"draw score once and preserve config") and ok
	for round_index in range(2):
		for i in range(12): match_core.step(2,1)
		match_core.step(4,0)
		for i in range(5939):
			match_core.step(0,0)
		ok = check(match_core.round_outcome() == 1 and match_core.set_status()[3] == round_index+1 and match_core.replay_bytes().size() > 0,"scored timeout win and individual replay") and ok
		if round_index == 0: ok = check(match_core.advance_set_round(),"advance to third round") and ok
	ok = check(match_core.set_status() == PackedInt64Array([1,3,3,2,0,1,1,1,0]) and not match_core.advance_set_round(),"match winner and no extra round") and ok
	match_core.reset()
	ok = check(match_core.set_status() == PackedInt64Array([1,3,1,0,0,0,0,0,0]) and match_core.stop_set() and match_core.set_status()[0] == 0,"explicit set reset and exit") and ok
	match_core.step(0,0)
	ok = check(not match_core.start_set(5),"set cannot start after round advance") and ok
	var ko_set: Object = ClassDB.instantiate("CombatBridge")
	ok = check(ko_set.start_set(5),"best-five KO set") and ok
	for i in range(12): ko_set.step(2,1)
	for i in range(1800):
		ko_set.step(6 if i % 24 == 0 else 2,0)
		if ko_set.round_outcome() != 0: break
	ok = check(ko_set.snapshot()[9] == 0 and ko_set.snapshot()[1] > 0 and ko_set.set_status()[3] == 1,"actual KO scores exactly one win") and ok
	var ko_replay: Object = ClassDB.instantiate("CombatBridge")
	ok = check(ko_replay.load_replay(ko_set.replay_bytes()) and ko_replay.seek_replay(ko_set.snapshot()[0]) and ko_replay.checksum() == ko_set.checksum(),"individual KO replay reproduces terminal checksum") and ok
	if ok: print("MATCH_SET_SMOKE=PASS")
	# Authoritative hit/hurt geometry, including pose and mirror transform.
	var geom: Object = ClassDB.instantiate("CombatBridge")
	var boxes: PackedInt32Array = geom.collision_boxes()
	ok = check(boxes.size() == 36 and boxes.slice(0,6) == PackedInt32Array([0,0,-116,0,-84,20]),"initial standing volumes") and ok
	geom.step(64,0)
	ok = check(geom.crouch_status() == PackedInt32Array([1,0]) and geom.collision_boxes().size() == 30,"crouched pose volume count") and ok
	geom.reset()
	for i in range(12): geom.step(2,1)
	geom.step(4,0)
	ok = check(geom.collision_boxes().size() == 36,"no startup strike volume") and ok
	for i in range(3): geom.step(0,0)
	boxes = geom.collision_boxes()
	var ax: int = geom.snapshot()[2]
	ok = check(boxes.size() == 42 and boxes.slice(18,24) == PackedInt32Array([0,2,ax,38,ax+100,68]),"active strike world rectangle") and ok
	geom.step(0,64)
	ok = check(geom.collision_boxes() == boxes,"hitstop freezes displayed volumes") and ok
	geom.reset()
	for i in range(12): geom.step(2,1)
	geom.step(0,4)
	for i in range(3): geom.step(0,0)
	boxes = geom.collision_boxes()
	var bx: int = geom.snapshot()[7]
	ok = check(boxes.size() == 42 and boxes.slice(36,42) == PackedInt32Array([1,2,bx-100,38,bx,68]),"mirrored P2 active rectangle") and ok
	if ok: print("COLLISION_GEOMETRY_SMOKE=PASS")
	# Long straight misses on first active tick, hits on second after P2 walks in.
	var late: Object = ClassDB.instantiate("CombatBridge")
	ok = check(late.configure_loadouts(PackedInt32Array([1,2,4,6,8,10,11,0,2,4,6,8,10,11])),"late strike loadout") and ok
	for i in range(6): late.step(0,1)
	late.step(4,0)
	for i in range(4): late.step(0,0)
	boxes = late.collision_boxes()
	ok = check(late.strike_window() == PackedInt32Array([5,7,0,0,0,0]) and late.snapshot()[9] == 1000 and boxes[19] == 1,"first active tick whiffs but still live") and ok
	late.step(0,1)
	boxes = late.collision_boxes()
	ok = check(late.strike_window()[2] == 6 and late.snapshot()[9] == 925 and boxes[19] == 2,"second active tick hits and consumes") and ok
	for i in range(3): late.step(0,0)
	late.step(0,0)
	ok = check(late.frame_data()[1] == 2 and late.strike_window()[2] == 6 and late.snapshot()[9] == 925 and late.input_buffer_status()[0] == 0,"third active tick spent no duplicate hit") and ok
	late.step(0,0)
	ok = check(late.frame_data()[1] == 3 and late.collision_boxes().size() == 36,"recovery removes strike volume") and ok
	late.step(32,0)
	ok = check(late.active_move_id(0) == 2 and late.strike_window()[2] == 0,"late-hit cancel uses contact age") and ok
	if ok: print("MULTI_ACTIVE_SMOKE=PASS")
	var cmd: Object = ClassDB.instantiate("CombatBridge")
	for i in range(12): cmd.step(2,1)
	cmd.step(64,0)
	ok = check(cmd.command_status().slice(0,3) == PackedInt32Array([1,14,1]),"motion down stage") and ok
	cmd.step(66,0)
	ok = check(cmd.command_status()[0] == 2,"motion diagonal stage") and ok
	cmd.step(34,0)
	ok = check(cmd.active_move_id(0) == 10 and cmd.strike_name(10) == "Arc drive" and cmd.command_status()[0] == 0,"forward motion strike") and ok
	for i in range(8): cmd.step(0,0)
	ok = check(cmd.snapshot()[9] == 895 and cmd.strike_window()[2] == 9,"command hit and actual active age") and ok
	cmd.reset()
	for i in range(12): cmd.step(2,1)
	cmd.step(0,64)
	cmd.step(0,66)
	cmd.step(0,6)
	ok = check(cmd.active_move_id(1) == 11 and cmd.strike_name(11) == "Return kick","mirrored back motion strike") and ok
	for i in range(7): cmd.step(0,0)
	ok = check(cmd.snapshot()[4] == 910 and cmd.next_strike_id(10) == 12,"back command damage and special slot catalog") and ok
	var cmd_trace: PackedByteArray = cmd.replay_bytes()
	var cmd_playback: Object = ClassDB.instantiate("CombatBridge")
	ok = check(cmd_playback.load_replay(cmd_trace) and cmd_playback.seek_replay(22) and cmd_playback.checksum() == cmd.checksum(),"command replay checksum") and ok
	if ok: print("MOTION_COMMAND_SMOKE=PASS")
	var alt: Object = ClassDB.instantiate("CombatBridge")
	ok = check(alt.configure_loadouts(PackedInt32Array([0,2,4,6,8,12,11,0,2,4,6,8,10,13])),"alternate motion loadout") and ok
	for i in range(12): alt.step(2,1)
	alt.step(64,0)
	ok = check(alt.alternate_command_status()[0] == 1,"DP candidate visible") and ok
	alt.step(98,0)
	ok = check(alt.active_move_id(0) == 12 and alt.execution_status()[0] == 0,"DP executes equipped full motion") and ok
	for i in range(6): alt.step(0,0)
	ok = check(alt.snapshot()[9] == 918,"DP variant damage") and ok
	for i in range(40): alt.step(0,0)
	for i in range(30): alt.step(0,66)
	ok = check(alt.alternate_command_status().slice(3,6) == PackedInt32Array([0,30,30]),"charge P2 ready") and ok
	alt.step(0,5)
	ok = check(alt.active_move_id(1) == 13 and alt.execution_status()[2] == 0,"charge executes equipped manual attack") and ok
	for i in range(10): alt.step(0,0)
	ok = check(alt.snapshot()[4] == 875,"charge variant damage") and ok
	var alt_restore: Object = ClassDB.instantiate("CombatBridge")
	ok = check(alt_restore.load_replay(alt.replay_bytes()) and alt_restore.seek_replay(101) and alt_restore.checksum() == alt.checksum(),"alternate replay") and ok
	if ok: print("ALTERNATE_COMMAND_SMOKE=PASS")
	var modern: Object = ClassDB.instantiate("CombatBridge")
	ok = check(not modern.configure_styles(PackedInt32Array([2,0])) and modern.configure_styles(PackedInt32Array([1,0])),"validated asymmetric controls") and ok
	for i in range(12): modern.step(2,1)
	ok = check(not modern.configure_styles(PackedInt32Array([0,0])),"style locked in round") and ok
	modern.step(128,0)
	ok = check(modern.active_move_id(0) == 10 and modern.execution_status()[0] == 1,"modern shortcut provenance") and ok
	for i in range(8): modern.step(0,0)
	ok = check(modern.snapshot()[9] == 916,"shortcut damage penalty") and ok
	var modern_replay: PackedByteArray = modern.replay_bytes()
	var modern_restore: Object = ClassDB.instantiate("CombatBridge")
	ok = check(modern_restore.load_replay(modern_replay) and modern_restore.control_styles() == PackedInt32Array([1,0]) and modern_restore.seek_replay(21) and modern_restore.checksum() == modern.checksum(),"modern replay config and checksum") and ok
	modern.reset()
	ok = check(modern.control_styles() == PackedInt32Array([1,0]),"reset preserves controls") and ok
	modern.set_latency_lab(true)
	ok = check(modern.control_styles() == PackedInt32Array([1,0]) and not modern.configure_styles(PackedInt32Array([0,0])),"latency preserves style lock") and ok
	modern.set_latency_lab(false)
	for i in range(12): modern.step(2,1)
	modern.step(64,0)
	modern.step(66,0)
	modern.step(34,0)
	ok = check(modern.execution_status()[0] == 0,"modern manual input no shortcut flag") and ok
	for i in range(8): modern.step(0,0)
	ok = check(modern.snapshot()[9] == 895,"modern manual input full damage") and ok
	if ok: print("MODERN_CONTROL_SMOKE=PASS")
	var specials: Object = ClassDB.instantiate("CombatBridge")
	var special_pair := PackedInt32Array([0,2,4,6,8,12,13,0,2,4,6,8,10,11])
	ok = check(specials.strike_info(12) == PackedInt32Array([5,7,8,25,82,112,12,7,0]) and specials.strike_info(13) == PackedInt32Array([6,11,13,34,125,155,15,9,1]) and specials.strike_info(255).is_empty(),"catalog preview exact stats") and ok
	ok = check(specials.configure_loadouts(special_pair) and specials.configure_styles(PackedInt32Array([1,0])),"select both special variants") and ok
	for i in range(12): specials.step(2,1)
	specials.step(128,0)
	ok = check(specials.active_move_id(0) == 12 and specials.strike_name(12) == "Drive palm" and specials.strike_window().slice(0,2) == PackedInt32Array([7,8]),"modern uses equipped forward variant") and ok
	for i in range(6): specials.step(0,0)
	ok = check(specials.snapshot()[9] == 935,"selected shortcut damage") and ok
	specials.reset()
	for i in range(12): specials.step(2,1)
	specials.step(64,0)
	specials.step(65,0)
	specials.step(5,0)
	ok = check(specials.active_move_id(0) == 13 and specials.execution_status()[0] == 0,"manual uses equipped back variant") and ok
	for i in range(10): specials.step(0,0)
	ok = check(specials.snapshot()[9] == 875 and specials.strike_window()[2] == 11,"selected manual timing and damage") and ok
	var special_trace: PackedByteArray = specials.replay_bytes()
	var special_restored: Object = ClassDB.instantiate("CombatBridge")
	ok = check(special_restored.load_replay(special_trace) and special_restored.loadouts() == special_pair and special_restored.seek_replay(25) and special_restored.checksum() == specials.checksum(),"special selection replay roundtrip") and ok
	if ok: print("CUSTOM_SPECIAL_SMOKE=PASS")
	# Verify extended input, defense, frame data and hit-confirmed combo.
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(32,80)
	for i in range(6): c.step(0,80)
	ok = check(c.snapshot()[9] == 860 and c.frame_data()[13] == 18, "overhead breaks low guard") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(68,80)
	for i in range(4): c.step(0,80)
	ok = check(c.snapshot()[9] == 1000 and c.frame_data()[3] == 5, "low guard blockstun") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(4,0)
	for i in range(3): c.step(0,0)
	ok = check(c.input_buffer_status()[0] == 3, "light impact stop") and ok
	c.step(32,0)
	ok = check(c.input_buffer_status() == PackedInt32Array([2,2,5,0,0]),"buffer during stop") and ok
	for i in range(2): c.step(0,0)
	ok = check(c.input_buffer_status()[0] == 0 and c.snapshot()[5] == 4 and c.frame_data()[13] == 10,"freeze age and stun") and ok
	for i in range(7): c.step(0,0)
	var fd: PackedInt32Array = c.frame_data()
	ok = check(c.snapshot()[9] == 801 and fd[15] == 2 and fd[16] == 199, "hit-confirm cancel combo") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(4,0)
	c.step(0,0)
	c.step(0,20)
	c.step(0,0)
	ok = check(c.snapshot()[9] == 1000 and c.frame_data()[1] == 6 and c.frame_data()[14] == 4, "parry result") and ok
	ok = check(not c.step(128,0), "Classic special bit rejected") and ok
	if ok: print("EXTENDED_COMBAT_SMOKE=PASS")
	c.reset()
	c.step(4,0)
	for i in range(9): c.step(0,0)
	c.step(32,0)
	ok = check(c.input_buffer_status()[1] == 2,"recovery buffer") and ok
	for i in range(2): c.step(32,0)
	ok = check(c.frame_data()[4] == 2 and c.snapshot()[5] == 1 and c.input_buffer_status()[1] == 0,"recovery buffer consumed") and ok
	if ok: print("HITSTOP_BUFFER_SMOKE=PASS")
	# Pending hold, last-frame break, knockdown and strike dodge.
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(48,16)
	for i in range(4): c.step(0,16)
	ok = check(c.throw_status() == PackedInt32Array([0,5]) and c.frame_data()[3] == 7 and c.snapshot()[9] == 1000,"throw pending") and ok
	for i in range(4): c.step(0,16)
	c.step(0,48)
	ok = check(c.throw_status()[0] == -1 and c.frame_data()[1] == 11 and c.frame_data()[3] == 11 and c.snapshot()[9] == 1000,"last tick throw break") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(48,16)
	for i in range(9): c.step(0,16)
	ok = check(c.snapshot()[9] == 880 and c.frame_data()[3] == 8 and c.frame_data()[1] == 10,"throw knockdown") and ok
	for i in range(18): c.step(0,0)
	ok = check(c.frame_data()[3] == 9,"wakeup phase") and ok
	for i in range(6): c.step(0,0)
	ok = check(c.frame_data()[3] == 0,"wakeup completed") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(4,0)
	c.step(0,24)
	for i in range(2): c.step(0,0)
	ok = check(c.snapshot()[9] == 1000 and c.frame_data()[6] == 8 and c.frame_data()[14] == 9,"spot dodge") and ok
	if ok: print("THROW_DODGE_SMOKE=PASS")
	# Ground and airborne dash, expiry and landing recharge.
	c.reset()
	c.step(1,0); c.step(0,0); c.step(1,0)
	ok = check(c.movement_data()[1] == 2 and c.movement_data()[2] == 7 and c.snapshot()[2] == -120,"backdash") and ok
	for i in range(7): c.step(0,0)
	ok = check(c.movement_data()[1] == 0 and c.snapshot()[2] == -204,"backdash distance") and ok
	c.step(8,0); c.step(2,0); c.step(0,0); c.step(2,0)
	ok = check(c.movement_data()[1] == 3 and c.movement_data()[2] == 5 and c.movement_data()[6] == 1,"air dash") and ok
	for i in range(5): c.step(0,0)
	c.step(1,0); c.step(0,0); c.step(1,0)
	ok = check(c.movement_data()[1] == 0 and c.movement_data()[6] == 1,"one dash per jump") and ok
	for i in range(40): c.step(0,0)
	ok = check(c.snapshot()[3] == 0 and c.movement_data()[6] == 0,"landing restores dash") and ok
	if ok: print("MOBILITY_SMOKE=PASS")
	# Sweep, one ground-only follow-up, and directional recovery.
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(96,0)
	for i in range(7): c.step(0,0)
	ok = check(c.snapshot()[9] == 910 and c.frame_data()[3] == 8 and c.input_buffer_status()[0] == 4,"sweep knockdown") and ok
	for i in range(15): c.step(0,0)
	ok = check(c.ground_status()[5] == 1,"early rise available") and ok
	c.step(36,0)
	for i in range(3): c.step(0,0)
	ok = check(c.snapshot()[9] == 865 and c.ground_status()[3] == 1 and c.frame_data()[13] == 3,"ground hit no stun refresh") and ok
	for i in range(2): c.step(0,0)
	var roll_start: int = c.snapshot()[7]
	c.step(0,10)
	ok = check(c.ground_status()[4] == 1 and c.frame_data()[3] == 9,"directional rise") and ok
	for i in range(6): c.step(0,0)
	ok = check(c.snapshot()[7] == roll_start+54 and c.frame_data()[3] == 0,"roll displacement and recovery") and ok
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(96,0)
	for i in range(7+4+11): c.step(0,0)
	c.step(36,0)
	for i in range(2): c.step(0,0)
	c.step(0,8)
	ok = check(c.snapshot()[9] == 910 and c.frame_data()[3] == 9,"same-frame quick rise evades ground attack") and ok
	if ok: print("GROUND_GAME_SMOKE=PASS")
	# Combo escape: queue during second hitstop, spend once and separate.
	c.reset()
	for i in range(12): c.step(2,1)
	c.step(4,0)
	for i in range(3): c.step(0,0)
	c.step(32,0)
	for i in range(9): c.step(0,0)
	ok = check(c.snapshot()[9] == 801 and c.escape_status()[4] == 1,"escape eligible after combo") and ok
	c.step(0,24)
	ok = check(c.escape_status()[5] == 1 and c.escape_status()[3] == 1,"escape queued during stop") and ok
	for i in range(4): c.step(0,0)
	c.step(0,0)
	ok = check(c.frame_data()[3] == 12 and c.escape_status()[3] == 0,"escape consumes charge at startup") and ok
	var before_gap: int = c.snapshot()[7]-c.snapshot()[2]
	for i in range(3): c.step(0,0)
	ok = check(c.snapshot()[9] == 801 and c.frame_data()[14] == 12 and c.frame_data()[6] == 16 and c.snapshot()[7]-c.snapshot()[2] == before_gap+96,"escape pulse neutral separation") and ok
	c.reset()
	ok = check(c.escape_status()[0] == 1 and c.escape_status()[3] == 1,"round reset restores charges") and ok
	if ok: print("COMBO_ESCAPE_SMOKE=PASS")
	# Compare the full native state, not just displayed coordinates.
	var local: Object = ClassDB.instantiate("CombatBridge")
	c.set_latency_lab(true)
	for i in range(600):
		var a := 48 if i % 41 == 0 else (68 if i % 19 == 0 else 2)
		var b := 24 if i % 29 == 0 else (20 if i % 37 == 0 else (80 if i % 7 == 0 else 1))
		if i < 50:
			a = 2 if i < 12 else (4 if i == 12 else (32 if i == 16 else 0))
			b = 1 if i < 12 else 0
		elif i < 85:
			a = 1 if i == 50 or i == 52 else (8 if i == 62 else (2 if i == 63 or i == 65 else 0))
			b = 0
		elif i < 110:
			a = 2
			b = 1
		elif i < 146:
			a = 96 if i == 110 else (36 if i == 133 else 0)
			b = 10 if i == 139 else 0
		elif i < 155:
			a = 2
			b = 1
		elif i < 185:
			a = 4 if i == 155 else (32 if i == 159 else 0)
			b = 24 if i == 169 else 0
		ok = check(local.step(a,b) and c.step(a,b), "latency step") and ok
		if i == 25:
			ok = check(local.snapshot()[9] == 801,"latency reference exercises hitstop combo") and ok
		if i == 52 or i == 65:
			ok = check(local.movement_data()[1] == (2 if i == 52 else 3),"latency reference exercises dash") and ok
		if i == 117:
			ok = check(local.snapshot()[9] == 711 and local.frame_data()[3] == 8,"latency reference sweep") and ok
		if i == 136:
			ok = check(local.snapshot()[9] == 666 and local.ground_status()[3] == 1,"latency reference ground hit") and ok
		if i == 139:
			ok = check(local.ground_status()[4] == 1,"latency reference recovery roll") and ok
		if i == 168:
			ok = check(local.snapshot()[9] == 467 and local.escape_status()[4] == 1,"latency reference second combo") and ok
		if i == 169:
			ok = check(local.escape_status()[5] == 1,"latency reference queued escape") and ok
		if i == 177:
			ok = check(local.frame_data()[14] == 12 and local.escape_status()[3] == 0,"latency reference escape success") and ok
	ok = check(c.flush_latency_lab(), "latency drain") and ok
	var stats: PackedInt64Array = c.rollback_stats()
	ok = check(c.checksum() == local.checksum() and stats[1] == 600 and stats[2] == 600 and stats[3] > 0 and stats[5] == 0, "rollback convergence") and ok
	print("ROLLBACK_LAB frame=%d corrections=%d replayed=%d pending=%d" % [stats[1],stats[3],stats[4],stats[5]])
	c.reset()
	ok = check(c.rollback_stats()[0] == 1 and c.rollback_stats()[1] == 0, "latency reset") and ok
	c.set_latency_lab(false)
	ok = check(not c.step(-1,0) and c.rollback_stats()[1] == 0, "invalid input rejection") and ok
	# Custom strike compatibility, replay identity and mode transition.
	var custom: Object = ClassDB.instantiate("CombatBridge")
	var pair := PackedInt32Array([1,3,5,7,9,10,11,0,2,4,6,8,10,11])
	ok = check(not custom.configure_loadouts(PackedInt32Array([2,2,4,6,8,10,11,0,2,4,6,8,10,11])),"incompatible slot rejected") and ok
	ok = check(custom.configure_loadouts(pair) and custom.loadouts() == pair,"custom pair selected") and ok
	for i in range(12): custom.step(2,1)
	custom.step(4,0)
	for i in range(3): custom.step(0,0)
	ok = check(custom.frame_data()[1] == 1 and custom.frame_data()[9] == 145 and custom.frame_data()[10] == 5 and custom.active_move_id(0) == 1,"variant frame data") and ok
	custom.step(0,0)
	ok = check(custom.snapshot()[9] == 925 and custom.frame_data()[1] == 2,"variant actual damage and timing") and ok
	ok = check(not custom.configure_loadouts(pair),"mid-round loadout rejected") and ok
	var variant_replay: PackedByteArray = custom.replay_bytes()
	var restored: Object = ClassDB.instantiate("CombatBridge")
	ok = check(restored.load_replay(variant_replay) and restored.loadouts() == pair and restored.seek_replay(17) and restored.checksum() == custom.checksum(),"custom replay restores exact pair") and ok
	custom.reset()
	ok = check(custom.loadouts() == pair,"reset keeps pair") and ok
	custom.set_latency_lab(true)
	ok = check(custom.loadouts() == pair and not custom.configure_loadouts(pair),"latency mode locks pair") and ok
	custom.set_latency_lab(false)
	ok = check(custom.loadouts() == pair,"local mode preserves pair") and ok
	if ok: print("MOVESET_SMOKE=PASS")
	# Native replay and dummy integration, including binary file I/O.
	var training: Object = ClassDB.instantiate("CombatBridge")
	for i in range(120):
		training.step(4 if i % 17 == 0 else 2,1)
	var original: String = training.checksum()
	var replay: PackedByteArray = training.replay_bytes()
	ok = check(replay.size() == 288 and training.replay_current(), "recorded replay") and ok
	for i in range(120): training.step(8,16)
	ok = check(training.checksum() == original and training.training_stats()[1] == 120, "complete replay") and ok
	ok = check(training.seek_replay(40) and training.takeover_replay(0), "replay takeover") and ok
	for i in range(40,120): training.step(1,16)
	var branch: PackedByteArray = training.replay_bytes()
	var branch_hash: String = training.checksum()
	ok = check(branch != replay and branch_hash != original, "branch differs") and ok
	var file_path := "user://replay_smoke_%d_%d.zfr" % [OS.get_process_id(),Time.get_ticks_usec()]
	var store_script = preload("res://replay_store.gd")
	if FileAccess.file_exists(file_path):
		push_error("unexpected existing smoke file")
		quit(7)
		return
	ok = check(store_script.save(branch,file_path), "save file") and ok
	var disk_bytes: PackedByteArray = store_script.load_bytes(file_path)
	ok = check(disk_bytes == branch and training.load_replay(disk_bytes), "load file") and ok
	for i in range(120): training.step(0,0)
	ok = check(training.checksum() == branch_hash, "replay disk checksum") and ok
	if FileAccess.file_exists(file_path): DirAccess.remove_absolute(file_path)
	ok = check(not FileAccess.file_exists(file_path), "smoke file cleanup") and ok
	training.reset()
	ok = check(training.toggle_dummy_record(), "dummy start") and ok
	for value in [1,16,8]: training.step(0,value)
	ok = check(training.toggle_dummy_record(), "dummy stop") and ok
	training.reset()
	ok = check(training.toggle_dummy_loop(), "dummy loop start") and ok
	for i in range(12): training.step(2,4)
	var truth: Object = ClassDB.instantiate("CombatBridge")
	for i in range(12): truth.step(2,[1,16,8][i%3])
	ok = check(training.checksum() == truth.checksum() and training.training_stats()[7] == 0, "dummy loop matches") and ok
	c.set_latency_lab(true)
	ok = check(c.replay_bytes().is_empty() and not c.toggle_dummy_record() and not c.load_replay(replay), "network mode rejects training") and ok
	print("REPLAY_TRAINING_SMOKE original=%s branch=%s bytes=%d" % [original,branch_hash,branch.size()])
	# Load the actual scene and drive the native simulation via its physics callback.
	var scene: Node = load("res://lab.tscn").instantiate()
	if not check(scene.get_script() != null,"main scene script loaded"):
		scene.free()
		quit(8)
		return
	root.add_child.call_deferred(scene)
	await process_frame
	await physics_frame
	await physics_frame
	ok = check(scene.snapshot[0] > 0, "client physics did not advance native state") and ok
	scene.paused = true
	var event := InputEventKey.new()
	event.physical_keycode = KEY_F6
	event.pressed = true
	scene._unhandled_key_input(event)
	ok = check(scene.core.training_stats()[0] == 1, "scene replay shortcut") and ok
	scene.core.reset()
	event.physical_keycode = KEY_F12
	scene._unhandled_key_input(event)
	event.physical_keycode = KEY_F10
	scene._unhandled_key_input(event)
	ok = check(scene.core.loadouts()[1] == 3 and scene.snapshot[0] == 0 and scene.paused,"scene custom new-round shortcut") and ok
	event.physical_keycode = KEY_F12
	for i in range(4): scene._unhandled_key_input(event)
	event.physical_keycode = KEY_F10
	scene._unhandled_key_input(event)
	ok = check(scene.core.loadouts()[5] == 12 and scene.snapshot[0] == 0 and scene.paused,"scene special slot selection") and ok
	event.physical_keycode = KEY_F1
	scene._unhandled_key_input(event)
	ok = check(scene.core.control_styles() == PackedInt32Array([1,0]) and scene.snapshot[0] == 0 and scene.paused and scene.core.loadouts()[1] == 3,"scene style shortcut preserves moveset") and ok
	event.physical_keycode = KEY_B
	scene._unhandled_key_input(event)
	event.physical_keycode = KEY_V
	scene._unhandled_key_input(event)
	scene._unhandled_key_input(event)
	ok = check(scene.core.fighter_profiles() == PackedInt32Array([1,2]) and scene.snapshot[4] == 900 and scene.snapshot[9] == 1100 and scene.paused and scene.core.control_styles()[0] == 1 and scene.core.loadouts()[5] == 12,"scene profile shortcuts preserve styles and loadouts") and ok
	event.physical_keycode = KEY_H
	scene._unhandled_key_input(event)
	ok = check(scene.show_ranges,"collision overlay shortcut") and ok
	# Palette changes are independent per side and survive other configuration.
	event.physical_keycode = KEY_X
	scene._unhandled_key_input(event)
	event.physical_keycode = KEY_C
	scene._unhandled_key_input(event)
	event.physical_keycode = KEY_M
	scene._unhandled_key_input(event)
	ok = check(scene.core.fighter_appearances() == PackedInt32Array([1,7]) and scene.core.fighter_profiles() == PackedInt32Array([1,2]),"scene palette channels and profile preserved") and ok
	var appearance_core: Object = ClassDB.instantiate("CombatBridge")
	ok = check(not appearance_core.configure_appearances(PackedInt32Array([0,96])) and appearance_core.configure_appearances(PackedInt32Array([95,24])),"validated palette configuration") and ok
	ok = check(appearance_core.appearance_name(95,0) == "Ivory" and appearance_core.next_appearance(95,0) == 90 and appearance_core.appearance_colors(95).size() == 3,"palette catalog and channel wrap") and ok
	appearance_core.step(2,1)
	ok = check(not appearance_core.configure_appearances(PackedInt32Array([0,1])),"palette locked after advancement") and ok
	var appearance_restore: Object = ClassDB.instantiate("CombatBridge")
	ok = check(appearance_restore.load_replay(appearance_core.replay_bytes()) and appearance_restore.seek_replay(1) and appearance_restore.fighter_appearances() == PackedInt32Array([95,24]) and appearance_restore.checksum() == appearance_core.checksum(),"palette replay restoration") and ok
	appearance_core.set_latency_lab(true)
	ok = check(appearance_core.fighter_appearances() == PackedInt32Array([95,24]),"palette latency preservation") and ok
	scene.core.reset()
	ok = check(scene.core.configure_appearances(PackedInt32Array([95,24])),"scene custom colors") and ok
	scene.arena.sync(scene.core)
	var mats: Array = scene.arena.armor_materials
	ok = check(mats[0][0].albedo_color.is_equal_approx(Color("#d3ddd8")) and mats[0][1].albedo_color.is_equal_approx(Color("#6a423d")) and mats[0][2].emission.is_equal_approx(Color("#d5a7ff")) and mats[1][0].albedo_color.is_equal_approx(Color("#33d5c6")),"separate material channels and players") and ok
	if ok: print("APPEARANCE_SMOKE=PASS")
	# 3D presentation never advances the core. Verify the actual scene's
	# viewport, camera, profile scaling, pose and replay restoration.
	scene.core.reset()
	var arena: Node = scene.arena
	ok = check(scene.view_3d and arena.viewport.size == Vector2i(1280,720) and arena.camera.current and arena.rigs.size() == 2,"3D viewport and articulated rigs") and ok
	arena.sync(scene.core)
	var checksum: String = scene.core.checksum()
	var before_arm: Transform3D = arena.joints[0].arms[1].transform
	ok = check(arena.rigs[0].position.is_equal_approx(Vector3(-1,0,0)) and arena.rigs[1].position.is_equal_approx(Vector3(1,0,0)) and is_equal_approx(arena.rigs[0].scale.x,0.9) and is_equal_approx(arena.rigs[1].scale.x,1.1),"3D initial positions and profiles") and ok
	ok = check(arena.project(100,0).x > arena.project(-100,0).x and arena.project(0,100).y < arena.project(0,0).y,"3D projected combat coordinates") and ok
	arena.sync(scene.core)
	ok = check(scene.core.checksum() == checksum and arena.joints[0].arms[1].transform == before_arm,"3D sync read only and repeatable") and ok
	for i in range(12): scene.core.step(2,1)
	scene.core.step(4,0)
	arena.sync(scene.core)
	var attack_arm: Transform3D = arena.joints[0].arms[1].transform
	var attack_root: Transform3D = arena.rigs[0].transform
	ok = check(not attack_arm.is_equal_approx(before_arm) and arena.last_tick == 13,"3D authoritative strike pose") and ok
	ok = check(scene.core.replay_current() and scene.core.seek_replay(12),"3D replay prefix") and ok
	arena.sync(scene.core)
	ok = check(scene.core.seek_replay(13),"3D replay strike seek") and ok
	arena.sync(scene.core)
	ok = check(arena.joints[0].arms[1].transform.is_equal_approx(attack_arm) and arena.rigs[0].transform.is_equal_approx(attack_root),"3D pose reproducible after seek") and ok
	scene.core.reset()
	scene.core.step(8,0)
	arena.sync(scene.core)
	ok = check(arena.rigs[0].position.y > 0 and is_equal_approx(arena.rigs[0].position.y,scene.core.snapshot()[3]*0.015),"3D air movement") and ok
	# Camera remains inside the playable display when actors span the stage
	# or jump at close range. Projection is used by the hitbox overlay.
	arena.update_camera(-10,10,4.0)
	ok = check(arena.project(-1000,0).x >= 0 and arena.project(1000,0).x <= 1280,"3D full-stage horizontal framing") and ok
	arena.update_camera(-0.2,0.2,4.0)
	ok = check(arena.project(0,4.0/0.015).y > 160 and arena.project(0,0).y < 564,"3D vertical framing below HUD") and ok
	event.physical_keycode = KEY_Z
	var view_checksum: String = scene.core.checksum()
	scene._unhandled_key_input(event)
	ok = check(not scene.view_3d and arena.viewport.render_target_update_mode == SubViewport.UPDATE_DISABLED and scene.core.checksum() == view_checksum,"2D view toggle independent from core") and ok
	scene._unhandled_key_input(event)
	ok = check(scene.view_3d and arena.viewport.render_target_update_mode == SubViewport.UPDATE_ALWAYS and scene.core.checksum() == view_checksum,"3D view toggle independent from core") and ok
	# Authoritative effects reconstruct from the current snapshot, not callbacks.
	scene.core.reset()
	for i in range(12): scene.core.step(2,1)
	scene.core.step(4,0)
	for i in range(3): scene.core.step(0,0)
	arena.sync(scene.core)
	var data: PackedInt32Array = scene.core.impact_data()
	var fx: Node3D = arena.effects
	var fx_hash: String = scene.core.checksum()
	var at_hit: Vector3 = fx.bursts[0].position
	ok = check(data.size() == 24 and data[0] == 1 and data[1] == 0 and fx.bursts[0].visible and fx.shards[0].size() == 8,"pooled impact on actual hit") and ok
	ok = check(at_hit.is_equal_approx(Vector3(data[2]*0.01,data[3]*0.015,0.40)),"impact world-space anchor") and ok
	arena.sync(scene.core)
	ok = check(scene.core.checksum() == fx_hash and fx.bursts[0].position == at_hit,"FX sampling read-only") and ok
	ok = check(scene.core.replay_current() and scene.core.seek_replay(15),"seek before impact") and ok
	arena.sync(scene.core)
	ok = check(not fx.bursts[0].visible and scene.core.impact_data()[0] == 0,"seek removes impact") and ok
	ok = check(scene.core.seek_replay(16),"seek actual impact") and ok
	arena.sync(scene.core)
	ok = check(fx.bursts[0].visible and fx.bursts[0].position == at_hit and scene.core.checksum() == fx_hash,"seek restores impact") and ok
	event.physical_keycode = KEY_Y
	scene._unhandled_key_input(event)
	ok = check(not scene.effects_enabled and not fx.bursts[0].visible and scene.core.checksum() == fx_hash,"FX toggle independent of match") and ok
	scene._unhandled_key_input(event)
	arena.sync(scene.core)
	ok = check(scene.effects_enabled and fx.bursts[0].visible and scene.core.checksum() == fx_hash,"FX re-enable restores current event") and ok
	scene.core.reset()
	scene.core.step(1,0)
	scene.core.step(0,0)
	scene.core.step(1,0)
	arena.sync(scene.core)
	ok = check(fx.trails[0].visible and not fx.bursts[0].visible,"dash trail and reset clears old burst") and ok
	if ok: print("COMBAT_FX_SMOKE=PASS")
	event.physical_keycode = KEY_P
	scene._unhandled_key_input(event)
	ok = check(scene.core.set_status()[1] == 3 and scene.core.snapshot()[0] == 0,"P starts best of three") and ok
	event.physical_keycode = KEY_T
	scene._unhandled_key_input(event)
	ok = check(not scene.latency_lab and scene.core.set_status()[1] == 3,"set prevents latency mode") and ok
	event.physical_keycode = KEY_ENTER
	scene._unhandled_key_input(event)
	ok = check(scene.core.set_status()[2] == 1,"Enter cannot skip live round") and ok
	event.physical_keycode = KEY_O
	scene._unhandled_key_input(event)
	ok = check(scene.core.set_status()[0] == 0,"O exits active set") and ok
	scene._unhandled_key_input(event)
	ok = check(scene.core.set_status()[1] == 5,"O starts best of five") and ok
	for i in range(5940): scene.core.step(0,0)
	event.physical_keycode = KEY_ENTER
	scene._unhandled_key_input(event)
	ok = check(scene.core.set_status()[2] == 2 and scene.core.snapshot()[0] == 0,"Enter advances terminal round") and ok
	if ok: print("MATCH_SET_SCENE_SMOKE=PASS")
	scene.snapshot = scene.core.snapshot()
	scene.queue_redraw()
	if ok: print("ARENA_3D_SMOKE=PASS")
	await process_frame
	await process_frame
	scene.queue_free()
	if ok: print("NATIVE_BRIDGE_SMOKE=PASS")
	quit(0 if ok else 1)
