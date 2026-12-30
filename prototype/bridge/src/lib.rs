//! Godot presentation boundary. Rust owns authoritative combat state.
use godot::prelude::*;
use zero_frame_core::matchplay::{self,MatchSet};
use zero_frame_core::{State,appearance::{self,Appearance},profiles::{self,Profile},controls::{self,Style}, moveset::{self,Moveset}, peer::LatencyLab, training::{Lab,DummyMode}, transport::{LoopbackLink,Error as NetError}};

use zero_frame_core::practice::{Practice,BotMode};

enum Mode { Practice(Practice), Local(Lab), Simulated(LatencyLab), Direct(LoopbackLink) }
impl Mode {
    fn new(simulated: bool,pair:[Moveset;2],styles:[Style;2],profiles:[Profile;2],appearance:[Appearance;2]) -> Self {
        if simulated { Self::Simulated(LatencyLab::new(State::with_appearance(pair,styles,profiles,appearance))) }
        else { Self::Local(Lab::with_appearance(pair,styles,profiles,appearance)) }
    }
    fn state(&self) -> State {
        match self { Self::Practice(p)=>p.state(), Self::Local(s) => s.state(), Self::Simulated(l) => l.peer().state(), Self::Direct(l) => l.endpoint().peer().state() }
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct CombatBridge {
    base: Base<RefCounted>,
    mode: Mode,
    match_set: Option<MatchSet>,
}

#[godot_api]
impl IRefCounted for CombatBridge {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base, match_set:None, mode: Mode::new(false,[Moveset::default();2],[Style::Classic;2],[Profile::Balanced;2],appearance::DEFAULT_PAIR) }
    }
}

#[godot_api]
impl CombatBridge {
    #[func]
    fn step(&mut self, p1: i64, p2: i64) -> bool {
        if !(0..=i64::from(zero_frame_core::INPUT_MASK)).contains(&p1) || !(0..=i64::from(zero_frame_core::INPUT_MASK)).contains(&p2) { return false; }
        match &mut self.mode {
            Mode::Practice(p)=>p.step(p1 as u8),
            Mode::Local(s) => {
                if self.match_set.as_ref().is_some_and(|m|m.status()[6]!=0) {return true;}
                let ok=s.step([p1 as u8,p2 as u8]).is_ok();
                if ok {if let Some(m)=&mut self.match_set {m.observe(&s.state());}}
                ok
            },
            Mode::Simulated(l) => l.step(p1 as u8,p2 as u8).is_ok(),
            Mode::Direct(l) => {
                if l.poll().is_err() { return false; }
                let input=if l.endpoint().player()==0 { p1 } else { p2 };
                // A full prediction/send window or handshake waits without advancing.
                l.advance(input as u8).is_ok()
            }
        }
    }

    #[func]
    fn reset(&mut self) {
        match &mut self.mode {
            Mode::Practice(p)=>p.reset(),
            Mode::Local(l)=>{l.reset(); if let Some(m)=&mut self.match_set {m.reset();}},
            Mode::Simulated(_)=>self.mode=Mode::new(true,self.mode.state().movesets(),self.mode.state().styles(),self.mode.state().profiles(),self.mode.state().appearances()),
            Mode::Direct(_)=>{},
        }
    }

    #[func]
    fn begin_practice(&mut self)->bool {
        if self.match_set.is_some() || !matches!(self.mode,Mode::Local(_)) {return false;}
        self.mode=Mode::Practice(Practice::default());true
    }
    #[func]
    fn practice_set_bot(&mut self,id:i64)->bool {
        let Some(mode)=u8::try_from(id).ok().and_then(BotMode::from_id) else{return false;};
        let Mode::Practice(p)=&mut self.mode else{return false;};p.set_mode(mode);true
    }
    #[func]
    fn practice_set_modern(&mut self,enabled:bool)->bool {
        let Mode::Practice(p)=&mut self.mode else{return false;};
        p.set_style(if enabled {Style::Modern}else{Style::Classic});true
    }
    #[func]
    fn practice_status(&self)->PackedInt32Array {
        match &self.mode {Mode::Practice(p)=>PackedInt32Array::from(p.status().as_slice()),_=>PackedInt32Array::new()}
    }

