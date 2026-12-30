//! Experimental deterministic 60 Hz simulation. Values are placeholders.
pub mod combat;
pub mod movement;
pub mod moveset;
pub mod geometry;
pub mod commands;
pub mod controls;
pub mod profiles;
pub mod effects;
pub mod appearance;
pub mod matchplay;
pub mod practice;
use appearance::Appearance;
use profiles::Profile;
use moveset::Moveset;
use movement::Motion;
use combat::{Move, Stun, ResultKind, Level};
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const ATTACK: u8 = 4;
pub const JUMP: u8 = 8;
pub const GUARD: u8 = 16;
pub const HEAVY: u8 = 32;
pub const CROUCH: u8 = 64;
pub const SPECIAL:u8=128;
pub const INPUT_MASK:u8=u8::MAX;
pub const ROUND_TICKS: u32 = 99 * 60;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub x: i32, pub y: i32, pub vy: i32, pub health: u16,
    pub age: u8, pub facing: i8, pub previous: u8,
    pub action: Move, pub stun: Stun, pub stun_left: u8, pub result: ResultKind,
    // Damage taken during the latest hit sequence, for the training display.
    pub combo_hits: u8, pub combo_damage: u16,
    pub buffered: Move, pub buffer_left: u8, pub buffer_cancel: bool,
    pub motion: Motion,
    pub ground_hit: bool, pub rise_dir: i8,
    pub escape_available: bool, pub escape_queued: bool,
    pub moveset: Moveset,
    pub crouched: bool,
    // Age of first resolved contact; zero means this strike can still connect.
    pub contact_age:u8,
    pub command:commands::Command,
    pub style:controls::Style,
    pub profile:Profile,
    pub appearance:Appearance,
    pub action_shortcut:bool, pub buffer_shortcut:bool,
}
impl Fighter {
    pub fn move_data(&self)->Option<combat::MoveData> {self.moveset.data(self.action)}
    pub fn move_total(&self)->u8 {self.move_data().map_or_else(||self.action.total(),|d|d.total)}
    pub fn phase(&self)->u8 {combat::phase_with_data(self.action,self.age,self.stun,self.stun_left,self.move_data())}
    fn start(&mut self, action:Move, shortcut:bool) {
        self.clear_buffer(); self.motion.clear_tap(); self.command.clear(); self.action=action; self.action_shortcut=shortcut; self.age=1; self.contact_age=0; self.result=ResultKind::None;
    }
    fn clear_buffer(&mut self) { self.buffered=Move::None; self.buffer_left=0; self.buffer_cancel=false; self.buffer_shortcut=false; }
    fn requested(&mut self,bits:u8)->(Move,bool) {
        if bits&SPECIAL!=0 {
            self.command.clear();
            if self.style==controls::Style::Modern {
                if let Some(action)=controls::shortcut(bits,self.previous,self.y==0,self.facing) {return (action,true);}
            }
            return (combat::requested(bits,self.previous,self.y==0),false);
        }
        (self.command.sample(bits,self.previous,self.y==0,self.facing)
            .unwrap_or_else(||combat::requested(bits,self.previous,self.y==0)),false)
    }
    fn capture(&mut self, requested:Move, shortcut:bool, bits:u8, during_stop:bool) {
        if bits&GUARD!=0 { self.clear_buffer(); }
        if requested.data().is_some() {
            self.buffered=requested; self.buffer_shortcut=shortcut; self.buffer_left=combat::BUFFER_TICKS;
            self.buffer_cancel=during_stop && self.action==Move::Light && self.result==ResultKind::Hit;
        } else if requested!=Move::None || (bits & !self.previous & JUMP!=0) {
            self.clear_buffer();
        }
    }
    fn age_buffer(&mut self) {
        if self.buffer_left>0 { self.buffer_left-=1; }
        if self.buffer_left==0 { self.clear_buffer(); }
    }
    fn clear_action(&mut self) { self.action=Move::None; self.action_shortcut=false; self.age=0; self.contact_age=0; }
    pub fn escape_ready(&self)->bool {
        self.health>0 && self.escape_available && self.stun==Stun::Hit && self.stun_left>=combat::ESCAPE_MIN_STUN &&
            self.combo_hits>=combat::ESCAPE_MIN_HITS
    }
    fn begin_escape(&mut self) {
        self.escape_available=false;
        self.apply_stun(Stun::EscapeStartup,combat::ESCAPE_STARTUP);
        self.result=ResultKind::EscapeStart;
    }
    fn begin_wakeup(&mut self,dir:i8) {
        self.apply_stun(Stun::Wakeup,combat::WAKEUP_TICKS);
        self.rise_dir=dir;
    }
    fn apply_stun(&mut self, kind:Stun, duration:u8) {
        self.clear_action(); self.clear_buffer(); self.motion.interrupt(); self.command.clear(); self.stun=kind; self.stun_left=duration;
        self.ground_hit=false; self.rise_dir=0; self.escape_queued=false;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThrowHold { pub attacker:u8, pub remaining:u8 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State { pub tick:u32,pub remaining:u32,pub fighters:[Fighter;2],pub throw_hold:Option<ThrowHold>,pub hitstop:u8,pub impacts:[effects::Impact;effects::COUNT] }
impl Default for State {
    fn default() -> Self {
        let f = Fighter { x:-100,y:0,vy:0,health:1000,age:0,facing:1,previous:0,
            action:Move::None,stun:Stun::None,stun_left:0,result:ResultKind::None,combo_hits:0,combo_damage:0,buffered:Move::None,buffer_left:0,buffer_cancel:false,motion:Motion::default(),ground_hit:false,rise_dir:0,escape_available:true,escape_queued:false,moveset:Moveset::default(),crouched:false,contact_age:0,command:commands::Command::default(),style:controls::Style::Classic,profile:Profile::Balanced,appearance:appearance::DEFAULT_PAIR[0],action_shortcut:false,buffer_shortcut:false };
        Self { tick:0,remaining:ROUND_TICKS,fighters:[f,Fighter { x:100,facing:-1,appearance:appearance::DEFAULT_PAIR[1],..f }],throw_hold:None,hitstop:0,impacts:[effects::Impact::default();effects::COUNT] }
    }
}
impl State {
    pub fn with_movesets(pair:[Moveset;2])->Self {Self::with_config(pair,[controls::Style::Classic;2])}
    pub fn with_config(pair:[Moveset;2],styles:[controls::Style;2])->Self {
        Self::with_profiles(pair,styles,[Profile::Balanced;2])
    }
    pub fn with_profiles(pair:[Moveset;2],styles:[controls::Style;2],profiles:[Profile;2])->Self {
        Self::with_appearance(pair,styles,profiles,appearance::DEFAULT_PAIR)
    }
    pub fn with_appearance(pair:[Moveset;2],styles:[controls::Style;2],profiles:[Profile;2],appearance:[Appearance;2])->Self {
        let mut s=Self::default();for i in 0..2 {s.fighters[i].moveset=pair[i];s.fighters[i].style=styles[i];s.fighters[i].profile=profiles[i];s.fighters[i].health=profiles[i].data().health;s.fighters[i].appearance=appearance[i];}s
    }
    pub fn movesets(&self)->[Moveset;2] {self.fighters.map(|f| f.moveset)}
    pub fn styles(&self)->[controls::Style;2] {self.fighters.map(|f| f.style)}
    pub fn accepts(&self,input:[u8;2])->bool {self.fighters.iter().zip(input).all(|(f,b)|f.style.accepts(b))}
    pub fn profiles(&self)->[Profile;2] {self.fighters.map(|f|f.profile)}
    pub fn appearances(&self)->[Appearance;2] {self.fighters.map(|f|f.appearance)}
    pub fn reset(&mut self) { *self = Self::with_appearance(self.movesets(),self.styles(),self.profiles(),self.appearances()); }
    /// Canonical encoding v17 includes all combat state, independent of struct padding.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut b=vec![17];
        b.extend(self.tick.to_le_bytes()); b.extend(self.remaining.to_le_bytes());
        b.push(self.hitstop);
        b.extend(self.throw_hold.map_or([0,0,0],|h|[1,h.attacker,h.remaining]));
        for f in self.fighters {
            b.extend(f.x.to_le_bytes()); b.extend(f.y.to_le_bytes()); b.extend(f.vy.to_le_bytes());
            b.extend(f.health.to_le_bytes());
            b.extend([f.age,f.facing as u8,f.previous,f.action as u8,f.stun as u8,f.stun_left,f.result as u8,f.combo_hits]);
            b.extend(f.combo_damage.to_le_bytes());
            b.extend([f.buffered as u8,f.buffer_left,u8::from(f.buffer_cancel)]);
            b.extend(f.motion.canonical());
            b.extend([u8::from(f.ground_hit),f.rise_dir as u8,u8::from(f.escape_available),u8::from(f.escape_queued)]);
            b.extend(f.moveset.ids());
            b.extend([u8::from(f.crouched),f.contact_age]);
            b.extend(f.command.canonical());
            b.extend([f.style as u8,f.profile as u8,f.appearance.id(),u8::from(f.action_shortcut),u8::from(f.buffer_shortcut)]);
        }
        for impact in self.impacts {b.extend(impact.canonical());}
        b
    }
    /// Diagnostic checksum, not a cryptographic integrity mechanism.
    pub fn checksum(&self) -> u64 {
        self.canonical_bytes().iter().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3))
    }
    pub fn step(&mut self,input:[u8;2]) {
        if self.remaining==0 || self.fighters.iter().any(|f| f.health==0) { return; }
        let input:[u8;2]=std::array::from_fn(|i|input[i]&self.fighters[i].style.mask());
        if self.hitstop>0 {
            for (f,bits) in self.fighters.iter_mut().zip(input) {
                let (requested,shortcut)=f.requested(bits);
                f.capture(requested,shortcut,bits,true);
                if f.escape_ready() && combat::escape_edge(bits,f.previous) {f.escape_queued=true;}
                f.previous=bits;
            }
            self.hitstop-=1;
            self.advance_clock();
            return;
        }
        if let Some(hold)=self.throw_hold {
            self.step_throw_hold(hold,input);
            self.advance_clock();
            return;
        }
        let old=self.fighters;
        let mut dashing=[false;2];
        let mut pulsing=[false;2];
        for (i,(f,bits)) in self.fighters.iter_mut().zip(input).enumerate() {
            let grounded=f.y==0;
            let (requested,shortcut)=f.requested(bits);
            // Preserve a fresh strike edge, even if this tick is locked.
            f.capture(requested,shortcut,bits,false);
            let queued_shortcut=f.buffer_shortcut;
            let queued=if f.buffer_left>0 && (f.y==0 || f.buffered==Move::Light) {f.buffered}else{Move::None};
            // The tick after the declared final age is immediately actionable.
            if f.stun_left==0 && f.action!=Move::None && f.age>=f.move_total() { f.clear_action(); }
            let mut rise_delta=0;
            let escape=f.escape_ready() && (f.escape_queued || combat::escape_edge(bits,f.previous));
            f.escape_queued=false;
            if escape {
                f.begin_escape();
            } else if f.stun_left>0 {
                if f.stun==Stun::Knockdown && f.stun_left<=combat::KNOCKDOWN_TICKS-combat::MIN_DOWN_TICKS &&
                    bits&(GUARD|CROUCH)==0 && bits & !f.previous & JUMP!=0 {
                    f.begin_wakeup(movement::direction(bits));
                } else {
                    if f.stun==Stun::Wakeup {rise_delta=i32::from(f.rise_dir)*combat::RISE_ROLL_SPEED;}
                    f.stun_left-=1;
                    if f.stun_left==0 {
                        if f.stun==Stun::Knockdown {f.begin_wakeup(0);}
                        else if f.stun==Stun::EscapeStartup {
                            f.apply_stun(Stun::EscapeRecovery,combat::ESCAPE_FAIL_RECOVERY);
                            pulsing[i]=true;
                        }
                        else {f.stun=Stun::None;f.rise_dir=0;}
                    }
                }
            } else if f.motion.dash_left>0 {
                dashing[i]=true;
                f.motion.dash_tick(f.profile);
            } else if f.action!=Move::None {
                if grounded {f.motion.vx=0;}
                // One hit-confirm-only cancel, from Light into Heavy, Low or motion strikes.
                let can_confirm=f.contact_age!=0 && (f.contact_age..=f.contact_age.saturating_add(2)).contains(&f.age);
                if f.action==Move::Light && f.result==ResultKind::Hit && can_confirm &&
                    matches!(queued,Move::Heavy | Move::Low | Move::ForwardSpecial | Move::BackSpecial) && (requested==queued || f.buffer_cancel) {
                    f.start(queued,queued_shortcut);
                } else { f.age+=1; }
            } else {
                let jump=grounded && bits&(GUARD|CROUCH)==0 && bits & !f.previous & JUMP!=0;
                // A fresh attack or jump wins over a dash command. Running
                // out a dash is committed; buffered strikes can follow it.
                if requested==Move::None && queued==Move::None && !jump &&
                    f.motion.try_dash(bits,f.previous,grounded,f.facing) {
                    dashing[i]=true;
                    f.motion.dash_tick(f.profile);
                } else {
                    f.motion.steer(bits,grounded,f.profile);
                    if requested!=Move::None { f.start(requested,shortcut); }
                    else if queued!=Move::None { f.start(queued,queued_shortcut); }
                    else if jump { f.vy=f.profile.data().jump; f.motion.clear_tap(); }
                }
            }
            let target=f.x+f.motion.vx+rise_delta;
            f.x=target.clamp(-1000,1000);
            if target!=f.x {f.motion.vx=0;}
            f.y=(f.y+f.vy).max(0);
            f.vy=if f.y==0 {0}else{f.vy-2};
            if !grounded && f.y==0 {f.motion.landed();}
            f.crouched=f.y==0 && (matches!(f.action,Move::Low|Move::Sweep) ||
                (f.action==Move::None && !dashing[i] && bits&CROUCH!=0));
            if f.y>0 {f.command.clear();}
            f.motion.age_tap();
            f.previous=bits;
            f.age_buffer();
        }
        if self.fighters.iter().all(|f|f.y<48) {
            let (l,r)=if old[0].x<=old[1].x {(0,1)}else{(1,0)};
            let gap=self.fighters[l].profile.data().push_half+self.fighters[r].profile.data().push_half;
            if self.fighters[r].x-self.fighters[l].x<gap {
                let half=gap/2;
                let center=((self.fighters[l].x+self.fighters[r].x)/2).clamp(-1000+half,1000-half);
                self.fighters[l].x=center-half; self.fighters[r].x=center+half;
            }
        }
        if self.fighters[0].x!=self.fighters[1].x {
            self.fighters[0].facing=if self.fighters[0].x<self.fighters[1].x {1}else{-1};
            self.fighters[1].facing=-self.fighters[0].facing;
        }
        for f in &mut self.fighters {f.command.sync_facing(f.facing);}
        // Resolve contacts against the same immutable post-movement snapshot.
        // A simultaneous trade cannot be suppressed by player iteration order.
        let current=self.fighters;
        let mut contacts=[None;2];
        for i in 0..2 {
            let a=current[i]; let b=current[1-i];
            let Some(mut data)=a.move_data() else {continue};
            data.damage=controls::damage(data.damage,a.action_shortcut);
            if a.contact_age!=0 || !geometry::strike_overlaps(&a,&b) {continue;}
            if data.level==Level::Grounded {
                // Both snapshots must still be downed: a same-tick rise beats
                // ground contact. One hit per knockdown, no stun refresh.
                if a.y==0 && b.y==0 && old[1-i].stun==Stun::Knockdown && old[1-i].stun_left>0 &&
                    b.stun==Stun::Knockdown && b.stun_left>0 && !b.ground_hit {
                    contacts[i]=Some((data,ResultKind::GroundHit));
                }
                continue;
            }
            if (data.level==Level::Low && b.y!=0) || combat::protected(old[1-i].stun,old[1-i].stun_left) {continue;}
            let locked=old[1-i].stun_left>0 && old[1-i].stun!=Stun::Block;
            let result=if combat::dodge_active(b.action,b.age) { ResultKind::Dodged } else if b.action==Move::Parry && b.age<=4 && b.y==0 {
                ResultKind::Parried
            } else if !locked && !dashing[1-i] && b.action==Move::None && b.y==0 && input[1-i]&GUARD!=0 &&
                combat::blocks(data.level,input[1-i]&CROUCH!=0) {
                ResultKind::Blocked
            } else {ResultKind::Hit};
            contacts[i]=Some((data,result));
        }
        let mut escapes=[None;2];
        for i in 0..2 {
            if !pulsing[i] {continue;}
            let a=current[i];let b=current[1-i];
            let hit=contacts[1-i].is_some_and(|(_,result)|result==ResultKind::Hit);
            if hit {continue;} // a landed strike wins even on pulse tick
            let protected=combat::protected(old[1-i].stun,old[1-i].stun_left) ||
                combat::protected(b.stun,b.stun_left);
            let result=if a.x.abs_diff(b.x)>combat::ESCAPE_RANGE || a.y.abs_diff(b.y)>48 || protected ||
                combat::dodge_active(b.action,b.age) || (b.action==Move::Parry && b.age<=4 && b.y==0) {
                ResultKind::EscapeWhiff
            } else if !dashing[1-i] && b.action==Move::None && b.y==0 && input[1-i]&GUARD!=0 &&
                (old[1-i].stun_left==0 || old[1-i].stun==Stun::Block) {
                ResultKind::EscapeBlocked
            } else {ResultKind::EscapeSuccess};
            escapes[i]=Some(result);
        }
        // Throws are evaluated at contact against the same snapshot. A strike
        // landing on the grabber that tick wins; air/stun/downed targets cannot
        // be grabbed. Dodge and parry do not protect against grabs.
        let mut grabs=[false;2];
        for i in 0..2 {
            let a=current[i]; let b=current[1-i];
            grabs[i]=a.action==Move::Throw && a.age==combat::THROW_ACTIVE &&
                a.y==0 && b.y==0 && a.x.abs_diff(b.x)<=combat::THROW_RANGE &&
                old[1-i].stun_left==0 && b.stun_left==0 &&
                !contacts[1-i].is_some_and(|(_,result)|result==ResultKind::Hit);
        }
        // Consume both contacts before applying effects. A trade can clear
        // either action, and clear_action must also clear the contact age.
        for (i,contact) in contacts.iter().enumerate() {
            if contact.is_some() {self.fighters[i].contact_age=current[i].age;}
        }
        for (i,contact) in contacts.into_iter().enumerate() {
            let Some((data,result))=contact else {continue};
            let defender=1-i;
            let (x,y)=effects::contact_point(&current[i],&current[defender]);
            self.impacts[i]=effects::Impact::new(result,self.tick+1,x,y,current[i].facing);
            self.hitstop=self.hitstop.max(combat::impact_stop(current[i].action,result));
            self.fighters[i].result=result;
            match result {
                ResultKind::Parried=>{
                    self.fighters[i].apply_stun(Stun::Parried,16);
                    self.fighters[defender].clear_action();
                    self.fighters[defender].result=ResultKind::ParrySuccess;
                }
                ResultKind::Dodged=>{
                    self.fighters[defender].result=ResultKind::DodgeSuccess;
                }
                ResultKind::Blocked=>{
                    self.fighters[defender].apply_stun(Stun::Block,data.blockstun);
                }
                ResultKind::Hit=>{
                    let victim=&mut self.fighters[defender];
                    let interrupt=old[defender].stun==Stun::EscapeStartup || current[defender].stun==Stun::EscapeStartup;
                    let prior=if old[defender].stun_left>0 && matches!(old[defender].stun,Stun::Hit|Stun::EscapeStartup) {old[defender].combo_hits}else{0};
                    let (damage,duration)=combat::scaled(data,prior);
                    let actual=damage.min(victim.health);
                    victim.health-=actual;
                    victim.combo_hits=prior.saturating_add(1);
                    victim.combo_damage=if prior==0 {actual}else{old[defender].combo_damage.saturating_add(actual)};
                    if current[i].action==Move::Sweep {
                        victim.apply_stun(Stun::Knockdown,combat::KNOCKDOWN_TICKS);
                    } else {victim.apply_stun(Stun::Hit,duration);}
                    if interrupt {victim.result=ResultKind::EscapeInterrupted;}
                }
                ResultKind::GroundHit=>{
                    let victim=&mut self.fighters[defender];
                    let actual=data.damage.min(victim.health);
                    victim.health-=actual;
                    victim.ground_hit=true;
                    victim.combo_hits=1; victim.combo_damage=actual;
                    victim.result=ResultKind::GroundHit;
                }
                _=>{}
            }
        }
        // Separate presentation lanes preserve a simultaneous strike and pulse.
        for (i,outcome) in escapes.iter().copied().enumerate() {
            if let Some(kind)=outcome {
                let (x,y)=if kind==ResultKind::EscapeWhiff {(current[i].x,current[i].y+48)}
                    else {effects::midpoint(&current[i],&current[1-i])};
                self.impacts[2+i]=effects::Impact::new(kind,self.tick+1,x,y,current[i].facing);
            }
        }
        // Outcomes are fixed before mutation. If both pulses connect,
        // both recover and separation occurs only once.
        if escapes.iter().any(|e|*e==Some(ResultKind::EscapeSuccess)) {
            for i in 0..2 {
                if escapes[i]==Some(ResultKind::EscapeSuccess) {
                    self.fighters[i].apply_stun(Stun::EscapeRecovery,combat::ESCAPE_SUCCESS_RECOVERY);
                    self.fighters[i].result=ResultKind::EscapeSuccess;
                } else if escapes[1-i]==Some(ResultKind::EscapeSuccess) {
                    self.fighters[i].apply_stun(Stun::EscapeRecoil,combat::ESCAPE_SUCCESS_RECOVERY);
                    self.fighters[i].result=ResultKind::EscapeRecoil;
                }
            }
            let left=if current[0].x<current[1].x || (current[0].x==current[1].x && current[0].facing==1) {0}else{1};
            self.fighters[left].x=(self.fighters[left].x-combat::ESCAPE_PUSH).max(-1000);
            self.fighters[1-left].x=(self.fighters[1-left].x+combat::ESCAPE_PUSH).min(1000);
            self.fighters[left].facing=1;self.fighters[1-left].facing=-1;
        } else {
            for (i,outcome) in escapes.into_iter().enumerate() {
                if let Some(result)=outcome {self.fighters[i].result=result;}
            }
        }
        if grabs[0] && grabs[1] {
            self.break_throw();
        } else if let Some(attacker)=grabs.iter().position(|&grab|grab) {
            let defender=1-attacker;
            if combat::throw_edge(input[defender],old[defender].previous) {
                self.break_throw();
            } else {
                self.throw_hold=Some(ThrowHold {attacker:attacker as u8,remaining:combat::THROW_BREAK_TICKS});
                let (x,y)=effects::midpoint(&current[attacker],&current[defender]);
                self.impacts[2+attacker]=effects::Impact::new(ResultKind::ThrowPending,self.tick+1,x,y,current[attacker].facing);
                for fighter in &mut self.fighters {
                    fighter.apply_stun(Stun::Grabbed,combat::THROW_BREAK_TICKS);
                    fighter.result=ResultKind::ThrowPending;
                }
            }
        }
        self.advance_clock();
    }

