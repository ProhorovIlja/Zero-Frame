extends Node3D
## Fixed-size procedural mesh pool. No timers, particles with hidden clocks,
## random state, node creation per frame, or writes to authoritative state.
const LANES := 4
const RAYS := 8
const COLORS := [Color("#33d5c6"),Color("#f08e65")]
var bursts: Array[Node3D] = []
var rings: Array[MeshInstance3D] = []
var shards: Array[Array] = []
var mats: Array[StandardMaterial3D] = []
var trails: Array[Node3D] = []
var enabled := true

static func tint(kind: int) -> Color:
	match kind:
		1,10: return Color("#ffc85b") # hit / ground hit
		2,13: return Color("#72b8ff") # block / escape blocked
		3: return Color("#fff1ac") # parry
		8: return Color("#a6c8d1") # dodge
		5: return Color("#ff9d67") # grab pending
		6: return Color("#ff7651") # throw hit
		7: return Color("#a2e8ff") # throw break
		12: return Color("#8cf3cf") # escape success
		14: return Color("#b5a9ca") # escape whiff
		_: return Color.WHITE

func fx_material(color: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.albedo_color = color
	return m

func mesh(parent: Node3D, shape: Mesh, mat: Material) -> MeshInstance3D:
	var item := MeshInstance3D.new()
	item.mesh = shape
	item.material_override = mat
	item.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(item)
	return item

func _ready() -> void:
	var torus := TorusMesh.new()
	torus.inner_radius = 0.13
	torus.outer_radius = 0.17
	torus.rings = 24
	torus.ring_segments = 8
	var spark := BoxMesh.new()
	spark.size = Vector3(0.20,0.026,0.025)
	for i in range(LANES):
		var burst := Node3D.new()
		burst.name = "ImpactLane%d" % i
		add_child(burst)
		burst.visible = false
		bursts.append(burst)
		var m := fx_material(Color.WHITE)
		mats.append(m)
		var ring := mesh(burst,torus,m)
		ring.rotation.x = PI/2
		rings.append(ring)
		var row: Array[MeshInstance3D] = []
		for j in range(RAYS):
			row.append(mesh(burst,spark,m))
		shards.append(row)
	var streak := BoxMesh.new()
	streak.size = Vector3(0.55,0.035,0.025)
	for i in range(2):
		var trail := Node3D.new()
		trail.name = "MotionTrail%d" % i
		add_child(trail)
		trail.visible = false
		var m := fx_material(Color(COLORS[i],0.62))
		for j in range(3):
			var item := mesh(trail,streak,m)
			item.position = Vector3(-0.15*j,0.16*j,0.04*j)
			item.scale.x = 1.0-0.18*j
		trails.append(trail)

func set_enabled(value: bool) -> void:
	enabled = value
	if not value:
		for lane in bursts: lane.visible = false
		for trail in trails: trail.visible = false

func sync(core: Object) -> void:
	if not enabled: return
	var events: PackedInt32Array = core.impact_data()
	var state: PackedInt32Array = core.snapshot()
	var motion: PackedInt32Array = core.movement_data()
	var frames: PackedInt32Array = core.frame_data()
	for i in range(LANES):
		var base := i*6
		var kind := events[base]
		var burst := bursts[i]
		burst.visible = kind != 0
		if kind == 0: continue
		var age := float(events[base+1])/maxf(1.0,float(events[base+5]))
		var face := float(events[base+4])
		var color := tint(kind)
		color.a = 1.0-age
		mats[i].albedo_color = color
		burst.position = Vector3(events[base+2]*0.01,events[base+3]*0.015,0.40+i*0.015)
		var radius := 0.12+age*0.55
		rings[i].scale = Vector3.ONE*(0.8+2.6*age)
		for j in range(RAYS):
			var angle := TAU*float(j)/RAYS+float(kind)*0.17
			var dir := Vector2(cos(angle)*face,sin(angle))
			var item: MeshInstance3D = shards[i][j]
			item.position = Vector3(dir.x*radius,dir.y*radius,0)
			item.rotation.z = atan2(dir.y,dir.x)
			item.scale.x = maxf(0.25,1.0-age)
	for i in range(2):
		var base := i*7
		var pos := 2+i*5
		var direction := motion[base+3]
		# Current dash or special active phase: no invented history.
		var special := frames[4+i*8] in [9,10] and frames[i*2+1] == 2
		var trail := trails[i]
		trail.visible = motion[base+1] != 0 or special
		if not trail.visible: continue
		if special: direction = state[pos+4]
		trail.position = Vector3(state[pos]*0.01-direction*0.32,state[pos+1]*0.015+(0.76 if special else 0.35),0.38)
		trail.rotation.y = 0.0 if direction > 0 else PI
