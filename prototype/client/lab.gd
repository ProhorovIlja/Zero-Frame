extends Node2D
# 3D presentation and retained 2D debug view; Rust owns combat state.
const Arena3D = preload("res://arena_3d.gd")
var arena: Node
var view_3d := true
var effects_enabled := true
const CombatFX = preload("res://combat_fx.gd")
var core: Object
var snapshot := PackedInt32Array()
var paused := false
var latency_lab := false
var direct_link := false
var simulation_error := false
var notice := ""
var show_ranges := false
var selected_slot := 0
var appearance_channel := 0
const APPEARANCE_CHANNELS := ["Armor","Shell","Visor"]
const SLOT_NAMES := ["Light","Heavy","Low","Sweep","Ground","Forward special","Back special"]
const ReplayStore = preload("res://replay_store.gd")
const PHASES := ["idle","startup","active","recovery","hitstun","blockstun","parried","grabbed","knockdown","wakeup","throw recovery","throw break","escape startup","escape recovery","escape recoil"]
const MOVES := ["—","light","overhead","low","parry","throw","dodge","sweep","ground strike","forward special","back special"]
const RESULTS := ["—","hit","blocked","parried","parry success","grab pending","throw hit","throw broken","dodged","dodge success","ground hit","escape start","escape success","escape blocked","escape whiff","escape interrupted","escape recoil"]
const COMMAND_STAGES := ["—","D","DF","DB","F","B"]
const DASHES := ["—","forward dash","backdash","air dash"]
const COL := [Color("#61d9cb"), Color("#f19276")]
const KEYMAP := [[KEY_A, KEY_D, KEY_F, KEY_W, KEY_G, KEY_E, KEY_S], [KEY_LEFT, KEY_RIGHT, KEY_K, KEY_UP, KEY_L, KEY_J, KEY_DOWN]]
const BUTTONS := [JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_RIGHT, JOY_BUTTON_X, JOY_BUTTON_A, JOY_BUTTON_RIGHT_SHOULDER, JOY_BUTTON_Y, JOY_BUTTON_B]

func _ready() -> void:
	if not ClassDB.class_exists("CombatBridge"):
		push_error("Native combat extension unavailable. Build bridge first.")
		get_tree().quit(1)
		return
	core = ClassDB.instantiate("CombatBridge")
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--loadouts="): continue
		var ids := PackedInt32Array()
		var fields := arg.trim_prefix("--loadouts=").split(",")
		for field in fields:
			if not field.is_valid_int() or int(field) < 0 or int(field) > 255:
				push_error("Loadouts require fourteen valid strike IDs")
				get_tree().quit(2)
				return
			ids.append(int(field))
		if not core.configure_loadouts(ids):
			push_error("Invalid loadout pair / incompatible strike slot")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--controls="): continue
		var fields := arg.trim_prefix("--controls=").split(",")
		if fields.size() != 2 or fields[0] not in ["classic","modern"] or fields[1] not in ["classic","modern"]:
			push_error("Expected --controls=classic,modern (P1,P2)")
			get_tree().quit(2)
			return
		var styles := PackedInt32Array([int(fields[0] == "modern"),int(fields[1] == "modern")])
		if not core.configure_styles(styles):
			push_error("Control styles rejected")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--profiles="): continue
		var fields := arg.trim_prefix("--profiles=").split(",")
		var names := ["balanced","agile","power"]
		if fields.size() != 2 or fields[0] not in names or fields[1] not in names:
			push_error("Expected two profile names, e.g. --profiles=agile,power")
			get_tree().quit(2)
			return
		if not core.configure_profiles(PackedInt32Array([names.find(fields[0]),names.find(fields[1])])):
			push_error("Profile pair rejected")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--appearance="): continue
		var fields := arg.trim_prefix("--appearance=").split(",")
		if fields.size() != 2 or not fields[0].is_valid_int() or not fields[1].is_valid_int() or not int(fields[0]) in range(96) or not int(fields[1]) in range(96):
			push_error("Expected --appearance=0,95 (two palette IDs, 0 to 95)")
			get_tree().quit(2)
			return
		if not core.configure_appearances(PackedInt32Array([int(fields[0]),int(fields[1])])):
			push_error("Appearance pair rejected")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--set="): continue
		var value := arg.trim_prefix("--set=")
		if value not in ["3","5"] or not core.start_set(int(value)):
			push_error("Expected one --set=3 or --set=5 (local only)")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if not arg.begins_with("--net="): continue
		var fields := arg.trim_prefix("--net=").split(",")
		if fields.size() != 4 or not fields[0].is_valid_int() or not fields[1].is_valid_int() or not fields[2].is_valid_int() or not fields[3].is_valid_int():
			push_error("Expected --net=local_port,remote_port,session,player (0 or 1)")
			get_tree().quit(2)
			return
		direct_link = core.start_loopback(int(fields[0]),int(fields[1]),int(fields[2]),int(fields[3]))
		if not direct_link:
			push_error("Could not start private loopback link")
			get_tree().quit(2)
			return
	for arg in OS.get_cmdline_user_args():
		if arg == "--view=2d": view_3d = false
		if arg == "--fx=off": effects_enabled = false
	arena = Arena3D.new()
	add_child(arena)
	arena.set_enabled(view_3d)
	arena.set_fx_enabled(effects_enabled)
	snapshot = core.snapshot()
	queue_redraw()