    // Changing the lab mode always starts a new match.
    #[func]
    fn set_latency_lab(&mut self, enabled: bool) {
        if self.match_set.is_none() && !matches!(self.mode,Mode::Direct(_)|Mode::Practice(_)) { self.mode = Mode::new(enabled,self.mode.state().movesets(),self.mode.state().styles(),self.mode.state().profiles(),self.mode.state().appearances()); }
    }

    #[func]
    fn round_outcome(&self)->i32 {matchplay::outcome(&self.mode.state()) as i32}
    #[func]
    fn set_status(&self)->PackedInt64Array {
        PackedInt64Array::from(self.match_set.as_ref().map_or([0;9],MatchSet::status).as_slice())
    }
    #[func]
    fn start_set(&mut self,best_of:i64)->bool {
        if self.match_set.is_some() {return false;}
        let Some(m)=u8::try_from(best_of).ok().and_then(MatchSet::new) else {return false;};
        let Mode::Local(l)=&self.mode else {return false;};
        if l.frame()!=0 || l.playback_info().0!=0 || l.dummy_info().0!=DummyMode::Idle {return false;}
        self.match_set=Some(m); true
    }
    #[func]
    fn advance_set_round(&mut self)->bool {
        let (Some(m),Mode::Local(l))=(&mut self.match_set,&mut self.mode) else {return false;};
        if !m.advance() {return false;}
        l.reset(); true
    }
    #[func]
    fn stop_set(&mut self)->bool {
        let Mode::Local(l)=&mut self.mode else {return false;};
        if self.match_set.take().is_none() {return false;}
        l.reset(); true
    }