    fn break_throw(&mut self) {
        let attacker=self.throw_hold.map_or(0,|h|usize::from(h.attacker));
        self.throw_hold=None;
        let (x,y)=effects::midpoint(&self.fighters[0],&self.fighters[1]);
        self.impacts[2+attacker]=effects::Impact::new(ResultKind::ThrowBroken,self.tick+1,x,y,self.fighters[attacker].facing);
        for fighter in &mut self.fighters {
            fighter.apply_stun(Stun::ThrowBreak,combat::THROW_BREAK_RECOVERY);
            fighter.result=ResultKind::ThrowBroken;
        }
    }

    fn step_throw_hold(&mut self,hold:ThrowHold,input:[u8;2]) {
        let attacker=usize::from(hold.attacker);
        let defender=1-attacker;
        let tech=combat::throw_edge(input[defender],self.fighters[defender].previous);
        for (fighter,bits) in self.fighters.iter_mut().zip(input) { fighter.previous=bits; }
        if tech { self.break_throw(); return; }
        if hold.remaining>1 {
            let remaining=hold.remaining-1;
            self.throw_hold=Some(ThrowHold {remaining,..hold});
            for fighter in &mut self.fighters { fighter.stun_left=remaining; }
            return;
        }
        self.throw_hold=None;
        let (x,y)=effects::midpoint(&self.fighters[attacker],&self.fighters[defender]);
        self.impacts[2+attacker]=effects::Impact::new(ResultKind::ThrowHit,self.tick+1,x,y,self.fighters[attacker].facing);
        self.fighters[attacker].apply_stun(Stun::ThrowRecovery,combat::THROW_RECOVERY);
        self.fighters[attacker].result=ResultKind::ThrowHit;
        let victim=&mut self.fighters[defender];
        let damage=combat::THROW_DAMAGE.min(victim.health);
        victim.health-=damage; victim.combo_hits=1; victim.combo_damage=damage;
        victim.apply_stun(Stun::Knockdown,combat::KNOCKDOWN_TICKS);
        victim.result=ResultKind::ThrowHit;
    }

