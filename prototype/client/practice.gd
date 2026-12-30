extends Node2D
const PracticeAudio = preload("res://practice_audio.gd")
const Arena3D = preload("res://arena_3d.gd")
const BOT_NAMES := ["Idle", "Standing guard", "Low guard", "Repeat attack", "Sparring"]
const PHASES := ["Ready","Startup","Active","Recovery","Hitstun","Blockstun","Parried","Grabbed","Down","Wakeup","Throw recovery","Throw break","Escape startup","Escape recovery","Escape recoil"]
const RESULTS := ["—","Hit","Blocked","Parried","Parry success","Grab pending","Throw hit","Throw broken","Dodged","Dodge success","Ground hit","Escape start","Escape success","Escape blocked","Escape whiff","Escape interrupted","Escape recoil"]
const COL := [Color("#61d9cb"),Color("#f19276")]
const KEYS := [KEY_A,KEY_D,KEY_F,KEY_W,KEY_G,KEY_E,KEY_S]
const PAD := [JOY_BUTTON_DPAD_LEFT,JOY_BUTTON_DPAD_RIGHT,JOY_BUTTON_X,JOY_BUTTON_A,JOY_BUTTON_RIGHT_SHOULDER,JOY_BUTTON_Y,JOY_BUTTON_B]
var core: Object
var arena: Node
var audio: Node
var paused := false
var boxes := false
var modern := false
var bot := 0
var failed := false
var last_pad := 0

func _ready() -> void:
	if not ClassDB.class_exists("CombatBridge"):
		push_error("Native combat extension missing. Build the bridge first.")
		return
	core = ClassDB.instantiate("CombatBridge")
	if not core.begin_practice():
		push_error("Could not start training")
		core = null
		return
	arena = Arena3D.new()
	add_child(arena)
	arena.enable_mannequin()
	audio = PracticeAudio.new()
	add_child(audio)
	queue_redraw()

func input_bits() -> int:
	var bits := 0
	var pads := Input.get_connected_joypads()
	for i in range(7):
		if Input.is_physical_key_pressed(KEYS[i]) or (not pads.is_empty() and Input.is_joy_button_pressed(pads[0],PAD[i])):
			bits |= 1 << i
	if not pads.is_empty():
		var x := Input.get_joy_axis(pads[0],JOY_AXIS_LEFT_X)
		if x < -0.25: bits |= 1
		if x > 0.25: bits |= 2
		if Input.get_joy_axis(pads[0],JOY_AXIS_LEFT_Y)>0.25: bits |= 64
	if modern and (Input.is_physical_key_pressed(KEY_Q) or (not pads.is_empty() and Input.is_joy_button_pressed(pads[0],JOY_BUTTON_LEFT_SHOULDER))): bits |= 128
	return bits

func advance_frame() -> void:
	if not core.step(input_bits(),0):
		failed = true
		paused = true
	audio.sync(core)
	queue_redraw()

func _physics_process(_dt: float) -> void:
	if core == null: return
	var pads := Input.get_connected_joypads()
	var pad := 0
	if not pads.is_empty():
		if Input.is_joy_button_pressed(pads[0],JOY_BUTTON_START): pad |= 1
		if Input.is_joy_button_pressed(pads[0],JOY_BUTTON_BACK): pad |= 2
		if Input.is_joy_button_pressed(pads[0],JOY_BUTTON_RIGHT_STICK): pad |= 4
	var edge := pad & ~last_pad
	last_pad = pad
	if edge & 1: paused = not paused
	if edge & 2:
		core.reset()
		audio.sync(core)
	if edge & 4: select_bot((bot+1)%BOT_NAMES.size())
	if not paused: advance_frame()
	else: queue_redraw()

func select_bot(id: int) -> void:
	if core.practice_set_bot(id): bot = id
	queue_redraw()