func input_bits(player: int) -> int:
	var bits := 0
	var devices := Input.get_connected_joypads()
	for i in range(7):
		if Input.is_physical_key_pressed(KEYMAP[player][i]):
			bits |= 1 << i
		if player < devices.size() and Input.is_joy_button_pressed(devices[player], BUTTONS[i]):
			bits |= 1 << i
	if player < devices.size():
		var axis := Input.get_joy_axis(devices[player], JOY_AXIS_LEFT_X)
		if axis < -0.25: bits |= 1
		if axis > 0.25: bits |= 2
		if Input.get_joy_axis(devices[player], JOY_AXIS_LEFT_Y) > 0.25 or Input.is_joy_button_pressed(devices[player], JOY_BUTTON_DPAD_DOWN): bits |= 64
	var style_player := int(core.net_stats()[1]) if direct_link else player
	var styles: PackedInt32Array = core.control_styles()
	if styles[style_player] == 1:
		if Input.is_physical_key_pressed(KEY_Q if player == 0 else KEY_U): bits |= 128
		if player < devices.size() and Input.is_joy_button_pressed(devices[player], JOY_BUTTON_LEFT_SHOULDER): bits |= 128
	return bits

func _physics_process(_dt: float) -> void:
	if core == null or paused: return
	advance_frame()

func advance_frame() -> void:
	var local := input_bits(0)
	if not core.step(local, local if direct_link else input_bits(1)):
		simulation_error = true
		paused = true
	snapshot = core.snapshot()
	queue_redraw()