    fn advance_clock(&mut self) {
        self.tick+=1; self.remaining-=1;
        for impact in &mut self.impacts {if impact.age(self.tick).is_none(){*impact=effects::Impact::default();}}
        if self.remaining==0 || self.fighters.iter().any(|f| f.health==0) {
            self.hitstop=0;
            for f in &mut self.fighters { f.clear_buffer(); f.motion.interrupt(); f.command.clear(); f.rise_dir=0; f.escape_queued=false; }
        }
        if self.remaining==0 && self.throw_hold.take().is_some() {
            // Unresolved grabs do not deal damage after the match timer expires.
            for f in &mut self.fighters { f.stun=Stun::None; f.stun_left=0; f.result=ResultKind::None; }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn replay_and_restore() {
        let mut s = State::default();
        let trace: Vec<_> = (0..600).map(|i| [if i%17==0 { ATTACK } else { RIGHT }, if i%19==0 { ATTACK } else { LEFT }]).collect();
        for &x in &trace[..100] { s.step(x); }
        let snapshot = s;
        for &x in &trace[100..] { s.step(x); }
        let mut restored = snapshot;
        for &x in &trace[100..] { restored.step(x); }
        assert_eq!(s, restored);
        let mut fresh = State::default();
        for &x in &trace { fresh.step(x); }
        assert_eq!(s, fresh);
    }
    #[test] fn simultaneous_single_hit() {
        let mut s = State::default();
        s.fighters[0].x = -40; s.fighters[1].x = 40;
        for _ in 0..20 { s.step([ATTACK, ATTACK]); }
        assert_eq!(s.fighters.map(|f| f.health), [920,920]);
    }
    #[test] fn timer_and_bounds() {
        let mut s = State::default();
        for _ in 0..ROUND_TICKS+1 { s.step([LEFT, RIGHT]); }
        assert_eq!(s.tick, ROUND_TICKS);
        assert_eq!(s.remaining, 0);
        assert_eq!(s.fighters.map(|f| f.x), [-1000,1000]);
    }
}

