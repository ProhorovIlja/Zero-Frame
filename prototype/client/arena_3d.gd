extends Node
## Presentation only: original procedural arena and articulated combat rigs.
## Every pose is rebuilt from the authoritative snapshot; no physics bodies,
## animation clocks, external assets or write access to the combat simulation.
const VIEW_SIZE := Vector2i(1280,720)
const X_UNIT := 0.01
const Y_UNIT := 0.015
const COLORS := [Color("#33d5c6"),Color("#f08e65")]
var viewport: SubViewport
var world: Node3D
var camera: Camera3D
var rigs: Array[Node3D] = []
var armor_materials: Array[Array] = []
var applied_appearance := PackedInt32Array([-1,-1])
var joints: Array[Dictionary] = []
var shadow_discs: Array[MeshInstance3D] = []
var last_tick := -1
const CombatFX = preload("res://combat_fx.gd")
var effects: Node3D
var mannequins: Array[Node3D] = []
var animators: Array[AnimationPlayer] = []
var mannequin_enabled := false

# Optional CC0 presentation. Authoritative positions, contacts and timing stay in Rust.
func enable_mannequin() -> bool:
	var path := "res://assets/UAL1_Standard.glb"
	var packed: PackedScene
	if ResourceLoader.exists(path):
		packed = load(path) as PackedScene
	if packed == null: return false
	for i in range(2):
		var model := packed.instantiate() as Node3D
		var players := model.find_children("*","AnimationPlayer",true,false)
		if players.is_empty():
			model.free()
			for m in mannequins: m.free()
			mannequins.clear()
			animators.clear()
			return false
		rigs[i].add_child(model)
		model.rotation.y = PI/2
		model.scale = Vector3.ONE*0.82
		for mesh in model.find_children("*","MeshInstance3D",true,false):
			mesh.material_override = material(COLORS[i],0.15)
		mannequins.append(model)
		animators.append(players[0] as AnimationPlayer)
		# Never allow imported animation to advance on its own.
		animators[i].callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	mannequin_enabled = false
	return true

func toggle_mannequin() -> void:
	if mannequins.size()==2: mannequin_enabled = not mannequin_enabled

func sample_mannequin(i:int,phase:int,move:int,age:int,total:int,crouched:bool,airborne:bool,vx:int,bits:int,tick:int) -> void:
	if mannequins.size()!=2: return
	var model := mannequins[i]
	var player := animators[i]
	# Use the original rig for moves without a matching source clip. This avoids
	# substituting a punch for a sweep/throw or obscuring the guard state.
	var supported := (phase in [0,1,2,3,4,8] and move in [0,1,2] and bits & 16 == 0)
	model.visible = mannequin_enabled and supported
	joints[i].rig.visible = not model.visible
	if not model.visible: return
	var clip := "Idle_Loop"
	var progress := -1.0
	if phase==8:
		clip="Death01"
		progress=1.0
	elif phase==4:
		clip="Hit_Chest"
		progress=0.35
	elif move==1 or move==2:
		clip="Punch_Jab" if move==1 else "Punch_Cross"
		progress=clampf(float(age)/maxi(total,1),0.0,1.0)
	elif airborne:
		clip="Jump_Loop"
	elif crouched:
		clip="Crouch_Idle_Loop" if vx==0 else "Crouch_Fwd_Loop"
	elif vx!=0:
		clip="Walk_Loop"
	if not player.has_animation(clip): clip = clip.trim_suffix("_Loop")
	if not player.has_animation(clip):
		model.visible = false
		joints[i].rig.visible = true
		return
	var duration := player.get_animation(clip).length
	var time := fmod(float(tick)/60.0,duration) if progress<0.0 else duration*progress
	if player.assigned_animation != clip:
		player.play(clip)
	player.seek(time,true)