    // Pair of seven stable strike IDs, ordered by command slot.
    #[func]
    fn loadouts(&self)->PackedInt32Array {
        let ids=moveset::encode_pair(self.mode.state().movesets()).map(i32::from);
        PackedInt32Array::from(ids.as_slice())
    }
    #[func]
    fn configure_loadouts(&mut self,ids:PackedInt32Array)->bool {
        if self.match_set.is_some() {return false;}
        let Ok(raw)=ids.as_slice().iter().map(|&v|u8::try_from(v)).collect::<Result<Vec<_>,_>>() else {return false;};
        let Ok(pair)=moveset::decode_pair(&raw) else {return false;};
        if let Mode::Local(l)=&mut self.mode {l.configure(pair).is_ok()}else{false}
    }
    #[func]
    fn control_styles(&self)->PackedInt32Array {
        PackedInt32Array::from(self.mode.state().styles().map(|s|s as i32).as_slice())
    }
    #[func]
    fn configure_styles(&mut self,ids:PackedInt32Array)->bool {
        if self.match_set.is_some() {return false;}
        let Ok(raw)=ids.as_slice().iter().map(|&v|u8::try_from(v)).collect::<Result<Vec<_>,_>>() else {return false;};
        let Some(styles)=controls::decode_pair(&raw) else {return false;};
        if let Mode::Local(l)=&mut self.mode {l.configure_match(l.state().movesets(),styles).is_ok()}else{false}
    }
    #[func]
    fn fighter_profiles(&self)->PackedInt32Array {
        PackedInt32Array::from(self.mode.state().profiles().map(|p|p as i32).as_slice())
    }
    #[func]
    fn configure_profiles(&mut self,ids:PackedInt32Array)->bool {
        if self.match_set.is_some() {return false;}
        let Ok(raw)=ids.as_slice().iter().map(|&v|u8::try_from(v)).collect::<Result<Vec<_>,_>>() else {return false;};
        let Some(pair)=profiles::decode_pair(&raw) else {return false;};
        if let Mode::Local(l)=&mut self.mode {l.configure_profiles(l.state().movesets(),l.state().styles(),pair).is_ok()}else{false}
    }
    #[func]
    fn profile_name(&self,id:i64)->GString {
        u8::try_from(id).ok().and_then(Profile::from_id).map_or_else(GString::new,|p|GString::from(p.data().name))
    }
    // Maximum HP, walk/air/jump velocities, dash speeds, push half, body scale.
    #[func]
    fn profile_info(&self,id:i64)->PackedInt32Array {
        let Some(p)=u8::try_from(id).ok().and_then(Profile::from_id) else{return PackedInt32Array::new();};
        let d=p.data();
        PackedInt32Array::from([i32::from(d.health),d.walk,d.air,d.jump,d.forward_dash,d.back_dash,d.air_dash,d.push_half,d.body_percent].as_slice())
    }
    #[func]
    fn fighter_appearances(&self)->PackedInt32Array {
        PackedInt32Array::from(self.mode.state().appearances().map(|a|i32::from(a.id())).as_slice())
    }
    #[func]
    fn configure_appearances(&mut self,ids:PackedInt32Array)->bool {
        if self.match_set.is_some() {return false;}
        let Ok(raw)=ids.as_slice().iter().map(|&v|u8::try_from(v)).collect::<Result<Vec<_>,_>>() else {return false;};
        let Some(pair)=appearance::decode_pair(&raw) else {return false;};
        if let Mode::Local(l)=&mut self.mode {l.configure_appearance(l.state().movesets(),l.state().styles(),l.state().profiles(),pair).is_ok()}else{false}
    }
    #[func]
    fn next_appearance(&self,id:i64,channel:i64)->i32 {
        u8::try_from(id).ok().and_then(Appearance::from_id).and_then(|a|usize::try_from(channel).ok().and_then(|c|a.cycle(c))).map_or(-1,|a|i32::from(a.id()))
    }
    // Packed 24-bit RGB for armor, shell, visor (zero = match armor).
    #[func]
    fn appearance_colors(&self,id:i64)->PackedInt32Array {
        let Some(a)=u8::try_from(id).ok().and_then(Appearance::from_id) else{return PackedInt32Array::new();};
        PackedInt32Array::from(a.rgb().map(|v|v as i32).as_slice())
    }
    #[func]
    fn appearance_name(&self,id:i64,channel:i64)->GString {
        u8::try_from(id).ok().and_then(Appearance::from_id).and_then(|a|usize::try_from(channel).ok().and_then(|c|a.names().get(c).copied())).map_or_else(GString::new,GString::from)
    }
    // Per fighter: active shortcut provenance and buffered shortcut provenance.
    #[func]
    fn execution_status(&self)->PackedInt32Array {
        let [a,b]=self.mode.state().fighters;
        PackedInt32Array::from([i32::from(a.action_shortcut),i32::from(a.buffer_shortcut),i32::from(b.action_shortcut),i32::from(b.buffer_shortcut)].as_slice())
    }

    #[func]
    fn strike_name(&self,id:i64)->GString {
        u8::try_from(id).ok().and_then(moveset::definition).map_or_else(GString::new,|d|GString::from(d.name))
    }
    // Catalog preview: slot, first/last active age, total, base damage,
    // nominal reach, hitstun, blockstun, contact level.
    #[func]
    fn strike_info(&self,id:i64)->PackedInt32Array {
        let Some(entry)=u8::try_from(id).ok().and_then(moveset::definition) else{return PackedInt32Array::new();};
        let d=entry.data;
        PackedInt32Array::from([moveset::slot_index(entry.slot).unwrap() as i32,i32::from(d.active),
            i32::from(d.active_last()),i32::from(d.total),i32::from(d.damage),d.range as i32,
            i32::from(d.hitstun),i32::from(d.blockstun),d.level as i32].as_slice())
    }
    #[func]
    fn next_strike_id(&self,id:i64)->i32 {
        u8::try_from(id).ok().and_then(moveset::next_id).map_or(-1,i32::from)
    }
    #[func]
    fn active_move_id(&self,player:i64)->i32 {
        if !(0..=1).contains(&player) {return -1;}
        let f=self.mode.state().fighters[player as usize];
        f.moveset.selected(f.action).map_or(-1,|d|i32::from(d.id))
    }