/// Bounded local rollback history. Inputs are authoritative only when supplied by caller.
#[derive(Debug, PartialEq, Eq)]
pub enum RollbackError { OutsideHistory, RoundEnded }
pub struct Timeline { pub state: State, history: std::collections::VecDeque<(State, [u8;2])>, capacity: usize }
impl Timeline {
    pub fn new(capacity: usize) -> Self { Self { state: State::default(), history: Default::default(), capacity } }
    pub fn advance(&mut self, input: [u8;2]) -> Result<(), RollbackError> {
        let before = self.state;
        self.state.step(input);
        if before.tick == self.state.tick { return Err(RollbackError::RoundEnded); }
        self.history.push_back((before,input));
        while self.history.len() > self.capacity { self.history.pop_front(); }
        Ok(())
    }
    pub fn correct(&mut self, tick: u32, input: [u8;2]) -> Result<(), RollbackError> {
        let i = self.history.iter().position(|(s,_)| s.tick == tick).ok_or(RollbackError::OutsideHistory)?;
        let mut replay: Vec<_> = self.history.iter().skip(i).map(|(_,x)| *x).collect();
        replay[0] = input;
        self.state = self.history[i].0;
        self.history.truncate(i);
        for x in replay { if self.advance(x).is_err() { break; } }
        Ok(())
    }
}
#[cfg(test)]
mod extended_tests {
    use super::*;
    #[test] fn jump_lands_and_reset() {
        let mut s = State::default(); s.step([JUMP,0]); assert!(s.fighters[0].y > 0);
        for _ in 0..60 { s.step([JUMP,0]); } assert_eq!(s.fighters[0].y,0);
        s.reset(); assert_eq!(s,State::default());
    }
    #[test] fn pushboxes_and_unknown_bits() {
        let mut s = State::default(); for _ in 0..100 { s.step([RIGHT,LEFT]); }
        assert_eq!(s.fighters[1].x-s.fighters[0].x,48);
        let mut a = s; let mut b = s; a.step([0x80,0]); b.step([0,0]); assert_eq!(a,b);
    }
    #[test] fn correction_matches_authoritative_trace() {
        let mut t = Timeline::new(32); let mut truth = State::default();
        for i in 0..30 { let x = if i==12 {[JUMP,LEFT]} else {[RIGHT,LEFT]}; truth.step(x); t.advance([RIGHT,LEFT]).unwrap(); }
        assert_ne!(t.state,truth); t.correct(12,[JUMP,LEFT]).unwrap();
        assert_eq!(t.state,truth); assert_eq!(t.state.checksum(),truth.checksum());
    }
    #[test] fn expired_history_rejected() {
        let mut t = Timeline::new(2); for _ in 0..3 { t.advance([0,0]).unwrap(); }
        let before=t.state; assert_eq!(t.correct(0,[JUMP,0]),Err(RollbackError::OutsideHistory)); assert_eq!(before,t.state);
    }
}

#[cfg(test)]
mod defense_tests {
    use super::*;
    #[test] fn grounded_guard_blocks_normal() {
        let mut s = State::default(); s.fighters[0].x = -40; s.fighters[1].x = 40;
        for _ in 0..4 { s.step([ATTACK, GUARD]); }
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test] fn attacking_fighter_cannot_cancel_into_guard() {
        let mut s = State::default(); s.fighters[0].x = -40; s.fighters[1].x = 40;
        s.step([ATTACK,ATTACK]); for _ in 0..3 { s.step([0,GUARD]); }
        assert_eq!(s.fighters.map(|f| f.health),[920,920]);
    }
}

pub mod rollback;

pub mod peer;

pub mod wire;

pub mod transport;

pub mod replay;
pub mod training;