func _ready() -> void:
	viewport = SubViewport.new()
	viewport.name = "ArenaViewport"
	viewport.size = VIEW_SIZE
	viewport.own_world_3d = true
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	viewport.msaa_3d = Viewport.MSAA_2X
	add_child(viewport)
	world = Node3D.new()
	world.name = "ArenaWorld"
	viewport.add_child(world)
	var environment := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("#101d27")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("#a4bacc")
	env.ambient_light_energy = 0.65
	environment.environment = env
	world.add_child(environment)
	light("Key",Vector3(-38,-30,0),Color("#fff0d6"),1.4,true)
	light("Rim",Vector3(-25,145,0),Color("#75bbf7"),0.95,false)
	light("Fill",Vector3(-20,55,0),Color("#6c8c9c"),0.45,false)
	build_arena()
	for i in range(2):
		build_fighter(i)
	effects = CombatFX.new()
	world.add_child(effects)
	camera = Camera3D.new()
	camera.name = "CombatCamera"
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.near = 0.1
	camera.far = 80.0
	world.add_child(camera)
	camera.current = true
	update_camera(-1,1)

func material(color: Color, metallic: float = 0.0, emission: float = 0.0) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.metallic = metallic
	m.roughness = 0.55
	if emission > 0.0:
		m.emission_enabled = true
		m.emission = color
		m.emission_energy_multiplier = emission
	return m

func box(parent: Node3D, label: String, dimensions: Vector3, pos: Vector3, mat: Material) -> MeshInstance3D:
	var mesh := BoxMesh.new()
	mesh.size = dimensions
	var instance := MeshInstance3D.new()
	instance.name = label
	instance.mesh = mesh
	instance.material_override = mat
	parent.add_child(instance)
	instance.position = pos
	return instance

func cylinder(parent: Node3D, label: String, radius: float, top: float, height: float, pos: Vector3, mat: Material, sides: int = 8) -> MeshInstance3D:
	var mesh := CylinderMesh.new()
	mesh.top_radius = top
	mesh.bottom_radius = radius
	mesh.height = height
	mesh.radial_segments = sides
	mesh.rings = 1
	var instance := MeshInstance3D.new()
	instance.name = label
	instance.mesh = mesh
	instance.material_override = mat
	parent.add_child(instance)
	instance.position = pos
	return instance

func pivot(parent: Node3D, label: String, pos: Vector3) -> Node3D:
	var joint := Node3D.new()
	joint.name = label
	parent.add_child(joint)
	joint.position = pos
	return joint

func light(label: String, angles: Vector3, color: Color, energy: float, shadow: bool) -> void:
	var l := DirectionalLight3D.new()
	l.name = label
	l.rotation_degrees = angles
	l.light_color = color
	l.light_energy = energy
	l.shadow_enabled = shadow
	world.add_child(l)

func build_arena() -> void:
	var steel := material(Color("#324551"),0.45)
	var dark := material(Color("#182830"),0.2)
	var concrete := material(Color("#293a43"))
	var trim := material(Color("#74b5b4"),0.25,0.28)
	var warm := material(Color("#db9d57"),0.25,0.3)
	box(world,"Foundation",Vector3(24,0.5,6.6),Vector3(0,-0.26,0),dark)
	box(world,"CombatDeck",Vector3(21,0.12,3.2),Vector3(0,-0.06,0),steel)
	for i in range(-10,11):
		box(world,"DeckSeam",Vector3(0.018,0.014,3.1),Vector3(i,0.007,0),dark)
		if i % 2 == 0:
			box(world,"RangeMark",Vector3(0.04,0.02,0.34),Vector3(i,0.012,1.35),trim)
	for z in [-1.6,1.6]:
		box(world,"DeckEdge",Vector3(21,0.05,0.055),Vector3(0,-0.025,z),trim)
	for x in [-10.0,10.0]:
		box(world,"LimitMark",Vector3(0.055,0.022,3.05),Vector3(x,0.013,0),warm)
	# Original industrial test chamber: recessed structure, alternating buttresses
	# and light strips rather than any third-party level or texture.
	box(world,"Backdrop",Vector3(34,8,0.4),Vector3(0,3.5,-4.8),dark)
	for i in range(-5,6):
		var x := i*2.7
		box(world,"WallPanel",Vector3(2.48,4.7,0.12),Vector3(x,2.4,-4.5),concrete)
		box(world,"Pillar",Vector3(0.18,7.0,0.45),Vector3(x-1.3,3.0,-4.25),steel)
		box(world,"PanelLight",Vector3(1.75,0.035,0.06),Vector3(x,3.8,-4.35),trim)
		box(world,"BaseLight",Vector3(1.6,0.035,0.06),Vector3(x,0.6,-4.35),warm)
	box(world,"RearRail",Vector3(26,0.11,0.14),Vector3(0,0.85,-2.8),steel)
	for i in range(-10,11,2):
		box(world,"RailPost",Vector3(0.09,0.86,0.09),Vector3(i,0.43,-2.8),steel)