func _unhandled_key_input(event: InputEvent) -> void:
	if core == null or not event is InputEventKey or not event.pressed or event.echo: return
	match event.physical_keycode:
		KEY_1,KEY_2,KEY_3,KEY_4,KEY_5: select_bot(event.physical_keycode-KEY_1)
		KEY_R:
			core.reset()
			audio.sync(core)
		KEY_ESCAPE: paused = not paused
		KEY_PERIOD:
			if paused: advance_frame()
		KEY_H: boxes = not boxes
		KEY_M:
			modern = not modern
			core.practice_set_modern(modern)
			audio.sync(core)
		KEY_Z: arena.toggle_mannequin()
		KEY_V: audio.toggle_mute()
	queue_redraw()

func line_label(at: Vector2, value: String, size: int = 18, color: Color = Color("#d6e5ec")) -> void:
	draw_string(ThemeDB.fallback_font,at,value,HORIZONTAL_ALIGNMENT_LEFT,-1,size,color)

func _draw() -> void:
	draw_rect(Rect2(0,0,1280,720),Color("#101b2c"))
	if core == null:
		line_label(Vector2(50,90),"Training unavailable: build native extension first.",26)
		return
	arena.sync(core)
	draw_texture_rect(arena.viewport.get_texture(),Rect2(0,0,1280,720),false)
	draw_rect(Rect2(0,0,1280,132),Color("#101b2c"))
	draw_rect(Rect2(0,578,1280,142),Color("#101b2c"))
	var snap: PackedInt32Array = core.snapshot()
	var frames: PackedInt32Array = core.frame_data()
	line_label(Vector2(48,30),"ZERO FRAME / FREE TRAINING",20)
	line_label(Vector2(605,82),"∞",42)
	for i in range(2):
		var b := 2+5*i
		var fb := 4+i*8
		var x := 48 if i == 0 else 770
		var hp := snap[b+2]
		draw_rect(Rect2(x,46,462,20),Color("#354556"))
		draw_rect(Rect2(x,46,462*hp/1000.0,20),COL[i])
		line_label(Vector2(x,89),"%s  %d / 1000  •  %s" % ["YOU" if i==0 else "BOT",hp,PHASES[frames[i*2+1]]],19,COL[i])
		line_label(Vector2(x,115),"Last: %s  |  Received combo: %d hits / %d damage" % [RESULTS[frames[fb+2]],frames[fb+3],frames[fb+4]],15)
	if boxes:
		var volumes: PackedInt32Array = core.collision_boxes()
		for j in range(0,volumes.size(),6):
			var upper: Vector2 = arena.project(volumes[j+2],volumes[j+5])
			var lower: Vector2 = arena.project(volumes[j+4],volumes[j+3])
			var rect := Rect2(upper,lower-upper).abs()
			var c := Color("#61d9cb") if volumes[j+1]==0 else (Color("#ffd15c") if volumes[j+1]==1 else Color("#b0a7a0"))
			draw_rect(rect,Color(c,0.12))
			draw_rect(rect,c,false,2)
	if paused: line_label(Vector2(540,160),"PAUSED • . frame step",22)
	if failed: line_label(Vector2(500,190),"Input error — reset",20,Color.RED)
	line_label(Vector2(48,607),"BOT: %s  |  1 Idle  2 Stand guard  3 Low guard  4 Attack  5 Sparring" % BOT_NAMES[bot],20,COL[1])
	line_label(Vector2(48,634),"A/D move  •  W jump  •  S crouch  •  F light  •  E heavy  •  G guard  •  double-tap dash",18)
	line_label(Vector2(48,659),"Guard + Light/Heavy/Jump: parry/throw/dodge  •  Crouch+Heavy: sweep  •  Light+Heavy: ground strike",16)
	line_label(Vector2(48,684),"R reset  •  Esc pause  •  . step  •  H boxes  •  Z preview  •  V mute  •  M %s  •  Gamepad supported" % ("Modern (Q special)" if modern else "Classic"),16)
	line_label(Vector2(48,706),"Endless timer / automatic health refill / equal fighter geometry",14,Color("#91aab8"))
