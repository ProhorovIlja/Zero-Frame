extends SceneTree
func _initialize() -> void:
	call_deferred("run")
func check(ok:bool,message:String)->bool:
	if not ok:
		push_error(message)
		quit(1)
	return ok
func run()->void:
	var scene: Node = load("res://practice.tscn").instantiate()
	root.add_child(scene)
	scene.set_physics_process(false)
	var core: Object = scene.core
	if not check(core!=null,"Missing practice bridge"): return
	if not check(core.rollback_stats()[0]==3,"Practice mode not active"): return
	if not check(not core.start_set(3) and not core.start_loopback(12345,12346,1,0),"Practice mode isolation"): return
	core.set_latency_lab(true)
	if not check(core.rollback_stats()[0]==3,"Practice mode switched"): return
	if not check(core.practice_set_bot(2) and core.step(0,255) and core.practice_status()[1]==80,"Guard or input isolation"): return
	if not check(not core.step(128,0),"Classic accepted special"): return
	if not check(core.practice_set_modern(true) and core.step(128,0),"Modern rejected special"): return
	if not check(core.practice_set_modern(false),"Classic reset"): return
	core.practice_set_bot(3)
	var damaged := false
	for i in range(400):
		core.step(0,0)
		scene.arena.sync(core)
		if core.snapshot()[4]<1000:
			damaged=true
			break
	if not check(damaged,"Bot could not hit player"):return
	core.practice_set_bot(0)
	for i in range(250): core.step(0,0)
	if not check(core.snapshot()[4]==1000,"Health did not refill"):return
	core.reset()
	scene.arena.sync(core)
	if ResourceLoader.exists("res://assets/UAL1_Standard.glb"):
		if not check(scene.arena.mannequins.size()==2,"CC0 rig did not instantiate"):return
		if not check(scene.arena.animators[0].has_animation("Punch_Jab"),"Missing punch clip"):return
		scene.arena.toggle_mannequin()
		scene.arena.sync(core)
		if not check(scene.arena.mannequins[0].visible and scene.arena.animators[0].assigned_animation in ["Idle","Idle_Loop"],"Preview sampling failed"):return
		print("CC0_MANNEQUIN=PASS")
	else:
		print("CC0_MANNEQUIN=OPTIONAL_NOT_INSTALLED")
	print("PRACTICE_SMOKE=PASS")
	scene.queue_free()
	await process_frame
	quit()
