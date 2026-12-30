extends Node
## Training-only audio. Exactly one sample per new impact lane per tick.
const CLIPS := ["res://assets/punch.ogg","res://assets/metal.ogg","res://assets/soft.ogg"]
var samples: Array[AudioStream] = []
var voices: Array[AudioStreamPlayer] = []
var muted := false
var last_tick := -1
var triggered := 0

func _ready() -> void:
	for path in CLIPS:
		var sample: AudioStream = load(path) if ResourceLoader.exists(path) else null
		samples.append(sample)
	for i in range(4):
		var voice := AudioStreamPlayer.new()
		voice.volume_db = -10.0
		add_child(voice)
		voices.append(voice)

func sync(core: Object) -> void:
	var tick: int = core.snapshot()[0]
	if tick==last_tick: return
	if tick<last_tick:
		for voice in voices: voice.stop()
	last_tick=tick
	var events: PackedInt32Array = core.impact_data()
	for i in range(4):
		var base := i*6
		if events[base+1]!=0: continue
		var kind := events[base]
		var clip := -1
		match kind:
			1,6,10: clip=0 # Hit, throw hit, ground strike
			2,3,7,13: clip=1 # Guard, parry, throw break, blocked escape
			12: clip=2 # Escape success
		if clip<0 or muted or samples[clip]==null: continue
		var voice := voices[i]
		voice.stream=samples[clip]
		voice.play()
		triggered+=1

func toggle_mute() -> void:
	muted=not muted
	if muted:
		for voice in voices: voice.stop()

func _exit_tree() -> void:
	for voice in voices:
		voice.stop()
		voice.stream=null
	samples.clear()