func build_fighter(player: int) -> void:
	var primary := material(COLORS[player],0.42)
	var shell := material(Color("#23343e"),0.55)
	var joint_mat := material(Color("#111c23"),0.18)
	var face := material(COLORS[player].lightened(0.28),0.15,0.8)
	armor_materials.append([primary,shell,face])
	var root := pivot(world,"Fighter%d" % (player+1),Vector3.ZERO)
	var rig := pivot(root,"Pelvis",Vector3(0,0.66,0))
	var torso := pivot(rig,"Torso",Vector3.ZERO)
	box(rig,"HipArmor",Vector3(0.25,0.18,0.38),Vector3(0,0.02,0),shell)
	cylinder(torso,"Chest",0.23,0.29,0.39,Vector3(0,0.27,0),primary)
	box(torso,"ChestPlate",Vector3(0.13,0.22,0.40),Vector3(0.16,0.28,0),shell)
	box(torso,"ChestCore",Vector3(0.035,0.09,0.14),Vector3(0.24,0.30,0),face)
	cylinder(torso,"Collar",0.12,0.13,0.095,Vector3(0,0.50,0),joint_mat)
	var head := pivot(torso,"Head",Vector3(0,0.67,0))
	box(head,"Helmet",Vector3(0.28,0.27,0.27),Vector3.ZERO,shell)
	box(head,"HelmetCrown",Vector3(0.23,0.085,0.24),Vector3(-0.02,0.13,0),primary)
	box(head,"Visor",Vector3(0.06,0.085,0.235),Vector3(0.15,0.035,0),face)
	var arms: Array[Node3D] = []
	var elbows: Array[Node3D] = []
	var legs: Array[Node3D] = []
	var knees: Array[Node3D] = []
	for side in [-1,1]:
		var arm := pivot(torso,"Shoulder%d" % side,Vector3(0,0.39,side*0.28))
		cylinder(arm,"ShoulderPad",0.115,0.14,0.16,Vector3(0,-0.035,0),primary)
		box(arm,"UpperArm",Vector3(0.14,0.21,0.15),Vector3(0,-0.17,0),shell)
		var elbow := pivot(arm,"Elbow",Vector3(0,-0.27,0))
		cylinder(elbow,"ElbowJoint",0.085,0.085,0.085,Vector3.ZERO,joint_mat)
		box(elbow,"Gauntlet",Vector3(0.17,0.20,0.19),Vector3(0,-0.13,0),primary)
		box(elbow,"Fist",Vector3(0.17,0.10,0.17),Vector3(0,-0.27,0),shell)
		arms.append(arm)
		elbows.append(elbow)
		var leg := pivot(rig,"Hip%d" % side,Vector3(0,-0.04,side*0.13))
		box(leg,"Thigh",Vector3(0.19,0.26,0.19),Vector3(0,-0.13,0),shell)
		var knee := pivot(leg,"Knee",Vector3(0,-0.28,0))
		box(knee,"KneeArmor",Vector3(0.17,0.14,0.17),Vector3(0,-0.01,0),primary)
		box(knee,"Shin",Vector3(0.18,0.22,0.18),Vector3(0,-0.16,0),shell)
		box(knee,"Boot",Vector3(0.32,0.11,0.21),Vector3(0.065,-0.28,0),primary)
		legs.append(leg)
		knees.append(knee)
	rigs.append(root)
	joints.append({"rig":rig,"torso":torso,"head":head,"arms":arms,"elbows":elbows,"legs":legs,"knees":knees})
	var disc := cylinder(world,"ContactShadow",0.30,0.30,0.006,Vector3.ZERO,material(Color("#14262b")),20)
	shadow_discs.append(disc)