func _unhandled_key_input(event: InputEvent) -> void:
	if core == null or not event.is_pressed() or event.is_echo(): return
	if event.physical_keycode == KEY_Z:
		view_3d = not view_3d
		arena.set_enabled(view_3d)
		queue_redraw()
		return
	if event.physical_keycode == KEY_Y:
		effects_enabled = not effects_enabled
		arena.set_fx_enabled(effects_enabled)
		queue_redraw()
		return
	if direct_link:
		if event.physical_keycode == KEY_H:
			show_ranges = not show_ranges
			queue_redraw()
		return
	var set_info: PackedInt64Array = core.set_status()
	if not latency_lab and event.physical_keycode in [KEY_P,KEY_O]:
		if set_info[0] != 0:
			core.stop_set()
			notice = "Set ended — local training"
		else:
			core.reset()
			var length := 3 if event.physical_keycode == KEY_P else 5
			notice = "Best of %d started" % length if core.start_set(length) else "Set unavailable"
		simulation_error = false
		paused = false
		snapshot = core.snapshot()
		queue_redraw()
		return
	if set_info[0] != 0:
		if event.physical_keycode == KEY_ENTER:
			if core.advance_set_round():
				notice = "Next round"
				paused = false
				snapshot = core.snapshot()
			else:
				notice = "Finish this round first (R restarts the set)"
			queue_redraw()
			return
		if event.physical_keycode not in [KEY_R,KEY_ESCAPE,KEY_N,KEY_H,KEY_F5]:
			notice = "Set configuration locked — P/O exits to training"
			queue_redraw()
			return
	if event.physical_keycode == KEY_R:
		core.reset()
		notice = "Match reset"
		simulation_error = false
		paused = false
		snapshot = core.snapshot()
		queue_redraw()
	elif event.physical_keycode == KEY_T:
		notice = ""
		latency_lab = not latency_lab
		core.set_latency_lab(latency_lab)
		simulation_error = false
		paused = false
		snapshot = core.snapshot()
		queue_redraw()
	elif event.physical_keycode == KEY_ESCAPE:
		paused = not paused
		queue_redraw()
	elif not latency_lab:
		var info: PackedInt64Array = core.training_stats()
		match event.physical_keycode:
			KEY_F2:
				notice = "Dummy record toggled" if core.toggle_dummy_record() else "Dummy unavailable during replay"
			KEY_F3:
				notice = "Dummy loop toggled" if core.toggle_dummy_loop() else "Record a dummy clip first (F2 twice)"
			KEY_F5:
				notice = "Saved local replay slot" if ReplayStore.save(core.replay_bytes()) else "No valid recording or save failed"
			KEY_F6:
				if core.replay_current():
					paused = false
					notice = "Playing recorded match"
				else: notice = "No replay available"
			KEY_F7, KEY_F8:
				var player := 0 if event.physical_keycode == KEY_F7 else 1
				if core.takeover_replay(player):
					paused = false
					notice = "Controlling P%d; other fighter follows recording" % [player+1]
				else: notice = "Seek to a frame in replay before takeover"
			KEY_F9:
				if core.load_replay(ReplayStore.load_bytes()):
					paused = true
					notice = "Loaded replay • Escape to play"
				else: notice = "Missing or invalid replay file"
			KEY_COMMA, KEY_PERIOD:
				var delta := -60 if event.physical_keycode == KEY_COMMA else 60
				if core.seek_replay(clampi(info[1]+delta,0,info[2])):
					paused = true
					notice = "Replay seek"
				else: notice = "Seek available during ordinary playback"
			KEY_N:
				if paused and not simulation_error: advance_frame()
			KEY_H:
				show_ranges = not show_ranges
			KEY_F1, KEY_F4:
				if info[0] != 0:
					notice = "Exit playback (R) before changing controls"
				else:
					var player := 0 if event.physical_keycode == KEY_F1 else 1
					var styles: PackedInt32Array = core.control_styles()
					styles[player] = 1 - styles[player]
					core.reset()
					if core.configure_styles(styles):
						notice = "P%d control style changed — new round" % (player+1)
						paused = true
						simulation_error = false
					else: notice = "Control style rejected"
			KEY_B, KEY_V:
				if info[0] != 0:
					notice = "Exit playback (R) before changing profiles"
				else:
					var player := 0 if event.physical_keycode == KEY_B else 1
					var profiles: PackedInt32Array = core.fighter_profiles()
					profiles[player] = (profiles[player]+1) % 3
					core.reset()
					if core.configure_profiles(profiles):
						notice = "P%d %s selected — new round" % [player+1,core.profile_name(profiles[player])]
						paused = true
						simulation_error = false
					else: notice = "Profile change rejected"
			KEY_C:
				appearance_channel = (appearance_channel+1)%3
			KEY_X, KEY_M:
				if info[0] != 0:
					notice = "Exit playback (R) before changing appearance"
				else:
					var player := 0 if event.physical_keycode == KEY_X else 1
					var ids: PackedInt32Array = core.fighter_appearances()
					ids[player] = core.next_appearance(ids[player],appearance_channel)
					core.reset()
					if core.configure_appearances(ids):
						notice = "P%d %s: %s — new round" % [player+1,APPEARANCE_CHANNELS[appearance_channel],core.appearance_name(ids[player],appearance_channel)]
						paused = true
						simulation_error = false
					else: notice = "Appearance rejected"
			KEY_F12:
				selected_slot = (selected_slot + 1) % SLOT_NAMES.size()
			KEY_F10, KEY_F11:
				if info[0] != 0:
					notice = "Exit playback (R) before changing strikes"
				else:
					var player := 0 if event.physical_keycode == KEY_F10 else 1
					var ids: PackedInt32Array = core.loadouts()
					var index := player*SLOT_NAMES.size() + selected_slot
					ids[index] = core.next_strike_id(ids[index])
					# Explicit local shortcut starts a new round, not a mid-round edit.
					core.reset()
					if core.configure_loadouts(ids):
						notice = "P%d %s selected — new round" % [player+1,core.strike_name(ids[index])]
						paused = true
						simulation_error = false
					else: notice = "Loadout change rejected"
		snapshot = core.snapshot()
		queue_redraw()