    // Local-only replay/training functions. Network simulation cannot call these.
    #[func]
    fn replay_current(&mut self) -> bool {
        if self.match_set.is_some() {return false;}
        if let Mode::Local(l)=&mut self.mode { l.replay_current().is_ok() } else { false }
    }
    #[func]
    fn replay_bytes(&self) -> PackedByteArray {
        match &self.mode {
            Mode::Local(l)=>l.export().map(|r| PackedByteArray::from(r.encode().as_slice())).unwrap_or_default(),
            _=>PackedByteArray::new(),
        }
    }
    #[func]
    fn load_replay(&mut self, bytes:PackedByteArray) -> bool {
        if self.match_set.is_some() {return false;}
        if let Mode::Local(l)=&mut self.mode { l.load_bytes(bytes.as_slice()).is_ok() } else { false }
    }
    #[func]
    fn seek_replay(&mut self, frame:i64) -> bool {
        if self.match_set.is_some() {return false;}
        if frame<0 || frame>zero_frame_core::replay::MAX_FRAMES as i64 { return false; }
        if let Mode::Local(l)=&mut self.mode { l.seek(frame as usize).is_ok() } else { false }
    }
    #[func]
    fn takeover_replay(&mut self, player:i64) -> bool {
        if self.match_set.is_some() {return false;}
        if !(0..=1).contains(&player) { return false; }
        if let Mode::Local(l)=&mut self.mode { l.takeover(player as usize).is_ok() } else { false }
    }
    #[func]
    fn toggle_dummy_record(&mut self) -> bool {
        if self.match_set.is_some() {return false;}
        if let Mode::Local(l)=&mut self.mode { l.toggle_dummy_record().is_ok() } else { false }
    }
    #[func]
    fn toggle_dummy_loop(&mut self) -> bool {
        if self.match_set.is_some() {return false;}
        if let Mode::Local(l)=&mut self.mode { l.toggle_dummy_loop().is_ok() } else { false }
    }
    // Replay mode, cursor, total, takeover player, recorded length, dummy mode/length/cursor.
    #[func]
    fn training_stats(&self) -> PackedInt64Array {
        match &self.mode {
            Mode::Local(l)=>{
                let (mode,cursor,total,takeover)=l.playback_info();
                let (dummy,len,pos)=l.dummy_info();
                let dummy_mode=match dummy { DummyMode::Idle=>0,DummyMode::Record=>1,DummyMode::Loop=>2 };
                PackedInt64Array::from([mode as i64,cursor as i64,total as i64,takeover.map_or(-1,|p|p as i64),
                    l.recorded_len() as i64,dummy_mode,len as i64,pos as i64].as_slice())
            }
            _=>PackedInt64Array::new(),
        }
    }
    // First four: input/phase for both fighters. Then each fighter's move, stun
    // left, last result, received combo hits/damage, reach, active age, total.
    #[func]
    fn frame_data(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;20];
        for (i,f) in state.fighters.iter().enumerate() {
            data[i*2]=i32::from(f.previous);
            data[i*2+1]=i32::from(f.phase());
            let base=4+i*8;
            let move_data=f.move_data();
            let (reach,active)=if f.action==zero_frame_core::combat::Move::Throw {
                (zero_frame_core::combat::THROW_RANGE as i32,i32::from(zero_frame_core::combat::THROW_ACTIVE))
            } else if f.action==zero_frame_core::combat::Move::Dodge { (0,2) }
            else { (move_data.map_or(0,|d|d.range as i32),move_data.map_or(0,|d|i32::from(d.active))) };
            data[base..base+8].copy_from_slice(&[f.action as i32,i32::from(f.stun_left),f.result as i32,
                i32::from(f.combo_hits),i32::from(f.combo_damage),reach,active,i32::from(f.move_total())]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Four stable presentation lanes: kind, elapsed session ticks, x, y,
    // facing, lifespan. Inactive lane kind 0, age 0.
    #[func]
    fn impact_data(&self)->PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;zero_frame_core::effects::COUNT*6];
        for (i,event) in state.impacts.iter().copied().enumerate(){
            if let Some(age)=event.age(state.tick){
                data[i*6..i*6+6].copy_from_slice(&[event.kind as i32,age as i32,event.x,event.y,i32::from(event.facing),zero_frame_core::effects::LIFETIME as i32]);
            }
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Records: player, kind (0 hurt, 1 live strike, 2 spent strike), left, bottom, right, top.
    // These are current simulation volumes, not a historical contact trace.
    #[func]
    fn collision_boxes(&self) -> PackedInt32Array {
        use zero_frame_core::geometry::{hurtboxes,strikebox};
        let state=self.mode.state();
        let mut boxes=Vec::with_capacity(48);
        for (i,f) in state.fighters.iter().enumerate() {
            for (kind,r) in hurtboxes(f).map(|r|(0,r)).chain(strikebox(f).map(|r|(if f.contact_age==0 {1}else{2},r))) {
                boxes.extend([i as i32,kind,r.left,r.bottom,r.right,r.top]);
            }
        }
        PackedInt32Array::from(boxes.as_slice())
    }

    // Per fighter: first active age, last active age, first resolved contact.
    // Zero values denote no catalog strike or no contact.
    #[func]
    fn strike_window(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;6];
        for (i,f) in state.fighters.iter().enumerate() {
            if let Some(d)=f.move_data() {
                data[i*3..i*3+3].copy_from_slice(&[i32::from(d.active),i32::from(d.active_last()),i32::from(f.contact_age)]);
            }
        }
        PackedInt32Array::from(data.as_slice())
    }

    #[func]
    fn crouch_status(&self) -> PackedInt32Array {
        PackedInt32Array::from(self.mode.state().fighters.map(|f|i32::from(f.crouched)).as_slice())
    }

    // Per fighter: motion stage, remaining inclusive session ticks,
    // facing at motion start. Completed motions use the normal strike buffer.
    #[func]
    fn command_status(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;6];
        for (i,f) in state.fighters.iter().enumerate() {
            data[i*3..i*3+3].copy_from_slice(&[f.command.stage as i32,i32::from(f.command.left),i32::from(f.command.facing)]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Per fighter: DP candidate and exact charge progress/threshold.
    #[func]
    fn alternate_command_status(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;6];
        for (i,f) in state.fighters.iter().enumerate() {
            data[i*3..i*3+3].copy_from_slice(&[i32::from(f.command.dp),i32::from(f.command.charge),i32::from(zero_frame_core::commands::CHARGE_TICKS)]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Shared impact freeze and each fighter's pending strike and lifetime.
    #[func]
    fn input_buffer_status(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let [a,b]=state.fighters;
        PackedInt32Array::from([i32::from(state.hitstop),a.buffered as i32,i32::from(a.buffer_left),
            b.buffered as i32,i32::from(b.buffer_left)].as_slice())
    }

    // Per fighter: horizontal velocity, dash kind, remaining ticks, dash
    // direction, pending tap direction/window, air dash spent.
    #[func]
    fn movement_data(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;14];
        for (i,f) in state.fighters.iter().enumerate() {
            let m=f.motion;
            data[i*7..i*7+7].copy_from_slice(&[m.vx,m.dash as i32,i32::from(m.dash_left),
                i32::from(m.dash_dir),i32::from(m.tap_dir),i32::from(m.tap_left),i32::from(m.air_used)]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Per fighter: one-charge resource, currently eligible, queued during stop.
    #[func]
    fn escape_status(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;6];
        let live=state.remaining>0 && state.fighters.iter().all(|f| f.health>0);
        for (i,f) in state.fighters.iter().enumerate() {
            data[i*3..i*3+3].copy_from_slice(&[i32::from(f.escape_available),i32::from(live && f.escape_ready()),i32::from(f.escape_queued)]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Per fighter: ground hit consumed, recovery roll direction, early rise available.
    #[func]
    fn ground_status(&self) -> PackedInt32Array {
        let state=self.mode.state();
        let mut data=[0i32;6];
        for (i,f) in state.fighters.iter().enumerate() {
            let ready=f.stun==zero_frame_core::combat::Stun::Knockdown && f.stun_left>0 &&
                f.stun_left<=zero_frame_core::combat::KNOCKDOWN_TICKS-zero_frame_core::combat::MIN_DOWN_TICKS;
            data[i*3..i*3+3].copy_from_slice(&[i32::from(f.ground_hit),i32::from(f.rise_dir),i32::from(ready)]);
        }
        PackedInt32Array::from(data.as_slice())
    }

    // Pending throw attacker (zero-based) and remaining break ticks.
    #[func]
    fn throw_status(&self) -> PackedInt32Array {
        PackedInt32Array::from(self.mode.state().throw_hold.map_or([-1,0],|h|[i32::from(h.attacker),i32::from(h.remaining)]).as_slice())
    }

    // Private loopback only. No listener on LAN or public IP addresses.
    #[func]
    fn start_loopback(&mut self, local_port:i64, remote_port:i64, session:i64, player:i64) -> bool {
        if self.match_set.is_some() {return false;}
        if matches!(self.mode,Mode::Direct(_)|Mode::Practice(_)) || !(1..=65535).contains(&local_port) ||
            !(1..=65535).contains(&remote_port) || session<=0 || !(0..=1).contains(&player) { return false; }
        match LoopbackLink::bind_with_appearance(local_port as u16,remote_port as u16,session as u64,player as u8,self.mode.state().movesets(),self.mode.state().styles(),self.mode.state().profiles(),self.mode.state().appearances()) {
            Ok(l) => { self.mode=Mode::Direct(l); true }
            Err(_) => false,
        }
    }

    // Allows polling the link without advancing match state.
    #[func]
    fn net_poll(&mut self) -> bool {
        match &mut self.mode { Mode::Direct(l) => l.poll().is_ok(), _ => false }
    }

    // Ready, fighter, input ACK, unacked, rejected, verified, peer verified, peer frame, pacing stalls, failure.
    #[func]
    fn net_stats(&self) -> PackedInt64Array {
        match &self.mode {
            Mode::Direct(l) => {
                let e=l.endpoint();
                let failure=match l.failure() { None=>0, Some(NetError::Timeout)=>1, Some(NetError::Desync)=>2, Some(_)=>3 };
                PackedInt64Array::from([i64::from(e.ready()),e.player() as i64,e.acked_before() as i64,e.unacked() as i64,l.rejected() as i64,
                    e.verified_before() as i64,e.remote_verified_before() as i64,e.remote_frame() as i64,e.lead_stalls() as i64,failure].as_slice())
            }
            _ => PackedInt64Array::new(),
        }
    }

    // Test only: drain the modeled link without advancing the simulation.
    #[func]
    fn flush_latency_lab(&mut self) -> bool {
        match &mut self.mode {
            Mode::Local(_) => true,
            Mode::Simulated(l) => l.flush().is_ok(),
            Mode::Direct(_) | Mode::Practice(_) => false,
        }
    }

    // Mode, frame, confirmed-before boundary, corrections, replayed frames, pending.
    #[func]
    fn rollback_stats(&self) -> PackedInt64Array {
        let values = match &self.mode {
            Mode::Practice(p)=>[3,p.state().tick as i64,p.state().tick as i64,0,0,0],
            Mode::Local(s) => [0,s.frame() as i64,s.frame() as i64,0,0,0],
            Mode::Simulated(l) => {
                let p=l.peer();
                [1,p.frame() as i64,p.confirmed_before() as i64,p.corrections() as i64,p.replayed() as i64,p.pending() as i64]
            }
            Mode::Direct(l) => {
                let p=l.endpoint().peer();
                [2,p.frame() as i64,p.confirmed_before() as i64,p.corrections() as i64,p.replayed() as i64,p.pending() as i64]
            }
        };
        PackedInt64Array::from(values.as_slice())
    }

    #[func]
    fn checksum(&self) -> GString { format!("{:016x}",self.mode.state().checksum()).as_str().into() }

    // Fixed field order: tick, remaining, then each fighter's x/y/hp/attack age/facing.
    #[func]
    fn snapshot(&self) -> PackedInt32Array {
        let state = self.mode.state();
        let mut values = vec![state.tick as i32, state.remaining as i32];
        for f in state.fighters {
            values.extend([f.x, f.y, i32::from(f.health), i32::from(f.age), i32::from(f.facing)]);
        }
        PackedInt32Array::from(values.as_slice())
    }
}

struct ZeroFrameExtension;
#[gdextension]
unsafe impl ExtensionLibrary for ZeroFrameExtension {}