func world_point(x: float, y: float) -> Vector3:
	return Vector3(x*X_UNIT,y*Y_UNIT,0)

func project(x: float, y: float) -> Vector2:
	return camera.unproject_position(world_point(x,y))

func update_camera(a: float,b: float,peak: float = 0.0) -> void:
	var gap := absf(a-b)
	camera.size = clampf(maxf((gap+4.0)*9.0/16.0,peak*2.1),5.3,12.8)
	var half_width := camera.size*16.0/18.0
	var center_limit := maxf(0.0,10.6-half_width)
	var target := Vector3(clampf((a+b)*0.5,-center_limit,center_limit),camera.size*0.245,0)
	camera.position = target+Vector3(0,3.8,18)
	camera.look_at(target,Vector3.UP)

func set_enabled(value: bool) -> void:
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS if value else SubViewport.UPDATE_DISABLED

func set_fx_enabled(value: bool) -> void:
	effects.set_enabled(value)

func apply_appearance(core: Object,player: int,id: int) -> void:
	if applied_appearance[player] == id: return
	var colors: PackedInt32Array = core.appearance_colors(id)
	if colors.size() != 3: return
	var primary := Color.hex((colors[0]<<8)|255)
	var shell := Color.hex((colors[1]<<8)|255)
	var visor := primary.lightened(0.28) if colors[2] == 0 else Color.hex((colors[2]<<8)|255)
	var mats := armor_materials[player]
	mats[0].albedo_color = primary
	mats[1].albedo_color = shell
	mats[2].albedo_color = visor
	mats[2].emission = visor
	applied_appearance[player] = id

func sync(core: Object) -> void:
	var snap: PackedInt32Array = core.snapshot()
	var frames: PackedInt32Array = core.frame_data()
	var motion: PackedInt32Array = core.movement_data()
	var crouch: PackedInt32Array = core.crouch_status()
	var profiles: PackedInt32Array = core.fighter_profiles()
	var appearances: PackedInt32Array = core.fighter_appearances()
	last_tick = snap[0]
	# Widen the shot vertically when a fighter jumps; the HUD remains fixed.
	var top := maxf(snap[3],snap[8])*Y_UNIT+1.65
	update_camera(snap[2]*X_UNIT,snap[7]*X_UNIT,top)
	for i in range(2):
		apply_appearance(core,i,appearances[i])
		var base := 2+i*5
		var fb := 4+i*8
		var profile: PackedInt32Array = core.profile_info(profiles[i])
		var scale_factor := profile[8]*0.01
		var facing := snap[base+4]
		var root := rigs[i]
		root.position = world_point(snap[base],snap[base+1])
		root.rotation = Vector3(0,0 if facing > 0 else PI,0)
		root.scale = Vector3.ONE*scale_factor
		shadow_discs[i].position = world_point(snap[base],0)+Vector3(0,0.017,0)
		shadow_discs[i].scale = Vector3(scale_factor,1,scale_factor)
		pose(i,frames[i*2+1],frames[fb],snap[base+3],frames[fb+6],frames[fb+7],crouch[i]!=0,snap[base+1]>0,motion[i*7]*facing,motion[i*7+1],snap[base],core.active_move_id(i),frames[i*2])

		sample_mannequin(i,frames[i*2+1],frames[fb],snap[base+3],frames[fb+7],crouch[i]!=0,snap[base+1]>0,motion[i*7],frames[i*2],snap[0])

	effects.sync(core)