func _draw() -> void:
	var font := ThemeDB.fallback_font
	if view_3d and is_instance_valid(arena) and snapshot.size() == 12:
		arena.sync(core)
		draw_texture_rect(arena.viewport.get_texture(),Rect2(0,0,1280,720),false)
		draw_rect(Rect2(0,0,1280,160),Color("#101b2c"))
		draw_rect(Rect2(0,564,1280,156),Color("#101b2c"))
	else:
		draw_rect(Rect2(0,0,1280,720), Color("#101b2c"))
		for x in range(80, 1201, 80):
			draw_line(Vector2(x, 180), Vector2(x, 560), Color("#25384a"), 1)
		draw_rect(Rect2(70, 560, 1140, 100), Color("#182b38"))
		draw_line(Vector2(70,560), Vector2(1210,560), Color("#89aab6"), 2)
	draw_string(font, Vector2(64,42), "ZERO FRAME / " + ("3D ARENA" if view_3d else "COMBAT LAB"), HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color("#c6d9e3"))
	if snapshot.size() != 12: return
	var set_info: PackedInt64Array = core.set_status()
	var frames: PackedInt32Array = core.frame_data()
	var buffer: PackedInt32Array = core.input_buffer_status()
	var motion: PackedInt32Array = core.movement_data()
	var ground: PackedInt32Array = core.ground_status()
	var escape: PackedInt32Array = core.escape_status()
	var crouch: PackedInt32Array = core.crouch_status()
	var windows: PackedInt32Array = core.strike_window()
	var commands: PackedInt32Array = core.command_status()
	var alternates: PackedInt32Array = core.alternate_command_status()
	var styles: PackedInt32Array = core.control_styles()
	var execution: PackedInt32Array = core.execution_status()
	var selected_ids: PackedInt32Array = core.loadouts()
	var profiles: PackedInt32Array = core.fighter_profiles()
	var appearances: PackedInt32Array = core.fighter_appearances()
	if not direct_link and not latency_lab and set_info[0] == 0:
		draw_string(font,Vector2(470,42),"%s: P1 %s / P2 %s | C select • X/M cycle + reset" % [APPEARANCE_CHANNELS[appearance_channel],core.appearance_name(appearances[0],appearance_channel),core.appearance_name(appearances[1],appearance_channel)],0,-1,16,Color("#c6d9e3"))
	for i in range(2):
		var base := 2 + i * 5
		var hp := snapshot[base+2]
		var profile: PackedInt32Array = core.profile_info(profiles[i])
		var scale := profile[8]/100.0
		var pos: Vector2 = arena.project(snapshot[base],snapshot[base+1]) if view_3d else Vector2(640+snapshot[base]*0.55,560-snapshot[base+1]*0.85)
		var barx := 64 if i == 0 else 746
		draw_rect(Rect2(barx,68,470,18), Color("#354556"))
		draw_rect(Rect2(barx,68,470*hp/float(profile[0]),18), COL[i])
		var eb := i*3
		var charge := "spent" if escape[eb] == 0 else ("queued" if escape[eb+2] != 0 else ("ready — Guard+Jump" if escape[eb+1] != 0 else "charged"))
		draw_string(font,Vector2(barx+240,61),"Escape: %s" % charge,0,-1,15,COL[i])
		var fb := 4+i*8
		var move_name: String = MOVES[frames[fb]]
		var move_id: int = core.active_move_id(i)
		if move_id >= 0: move_name = core.strike_name(move_id)
		if execution[i*2] != 0: move_name += " (shortcut)"
		draw_string(font,Vector2(barx,61),("%s / %s" % [core.profile_name(profiles[i]),"Modern" if styles[i] else "Classic"]),0,-1,15,COL[i])
		draw_string(font,Vector2(barx,110),"P%d HP %d/%d | %s %d | %s" % [i+1,hp,profile[0],PHASES[frames[i*2+1]],snapshot[base+3],move_name],0,-1,18,COL[i])
		draw_string(font,Vector2(barx,131),"Stun %d | last %s | received combo %d/%d | input %03d" % [frames[fb+1],RESULTS[frames[fb+2]],frames[fb+3],frames[fb+4],frames[i*2]],0,-1,14,COL[i])
		if show_ranges and buffer[1+i*2] != 0:
			draw_string(font,Vector2(barx,193),"Buffered: %s (%d)" % [MOVES[buffer[1+i*2]],buffer[2+i*2]],0,-1,15,COL[i])
		if show_ranges and windows[i*3] > 0:
			var contact := "none" if windows[i*3+2] == 0 else str(windows[i*3+2])
			draw_string(font,Vector2(barx,174),"Active %d–%d | contact %s" % [windows[i*3],windows[i*3+1],contact],0,-1,15,COL[i])
		if show_ranges and (commands[i*3] > 0 or alternates[i*3+1] > 0):
			draw_string(font,Vector2(barx,273),"%s %s/%d | Charge %d/%d" % ["DP" if alternates[i*3] else "Motion",COMMAND_STAGES[commands[i*3]],commands[i*3+1],alternates[i*3+1],alternates[i*3+2]],0,-1,15,COL[i])
		if show_ranges and not direct_link and not latency_lab:
			var id := selected_ids[i*SLOT_NAMES.size()+selected_slot]
			var preview: PackedInt32Array = core.strike_info(id)
			if preview.size() == 9:
				draw_string(font,Vector2(barx,294),"%s | %d/%d/%d frames | %d dmg | reach %d" % [core.strike_name(id),preview[1]-1,preview[2]-preview[1]+1,preview[3]-preview[2],preview[4],preview[5]],0,-1,14,COL[i])
				draw_string(font,Vector2(barx,311),"Hitstun %d | blockstun %d | %s" % [preview[6],preview[7],["mid","overhead","low","grounded"][preview[8]]],0,-1,14,COL[i])
		var mb := i*7
		if motion[mb+1] != 0:
			draw_string(font,Vector2(barx,210),"%s • %d" % [DASHES[motion[mb+1]],motion[mb+2]],0,-1,18,COL[i])
			if not view_3d: draw_line(pos+Vector2(-motion[mb+3]*45,-26),pos+Vector2(-motion[mb+3]*20,-26),COL[i],3)
		elif show_ranges:
			draw_string(font,Vector2(barx,210),"VX %d | tap %d/%d | air dash %s" % [motion[mb],motion[mb+4],motion[mb+5],"spent" if motion[mb+6] else "ready"],0,-1,15,COL[i])
		var gb := i*3
		if frames[i*2+1] == 8:
			var rise_hint := "Jump: rise / direction+Jump: roll" if ground[gb+2] != 0 else "Downed — recovery locked"
			if ground[gb] != 0: rise_hint += " | ground hit spent"
			draw_string(font,Vector2(barx,230),rise_hint,0,-1,15,COL[i])
		elif ground[gb+1] != 0:
			draw_string(font,Vector2(barx,230),"Recovery roll",0,-1,15,COL[i])
		if not view_3d:
			var colors: PackedInt32Array = core.appearance_colors(appearances[i])
			var armor_color := Color.hex((colors[0]<<8)|255)
			var shell_color := Color.hex((colors[1]<<8)|255)
			var visor_color := armor_color.lightened(0.28) if colors[2] == 0 else Color.hex((colors[2]<<8)|255)
			var crouched := crouch[i] != 0
			var body_height := (54.0 if crouched or frames[i*2+1] == 9 else 80.0)*scale
			if frames[i*2+1] == 8:
				draw_rect(Rect2(pos-Vector2(38,20)*scale,Vector2(76,20)*scale),armor_color)
			else:
				draw_rect(Rect2(pos-Vector2(14*scale,body_height),Vector2(28*scale,body_height)),armor_color)
				draw_circle(pos-Vector2(0,body_height+14*scale),14*scale,shell_color)
				draw_line(pos-Vector2(8*scale,body_height+14*scale),pos+Vector2(8*scale,-body_height-14*scale),visor_color,4.0*scale)
				draw_line(pos-Vector2(0,body_height*0.75),pos+Vector2(snapshot[base+4]*24,-body_height*0.6),Color.WHITE,4)
				if frames[fb] == 6 and frames[i*2+1] == 2:
					draw_arc(pos-Vector2(0,45),38,0,TAU,32,COL[i],2)
				if frames[i*2+1] == 12:
					draw_arc(pos-Vector2(0,45),45,0,TAU,32,COL[i],3)
		draw_string(font,pos+Vector2(-10,18),"P%d" % (i+1),0,-1,13,COL[i])
	if effects_enabled and not view_3d:
		var impacts: PackedInt32Array = core.impact_data()
		for lane in range(4):
			var eb := lane*6
			if impacts[eb] == 0: continue
			var age := float(impacts[eb+1])/maxf(1.0,float(impacts[eb+5]))
			var center := Vector2(640+impacts[eb+2]*0.55,560-impacts[eb+3]*0.85)
			var color := CombatFX.tint(impacts[eb])
			color.a = 1.0-age
			var radius := 9.0+age*28.0
			draw_arc(center,radius,0,TAU,24,color,2.0,true)
			for ray in range(8):
				var angle := TAU*float(ray)/8.0+float(impacts[eb])*0.17
				var direction := Vector2(cos(angle)*impacts[eb+4],sin(angle))
				draw_line(center+direction*radius,center+direction*(radius+8.0*(1.0-age)),color,2.0,true)
	if show_ranges:
		# Current authoritative volumes; Y is up in Rust and down in Godot.
		var boxes: PackedInt32Array = core.collision_boxes()
		for j in range(0, boxes.size(), 6):
			var is_strike := boxes[j+1] != 0
			var box_color := Color("#b0a7a0") if boxes[j+1] == 2 else (Color("#ffd15c") if is_strike else Color("#78d8c6"))
			var rect := Rect2(640+boxes[j+2]*0.55,560-boxes[j+5]*0.85,
				(boxes[j+4]-boxes[j+2])*0.55,(boxes[j+5]-boxes[j+3])*0.85)
			if view_3d:
				var upper: Vector2 = arena.project(boxes[j+2],boxes[j+5])
				var lower: Vector2 = arena.project(boxes[j+4],boxes[j+3])
				rect = Rect2(upper,lower-upper).abs()
			draw_rect(rect,Color(box_color,0.12))
			draw_rect(rect,box_color,false,2.0 if is_strike else 1.0)
		draw_string(font,Vector2(64,254),"Hurtbox (teal) / Live strike (gold) / Spent (gray)",0,-1,15,Color("#aabdc8"))
	draw_string(font,Vector2(610,110),str(ceili(snapshot[1]/60.0)),0,-1,34,Color.WHITE)
	if buffer[0] > 0:
		draw_string(font,Vector2(549,240),"IMPACT STOP %d" % buffer[0],0,-1,20,Color.WHITE)
	var hold: PackedInt32Array = core.throw_status()
	if hold[0] >= 0:
		draw_string(font, Vector2(480,215),"P%d: BREAK THROW (%d ticks)" % [2-hold[0],hold[1]],0,-1,22,Color.WHITE)
	var controls := "Z view Y FX | P1 A/D W F/E G S | P2 arrows K/J L | double-tap direction: dash | Guard+Light/Heavy/Jump: parry/throw/dodge"
	if direct_link: controls = "Z view Y FX | A/D W F/E G S or pad | double-tap direction: dash | Guard+Light/Heavy/Jump: parry/throw/dodge"
	draw_string(font,Vector2(64,588),"D,DF,F+Heavy or F,D,DF+Heavy: forward | D,DB,B+Light or hold B/DB 30f, F+Light: back",0,-1,16,Color("#aabdc8"))
	var style_hint := "Modern: Q / U / pad LB = forward special; back + Special = back special (80% damage)"
	if not direct_link and not latency_lab and set_info[0] == 0: style_hint += " | F1/F4 style | B/V profile + reset"
	draw_string(font,Vector2(64,610),style_hint,0,-1,15,Color("#aabdc8"))
	if not direct_link and not latency_lab and set_info[0] == 0:
		var ids := selected_ids
		draw_string(font,Vector2(64,634),"Slot %s: P1 %s / P2 %s | F12 select slot • F10/F11 change + reset" % [SLOT_NAMES[selected_slot],core.strike_name(ids[selected_slot]),core.strike_name(ids[SLOT_NAMES.size()+selected_slot])],0,-1,16,Color("#aabdc8"))
	draw_string(font,Vector2(64,658),"Crouch+Heavy: sweep | Light+Heavy: ground strike | Downed: Jump or direction+Jump to rise",0,-1,16,Color("#aabdc8"))
	draw_string(font,Vector2(64,681),controls,0,-1,17,Color("#aabdc8"))
	var stats: PackedInt64Array = core.rollback_stats()
	var mode_text := "LOCAL • T: simulated latency (resets)"
	if latency_lab:
		mode_text = "SIMULATED LINK • frame %d | confirmed before %d | corrections %d | replayed %d | pending %d • T: local" % [stats[1],stats[2],stats[3],stats[4],stats[5]]
	if direct_link:
		var net: PackedInt64Array = core.net_stats()
		mode_text = "LOOPBACK P%d • %s | frame %d/%d | checked %d | rollback %d | unacked %d" % [net[1]+1,"READY" if net[0] else "WAITING",stats[1],net[7],net[5],stats[3],net[3]]
	if not direct_link and not latency_lab:
		var info: PackedInt64Array = core.training_stats()
		var replay_status := "recorded %d frames" % info[4]
		if info[0] != 0:
			replay_status = "%s %d/%d" % ["REPLAY" if info[0] == 1 else "TAKEOVER P%d" % (info[3]+1),info[1],info[2]]
		var dummy: String = ["idle","record","loop"][info[5]]
		mode_text = "%s | dummy %s %d/%d | T: latency" % [replay_status,dummy,info[7],info[6]]
		var help := "P best of 3 • O best of 5 | F2/F3 dummy | F5 save F6 replay F7/F8 takeover F9 load ,/. seek N step H boxes"
		if set_info[0] != 0:
			mode_text = "BEST OF %d | ROUND %d | P1 %d — %d P2 | draws %d" % [set_info[1],set_info[2],set_info[3],set_info[4],set_info[5]]
			help = "Enter next round | R restart set | P/O exit set | F5 save current round | H boxes | N step"
		draw_string(font,Vector2(64,704),help,0,-1,15,Color("#aabdc8"))
		draw_string(font,Vector2(64,174),notice,0,-1,16,Color("#c6d9e3"))
	draw_string(font,Vector2(64,150),mode_text,0,-1,17,Color("#aabdc8"))
	if paused or snapshot[1] == 0 or snapshot[4] == 0 or snapshot[9] == 0:
		var result := int(core.round_outcome())
		var reason := "KO" if snapshot[4] == 0 or snapshot[9] == 0 else "TIME"
		var result_text: String = ["ROUND OVER","P1 WINS","P2 WINS","DRAW"][result] + " — " + reason
		var message: String = result_text + " | R reset"
		if set_info[0] != 0:
			message = result_text + " | Enter next" if set_info[8] != 0 else "P%d WINS MATCH | R restart" % set_info[7]
		if direct_link: message = result_text + " | exit both clients"
		if (latency_lab or direct_link) and stats[2] < snapshot[0]: message = "PREDICTED ROUND END"
		if paused: message = "PAUSED"
		if simulation_error:
			message = "SIMULATION ERROR — exit both clients" if direct_link else "SIMULATION ERROR — R to reset"
			if direct_link:
				var net: PackedInt64Array = core.net_stats()
				if net[9] == 1: message = "CONNECTION TIMEOUT — restart both clients"
				if net[9] == 2: message = "DESYNCHRONIZED — restart both clients"
		draw_string(font,Vector2(430,300),message,0,-1,28,Color.WHITE)
