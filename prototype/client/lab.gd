extends Node2D
# Temporary debug presentation; the Rust extension owns combat state.
var core: Object
var snapshot := PackedInt32Array()
var paused := false
var latency_lab := false
var direct_link := false
var simulation_error := false
const COL := [Color("#61d9cb"), Color("#f19276")]
const KEYMAP := [[KEY_A, KEY_D, KEY_F, KEY_W, KEY_G], [KEY_LEFT, KEY_RIGHT, KEY_K, KEY_UP, KEY_L]]
const BUTTONS := [JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_RIGHT, JOY_BUTTON_X, JOY_BUTTON_A, JOY_BUTTON_RIGHT_SHOULDER]

func _ready() -> void:
	if not ClassDB.class_exists("CombatBridge"):
		push_error("Native combat extension unavailable. Build bridge first.")
		get_tree().quit(1)
		return
	core = ClassDB.instantiate("CombatBridge")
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
	snapshot = core.snapshot()
	queue_redraw()

func input_bits(player: int) -> int:
	var bits := 0
	var devices := Input.get_connected_joypads()
	for i in range(5):
		if Input.is_physical_key_pressed(KEYMAP[player][i]):
			bits |= 1 << i
		if player < devices.size() and Input.is_joy_button_pressed(devices[player], BUTTONS[i]):
			bits |= 1 << i
	if player < devices.size():
		var axis := Input.get_joy_axis(devices[player], JOY_AXIS_LEFT_X)
		if axis < -0.25: bits |= 1
		if axis > 0.25: bits |= 2
	return bits

func _physics_process(_dt: float) -> void:
	if core == null or paused: return
	var local := input_bits(0)
	if not core.step(local, local if direct_link else input_bits(1)):
		simulation_error = true
		paused = true
	snapshot = core.snapshot()
	queue_redraw()

func _unhandled_key_input(event: InputEvent) -> void:
	if core == null or direct_link or not event.is_pressed() or event.is_echo(): return
	if event.physical_keycode == KEY_R:
		core.reset()
		simulation_error = false
		paused = false
		snapshot = core.snapshot()
		queue_redraw()
	elif event.physical_keycode == KEY_T:
		latency_lab = not latency_lab
		core.set_latency_lab(latency_lab)
		simulation_error = false
		paused = false
		snapshot = core.snapshot()
		queue_redraw()
	elif event.physical_keycode == KEY_ESCAPE:
		paused = not paused
		queue_redraw()

func _draw() -> void:
	var font := ThemeDB.fallback_font
	draw_rect(Rect2(0,0,1280,720), Color("#101b2c"))
	for x in range(80, 1201, 80):
		draw_line(Vector2(x, 180), Vector2(x, 560), Color("#25384a"), 1)
	draw_rect(Rect2(70, 560, 1140, 100), Color("#182b38"))
	draw_line(Vector2(70,560), Vector2(1210,560), Color("#89aab6"), 2)
	draw_string(font, Vector2(64,42), "ZERO FRAME / COMBAT LAB", HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color("#c6d9e3"))
	if snapshot.size() != 12: return
	for i in range(2):
		var base := 2 + i * 5
		var hp := snapshot[base+2]
		var pos := Vector2(640+snapshot[base]*0.55,560-snapshot[base+1]*0.85)
		var barx := 64 if i == 0 else 746
		draw_rect(Rect2(barx,68,470,18), Color("#354556"))
		draw_rect(Rect2(barx,68,470*hp/1000.0,18), COL[i])
		draw_string(font,Vector2(barx,110),"P%d   HP %d  |  attack frame %d" % [i+1,hp,snapshot[base+3]],0,-1,18,COL[i])
		draw_rect(Rect2(pos-Vector2(14,80),Vector2(28,80)),COL[i])
		draw_circle(pos-Vector2(0,94),14,COL[i])
		draw_line(pos-Vector2(0,62),pos+Vector2(snapshot[base+4]*24,-48),Color.WHITE,4)
		if snapshot[base+3] == 4:
			draw_rect(Rect2(pos.x+(0 if snapshot[base+4]>0 else -66),pos.y-68,66,34),Color(1,0.8,0.25,0.45))
	draw_string(font,Vector2(610,110),str(ceili(snapshot[1]/60.0)),0,-1,34,Color.WHITE)
	var controls := "P1 A/D W F G     P2 arrows K L     Pads: d-pad/stick, A jump, X attack, RB guard     R reset"
	if direct_link: controls = "Local fighter: A/D W F G or first gamepad  •  Exit both clients to restart"
	draw_string(font,Vector2(64,687),controls,0,-1,17,Color("#aabdc8"))
	var stats: PackedInt64Array = core.rollback_stats()
	var mode_text := "LOCAL • T: simulated latency (resets)"
	if latency_lab:
		mode_text = "SIMULATED LINK • frame %d | confirmed before %d | corrections %d | replayed %d | pending %d • T: local" % [stats[1],stats[2],stats[3],stats[4],stats[5]]
	if direct_link:
		var net: PackedInt64Array = core.net_stats()
		mode_text = "LOOPBACK P%d • %s | frame %d/%d | checked %d | rollback %d | unacked %d" % [net[1]+1,"READY" if net[0] else "WAITING",stats[1],net[7],net[5],stats[3],net[3]]
	draw_string(font,Vector2(64,150),mode_text,0,-1,17,Color("#aabdc8"))
	if paused or snapshot[1] == 0 or snapshot[4] == 0 or snapshot[9] == 0:
		var message := "ROUND OVER — R to reset"
		if direct_link: message = "ROUND OVER — exit both clients"
		if (latency_lab or direct_link) and stats[2] < snapshot[0]: message = "PREDICTED ROUND END"
		if paused: message = "PAUSED"
		if simulation_error:
			message = "SIMULATION ERROR — exit both clients" if direct_link else "SIMULATION ERROR — R to reset"
			if direct_link:
				var net: PackedInt64Array = core.net_stats()
				if net[9] == 1: message = "CONNECTION TIMEOUT — restart both clients"
				if net[9] == 2: message = "DESYNCHRONIZED — restart both clients"
		draw_string(font,Vector2(430,300),message,0,-1,28,Color.WHITE)