func pose(i: int,phase: int,move: int,age: int,active: int,total: int,crouched: bool,airborne: bool,vx: int,dash: int,x: int,move_id: int,bits: int) -> void:
	var j := joints[i]
	var rig: Node3D = j.rig
	var torso: Node3D = j.torso
	var head: Node3D = j.head
	var arms: Array[Node3D] = j.arms
	var elbows: Array[Node3D] = j.elbows
	var legs: Array[Node3D] = j.legs
	var knees: Array[Node3D] = j.knees
	# Reset every joint before applying the current sample (rollback/seek safe).
	rig.position = Vector3(0,0.66,0)
	rig.rotation = Vector3.ZERO
	torso.rotation = Vector3.ZERO
	head.rotation = Vector3.ZERO
	for side in range(2):
		arms[side].rotation = Vector3(0,0,0.30 if side == 0 else 0.55)
		elbows[side].rotation = Vector3(0,0,0.95)
		legs[side].rotation = Vector3(0,0,-0.15 if side == 0 else 0.15)
		knees[side].rotation = Vector3(0,0,-0.12)
	if phase == 8: # knockdown
		rig.position.y = 0.18
		rig.rotation.z = -PI/2
		for side in range(2):
			arms[side].rotation.z = 0.0
			elbows[side].rotation.z = 0.0
			legs[side].rotation.z = 0.0
			knees[side].rotation.z = 0.0
		return
	if phase == 9 or crouched:
		rig.position.y = 0.40
		torso.rotation.z = -0.25
		for side in range(2):
			legs[side].rotation.z = 0.85
			knees[side].rotation.z = -1.35
	if phase in [4,6,7,10,11,14]: # stun / throw aftermath
		torso.rotation.z = 0.35
		head.rotation.z = 0.18
		arms[0].rotation.z = -0.3
		arms[1].rotation.z = 0.1
		return
	if phase == 5 or move == 4 or (phase == 0 and bits & 16 != 0): # guard / parry
		arms[0].rotation.z = 1.35
		arms[1].rotation.z = 1.15
		elbows[0].rotation.z = 0.85
		elbows[1].rotation.z = 1.0
		return
	if phase in [12,13]: # combo escape
		arms[0].rotation.z = 1.35
		arms[1].rotation.z = 1.40
		elbows[0].rotation.z = 0.05
		elbows[1].rotation.z = 0.05
		return
	if airborne:
		legs[0].rotation.z = 0.75
		legs[1].rotation.z = 0.25
		knees[0].rotation.z = -0.85
		knees[1].rotation.z = -0.65
	if dash != 0:
		torso.rotation.z = -0.40 if vx >= 0 else 0.30
		arms[0].rotation.z = -0.5
		arms[1].rotation.z = 0.9
		legs[0].rotation.z = 0.65
		legs[1].rotation.z = -0.55
		return
	if move == 0:
		if vx != 0 and not airborne and not crouched:
			var stride := sin(float(x)*0.11)*0.55
			legs[0].rotation.z = stride
			legs[1].rotation.z = -stride
			arms[0].rotation.z += -stride*0.6
			arms[1].rotation.z += stride*0.6
		return
	# Piecewise motion derived solely from authoritative action age.
	var progress := clampf(float(age)/maxf(1.0,float(active)),0.0,1.0)
	var recovery := clampf(float(total-age)/maxf(1.0,float(total-active)),0.0,1.0)
	var effort := minf(progress,recovery) if phase != 2 else 1.0
	if move in [3,7,10] and move_id != 12: # lower kick, sweep, turning kick
		var kick_angle := 1.9 if move == 10 else 1.1
		legs[1].rotation.z = lerpf(legs[1].rotation.z,kick_angle,effort)
		knees[1].rotation.z = lerpf(knees[1].rotation.z,-0.12,effort)
		torso.rotation.z = effort*0.22
	elif move == 2: # overhead hammer
		arms[1].rotation.z = lerpf(2.6,1.4,progress) if phase == 1 else lerpf(0.55,1.4,effort)
		elbows[1].rotation.z = 0.15
	elif move == 5: # throw
		for side in range(2):
			arms[side].rotation.z = lerpf(0.5,1.4,effort)
			elbows[side].rotation.z = lerpf(0.95,0.15,effort)
	elif move == 6: # dodge
		torso.rotation.z = 0.55*effort
		rig.position.y = 0.58
	else: # jab / forward palm / ground palm
		torso.rotation.z = -0.18*effort
		arms[1].rotation.z = lerpf(0.55,1.55 if move != 8 else 0.85,effort)
		elbows[1].rotation.z = lerpf(0.95,0.04,effort)
		if move == 8:
			rig.position.y = 0.38
			legs[0].rotation.z = 0.7
			legs[1].rotation.z = 0.7
			knees[0].rotation.z = -1.2
			knees[1].rotation.z = -1.2
