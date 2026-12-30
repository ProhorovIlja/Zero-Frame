//! Experimental original move rules, measured in 60 Hz simulation ticks.
//! Numeric values are provisional, not approved balance decisions.

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Move { #[default] None=0, Light=1, Heavy=2, Low=3, Parry=4, Throw=5, Dodge=6, Sweep=7, GroundStrike=8 }
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stun { #[default] None=0, Hit=1, Block=2, Parried=3, Grabbed=4, Knockdown=5, Wakeup=6, ThrowRecovery=7, ThrowBreak=8, EscapeStartup=9, EscapeRecovery=10, EscapeRecoil=11 }
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultKind { #[default] None=0, Hit=1, Blocked=2, Parried=3, ParrySuccess=4, ThrowPending=5, ThrowHit=6, ThrowBroken=7, Dodged=8, DodgeSuccess=9, GroundHit=10, EscapeStart=11, EscapeSuccess=12, EscapeBlocked=13, EscapeWhiff=14, EscapeInterrupted=15, EscapeRecoil=16 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Mid, Overhead, Low, Grounded }

pub const THROW_ACTIVE: u8 = 5;
pub const THROW_TOTAL: u8 = 22;
pub const THROW_RANGE: u32 = 80;
pub const THROW_BREAK_TICKS: u8 = 5;
pub const THROW_DAMAGE: u16 = 120;
pub const THROW_RECOVERY: u8 = 12;
pub const THROW_BREAK_RECOVERY: u8 = 10;
pub const KNOCKDOWN_TICKS: u8 = 18;
pub const WAKEUP_TICKS: u8 = 6;
pub const MIN_DOWN_TICKS: u8 = 6;
pub const RISE_ROLL_SPEED: i32 = 9;
pub const GROUND_DAMAGE: u16 = 45;
pub const GROUNDSTOP_TICKS: u8 = 2;
pub const DODGE_TOTAL: u8 = 16;
// Experimental one-charge defensive resource; not final meter policy.
pub const ESCAPE_MIN_HITS:u8=2;
pub const ESCAPE_STARTUP:u8=3;
pub const ESCAPE_MIN_STUN:u8=4;
pub const ESCAPE_RANGE:u32=140;
pub const ESCAPE_PUSH:i32=48;
pub const ESCAPE_SUCCESS_RECOVERY:u8=10;
pub const ESCAPE_FAIL_RECOVERY:u8=18;

pub fn escape_edge(bits:u8,previous:u8)->bool {
    use crate::{GUARD,JUMP,CROUCH,ATTACK,HEAVY};
    bits&GUARD!=0 && bits&(CROUCH|ATTACK|HEAVY)==0 && bits & !previous & JUMP!=0
}
// The slot survives five unfrozen ticks, including the capture tick.
pub const BUFFER_TICKS: u8 = 5;
pub const BLOCKSTOP_TICKS: u8 = 2;
pub const PARRYSTOP_TICKS: u8 = 3;

pub fn impact_stop(action:Move,result:ResultKind)->u8 {
    match result {
        ResultKind::Hit=>match action { Move::Heavy=>5,Move::Low|Move::Sweep=>4,_=>3 },
        ResultKind::GroundHit=>GROUNDSTOP_TICKS,
        ResultKind::Blocked=>BLOCKSTOP_TICKS,
        ResultKind::Parried=>PARRYSTOP_TICKS,
        _=>0,
    }
}

pub fn throw_edge(bits:u8,previous:u8)->bool {
    use crate::{GUARD,HEAVY};
    bits&GUARD!=0 && bits & !previous & HEAVY != 0
}
pub fn protected(stun:Stun,left:u8)->bool {
    left>0 && matches!(stun,Stun::Knockdown | Stun::Wakeup | Stun::Grabbed)
}
pub fn dodge_active(action:Move,age:u8)->bool {
    action==Move::Dodge && (2..=6).contains(&age)
}

#[derive(Clone, Copy, Debug)]
pub struct MoveData {
    pub active: u8,
    pub total: u8,
    pub damage: u16,
    pub range: u32,
    pub hitstun: u8,
    pub blockstun: u8,
    pub level: Level,
}
impl Move {
    pub fn data(self) -> Option<MoveData> {
        match self {
            Self::Light => Some(MoveData { active:4,total:12,damage:80,range:120,hitstun:10,blockstun:6,level:Level::Mid }),
            Self::Heavy => Some(MoveData { active:7,total:24,damage:140,range:145,hitstun:18,blockstun:10,level:Level::Overhead }),
            Self::Low => Some(MoveData { active:5,total:18,damage:65,range:105,hitstun:12,blockstun:7,level:Level::Low }),
            Self::Sweep => Some(MoveData { active:8,total:19,damage:90,range:110,hitstun:KNOCKDOWN_TICKS,blockstun:10,level:Level::Low }),
            Self::GroundStrike => Some(MoveData { active:4,total:18,damage:GROUND_DAMAGE,range:105,hitstun:0,blockstun:0,level:Level::Grounded }),
            _ => None,
        }
    }
    pub fn total(self) -> u8 {
        match self { Self::Parry=>18,Self::Throw=>THROW_TOTAL,Self::Dodge=>DODGE_TOTAL,_=>self.data().map_or(0,|d|d.total) }
    }
}

/// Phase index for the HUD. Parry ages 1–4 are active.
pub fn phase(action:Move,age:u8,stun:Stun,stun_left:u8) -> u8 {
    if stun_left>0 {
        return match stun { Stun::Hit=>4,Stun::Block=>5,Stun::Parried=>6,Stun::Grabbed=>7,Stun::Knockdown=>8,Stun::Wakeup=>9,Stun::ThrowRecovery=>10,Stun::ThrowBreak=>11,Stun::EscapeStartup=>12,Stun::EscapeRecovery=>13,Stun::EscapeRecoil=>14,Stun::None=>0 };
    }
    if action==Move::Parry { return if age<=4 { 2 } else { 3 }; }
    if action==Move::Throw { return if age<THROW_ACTIVE {1}else if age==THROW_ACTIVE {2}else{3}; }
    if action==Move::Dodge { return if age<2 {1}else if age<=6 {2}else{3}; }
    match action.data() {
        Some(data)=>if age<data.active { 1 } else if age==data.active { 2 } else { 3 },
        None=>0,
    }
}

/// Chord priority: throw, parry, dodge, then normal strikes.
/// Holding attack does not retrigger. Simultaneous left/right cancels movement.
pub fn requested(bits:u8,previous:u8,grounded:bool) -> Move {
    use crate::{ATTACK,HEAVY,CROUCH,GUARD,JUMP};
    let edge=bits & !previous;
    if grounded && bits & CROUCH==0 && throw_edge(bits,previous) { return Move::Throw; }
    if grounded && bits & GUARD!=0 && bits & CROUCH==0 && edge & ATTACK!=0 { return Move::Parry; }
    if grounded && bits & GUARD!=0 && bits & CROUCH==0 && edge & JUMP!=0 { return Move::Dodge; }
    if bits & GUARD!=0 { return Move::None; }
    if grounded && bits&CROUCH==0 && edge & (ATTACK|HEAVY)==(ATTACK|HEAVY) { return Move::GroundStrike; }
    if grounded && edge & HEAVY!=0 { return if bits&CROUCH!=0 {Move::Sweep}else{Move::Heavy}; }
    if edge & ATTACK!=0 {
        if grounded && bits & CROUCH!=0 { Move::Low } else { Move::Light }
    } else { Move::None }
}

pub fn blocks(level:Level,crouching:bool) -> bool {
    match level { Level::Mid=>true,Level::Overhead=>!crouching,Level::Low=>crouching,Level::Grounded=>false }
}

/// Consecutive hits scale damage and stun. First hit is full strength.
pub fn scaled(data:MoveData,prior:u8)->(u16,u8) {
    let percent=100u16.saturating_sub(u16::from(prior)*15).max(35);
    (data.damage*percent/100,data.hitstun.saturating_sub(prior.saturating_mul(2)).max(4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,ATTACK,HEAVY,CROUCH,GUARD,JUMP,RIGHT,LEFT,peer::LatencyLab,replay::Replay};
    fn close()->State {
        let mut s=State::default(); s.fighters[0].x=-40; s.fighters[1].x=40; s
    }
    fn strike(input:u8,guard:u8)->State {
        let mut s=close();
        let data=requested(input,0,true).data().unwrap();
        s.step([input,guard]);
        for _ in 1..data.active { s.step([0,guard]); }
        s
    }
    #[test]
    fn exact_active_frames_and_no_repeat_held() {
        for (command,m) in [(ATTACK,Move::Light),(HEAVY,Move::Heavy),(CROUCH|ATTACK,Move::Low)] {
            let d=m.data().unwrap();
            let mut s=close();
            for age in 1..=d.total+5 {
                s.step([command,0]);
                assert_eq!(s.fighters[1].health,if age<d.active {1000}else{1000-d.damage});
                if age==d.active { assert_eq!(s.fighters[1].stun_left,d.hitstun); }
            }
        }
    }
    #[test]
    fn final_recovery_age_is_actionable_on_next_tick() {
        let mut s=State::default(); s.step([ATTACK,0]);
        for _ in 1..Move::Light.total() {s.step([0,0]);}
        assert_eq!(s.fighters[0].age,12);
        s.step([HEAVY,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy);
        assert_eq!(s.fighters[0].age,1);
    }
    #[test]
    fn guard_matrix_and_blockstun() {
        for (command,m) in [(ATTACK,Move::Light),(HEAVY,Move::Heavy),(ATTACK|CROUCH,Move::Low)] {
            let data=m.data().unwrap();
            for (guard,crouch) in [(GUARD,false),(GUARD|CROUCH,true)] {
                let s=strike(command,guard);
                let blocked=blocks(data.level,crouch);
                assert_eq!(s.fighters[1].health,if blocked {1000}else{1000-data.damage});
                assert_eq!(s.fighters[1].stun,if blocked {Stun::Block}else{Stun::Hit});
                assert_eq!(s.fighters[1].stun_left,if blocked {data.blockstun}else{data.hitstun});
                assert_eq!(s.fighters[0].result,if blocked {ResultKind::Blocked}else{ResultKind::Hit});
            }
        }
        let mut s=strike(ATTACK,GUARD);
        let x=s.fighters[1].x;
        s.step([0,RIGHT|HEAVY]);
        assert_eq!(s.fighters[1].x,x);
        assert_eq!(s.fighters[1].action,Move::None);
    }
    #[test]
    fn low_whiffs_jumping_target_and_heavy_outreaches_light() {
        let mut s=close(); s.step([CROUCH|ATTACK,JUMP]);
        for _ in 0..4 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,1000);
        let mut s=close(); s.fighters[0].x=-70; s.fighters[1].x=70;
        let mut t=s; s.step([ATTACK,0]); t.step([HEAVY,0]);
        for _ in 0..6 {s.step([0,0]);t.step([0,0]);}
        assert_eq!(s.fighters[1].health,1000);
        assert_eq!(t.fighters[1].health,860);
    }
    #[test]
    fn parry_succeeds_in_window_but_whiff_has_recovery() {
        let mut s=close();
        s.step([ATTACK,0]);
        s.step([0,0]);s.step([0,GUARD|ATTACK]);s.step([0,0]);
        assert_eq!(s.fighters[1].health,1000);
        assert_eq!(s.fighters[0].result,ResultKind::Parried);
        assert_eq!(s.fighters[0].stun,Stun::Parried);
        assert_eq!(s.fighters[1].result,ResultKind::ParrySuccess);
        let mut s=close(); s.step([HEAVY,GUARD|ATTACK]);
        for _ in 0..6 {s.step([0,GUARD]);}
        assert_eq!(s.fighters[1].health,860);
        assert_eq!(s.fighters[1].stun,Stun::Hit);
    }
    #[test]
    fn hitstun_blocks_actions_and_combo_cancel_scales_damage() {
        let mut s=strike(ATTACK,0);
        let x=s.fighters[1].x;
        s.step([HEAVY,RIGHT|ATTACK|JUMP]);
        for _ in 1..3 {s.step([0,0]);}
        s.step([0,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy);
        assert_eq!(s.fighters[1].x,x);
        assert_eq!(s.fighters[1].y,0);
        assert_eq!(s.fighters[1].action,Move::None);
        for _ in 1..7 {s.step([0,GUARD]);}
        assert_eq!(s.fighters[1].health,801); // 80 + floor(140*85%)
        assert_eq!(s.fighters[1].combo_hits,2);
        assert_eq!(s.fighters[1].combo_damage,199);
        assert_eq!(s.fighters[1].stun_left,16);
        s.step([ATTACK|CROUCH,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy); // no heavy-to-low cancel
        for _ in 0..30 {s.step([0,0]);}
        s.step([ATTACK,0]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.fighters[1].combo_hits,1);
        assert_eq!(s.fighters[1].combo_damage,80);
    }
    #[test]
    fn whiff_and_block_cannot_cancel() {
        let mut blocked=strike(ATTACK,GUARD); blocked.step([HEAVY,0]);
        assert_eq!(blocked.fighters[0].action,Move::Light);
        let mut whiff=State::default(); whiff.step([ATTACK,0]);
        for _ in 0..3 {whiff.step([0,0]);}
        whiff.step([HEAVY,0]); assert_eq!(whiff.fighters[0].action,Move::Light);
    }
    #[test]
    fn impact_freezes_both_without_recontact_and_round_clock_runs() {
        for (command,m,stop) in [(ATTACK,Move::Light,3),(HEAVY,Move::Heavy,5),(ATTACK|CROUCH,Move::Low,4)] {
            let mut s=strike(command,0);
            let d=m.data().unwrap();
            assert_eq!(s.hitstop,stop);
            for remaining in (0..stop).rev() {
                let old=s;
                s.step([RIGHT,LEFT]);
                assert_eq!(s.hitstop,remaining);
                assert_eq!(s.tick,old.tick+1);
                assert_eq!(s.remaining,old.remaining-1);
                for i in 0..2 {
                    assert_eq!((s.fighters[i].x,s.fighters[i].y,s.fighters[i].vy,s.fighters[i].age,s.fighters[i].stun_left,s.fighters[i].health),
                        (old.fighters[i].x,old.fighters[i].y,old.fighters[i].vy,old.fighters[i].age,old.fighters[i].stun_left,old.fighters[i].health));
                }
            }
            s.step([0,0]);
            assert_eq!(s.fighters[0].age,d.active+1);
            assert_eq!(s.fighters[1].stun_left,d.hitstun-1);
            assert_eq!(s.fighters[1].health,1000-d.damage);
        }
        let mut s=close(); s.step([ATTACK,ATTACK]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.hitstop,3); assert_eq!(s.fighters.map(|f| f.health),[920,920]);
    }
    #[test]
    fn block_parry_and_whiff_stop_rules() {
        assert_eq!(strike(ATTACK,GUARD).hitstop,BLOCKSTOP_TICKS);
        let mut s=close(); s.step([ATTACK,0]); s.step([0,0]); s.step([0,GUARD|ATTACK]); s.step([0,0]);
        assert_eq!(s.hitstop,PARRYSTOP_TICKS);
        let mut s=State::default(); s.step([ATTACK,0]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.hitstop,0);
    }
    #[test]
    fn hitstop_buffers_cancel_without_extending_active_or_stun() {
        let mut s=strike(ATTACK,0);
        s.step([HEAVY,0]); assert_eq!(s.fighters[0].buffered,Move::Heavy);
        assert!(s.fighters[0].buffer_cancel);
        for _ in 0..2 {s.step([0,0]);}
        assert_eq!(s.fighters[0].buffer_left,BUFFER_TICKS);
        s.step([0,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy);
        assert_eq!(s.fighters[0].buffer_left,0);
        for _ in 1..7 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,801);
        assert_eq!(s.fighters[1].combo_hits,2);
    }
    #[test]
    fn early_press_or_blockstop_cannot_auto_confirm_cancel() {
        let mut s=close(); s.step([ATTACK,0]);s.step([HEAVY,0]);s.step([0,0]);s.step([0,0]);
        assert_eq!(s.hitstop,3);
        for _ in 0..4 {s.step([0,0]);}
        assert_eq!(s.fighters[0].action,Move::Light);
        let mut s=strike(ATTACK,GUARD);
        s.step([HEAVY,GUARD]); for _ in 0..2 {s.step([0,GUARD]);}
        assert_eq!(s.fighters[0].action,Move::Light);
        assert!(!s.fighters[0].buffer_cancel);
    }
    #[test]
    fn late_recovery_buffer_fires_once_and_expired_buffer_does_not() {
        let mut s=State::default(); s.step([ATTACK,0]);
        for _ in 1..10 {s.step([0,0]);}
        s.step([HEAVY,0]); assert_eq!(s.fighters[0].buffered,Move::Heavy);
        s.step([HEAVY,0]);s.step([HEAVY,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy); assert_eq!(s.fighters[0].age,1);
        for _ in 0..30 {s.step([HEAVY,0]);}
        assert_eq!(s.fighters[0].action,Move::None);
        let mut s=State::default(); s.step([ATTACK,0]); s.step([HEAVY,0]);
        for _ in 0..15 {s.step([HEAVY,0]);}
        assert_eq!(s.fighters[0].action,Move::None);
        assert_eq!(s.fighters[0].buffer_left,0);
    }
    #[test]
    fn newest_strike_replaces_previous_and_guard_clears_slot() {
        let mut s=State::default(); s.step([ATTACK,0]);
        for _ in 1..9 {s.step([0,0]);}
        s.step([HEAVY,0]); s.step([ATTACK|CROUCH,0]);
        assert_eq!(s.fighters[0].buffered,Move::Low);
        s.step([GUARD,0]); s.step([0,0]);
        assert_eq!(s.fighters[0].action,Move::None);
        assert_eq!(s.fighters[0].buffer_left,0);
    }
    #[test]
    fn late_stun_buffer_executes_but_airborne_heavy_waits_for_ground() {
        let mut s=State::default();
        s.fighters[0].stun=Stun::Block;s.fighters[0].stun_left=2;
        s.step([HEAVY,0]);s.step([0,0]);s.step([0,0]);
        assert_eq!(s.fighters[0].action,Move::Heavy);
        let mut s=State::default(); s.fighters[0].stun=Stun::Hit;s.fighters[0].stun_left=1;
        s.fighters[0].buffered=Move::Heavy;s.fighters[0].buffer_left=3;
        s.fighters[0].y=30;s.fighters[0].vy=1;
        for _ in 0..4 {s.step([0,0]);}
        assert_eq!(s.fighters[0].action,Move::None);
        assert_eq!(s.fighters[0].buffer_left,0);
    }
    #[test]
    fn late_hitstop_input_correction_preserves_full_state() {
        use crate::rollback::Session;
        let s=close();let mut predicted=Session::new(s,32);let mut truth=Session::new(s,32);
        for f in 0..20 {
            let a=if f==0 {ATTACK}else{0};
            predicted.advance([a,0]).unwrap();
            truth.advance([if f==5 {HEAVY}else{a},0]).unwrap();
        }
        assert_ne!(predicted.state(),truth.state());
        predicted.correct(5,[HEAVY,0]).unwrap();
        assert_eq!(predicted.state(),truth.state());
        assert_eq!(truth.state().fighters[1].health,801);
    }
    #[test]
    fn simultaneous_different_impacts_use_max_stop_and_air_motion_freezes() {
        let mut s=close();s.step([HEAVY,0]);
        for _ in 0..2 {s.step([0,0]);}
        s.step([0,ATTACK]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.fighters.map(|f| f.health),[920,860]);
        assert_eq!(s.hitstop,5);
        let mut s=close();s.fighters[0].y=30;s.fighters[0].vy=1;
        s.step([ATTACK,0]);for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.hitstop,3);
        let y=s.fighters[0].y;let vy=s.fighters[0].vy;s.step([0,0]);
        assert_eq!((s.fighters[0].y,s.fighters[0].vy),(y,vy));
    }
    #[test]
    fn replay_seek_inside_hitstop_restores_buffer() {
        let mut trace=vec![[RIGHT,LEFT];12];
        trace.push([ATTACK,0]);trace.extend([[0,0];3]);trace.push([HEAVY,0]);
        trace.extend([[0,0];16]);
        let replay=Replay::from_inputs(trace).unwrap();
        let restored=Replay::decode(&replay.encode()).unwrap();
        let mut state=restored.state_at(17).unwrap();
        assert_eq!(state.hitstop,2);assert_eq!(state.fighters[0].buffered,Move::Heavy);
        for &input in &restored.inputs()[17..] {state.step(input);}
        assert_eq!(state.checksum(),restored.final_checksum());
        assert_eq!(state.fighters[1].health,801);
    }
    #[test]
    fn clock_expiration_and_ko_clear_hitstop_and_buffer() {
        let mut s=strike(ATTACK,0);s.remaining=1;
        s.step([HEAVY,0]);assert_eq!(s.remaining,0);assert_eq!(s.hitstop,0);
        assert_eq!(s.fighters[0].buffer_left,0);
        let mut s=close();s.fighters[1].health=80;s.step([ATTACK,0]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,0);assert_eq!(s.hitstop,0);
        let tick=s.tick;s.step([HEAVY,0]);assert_eq!(s.tick,tick);
    }
    fn grab(defender_input:u8)->State {
        let mut s=close(); s.step([GUARD|HEAVY,defender_input]);
        for _ in 1..THROW_ACTIVE {s.step([0,defender_input]);}
        s
    }
    #[test]
    fn throw_bypasses_guard_and_has_real_break_window() {
        let mut s=grab(GUARD);
        assert_eq!(s.throw_hold.unwrap().remaining,THROW_BREAK_TICKS);
        assert_eq!(s.fighters[1].health,1000);
        let x=s.fighters[1].x;
        for _ in 1..THROW_BREAK_TICKS {s.step([0,LEFT|JUMP]);}
        assert_eq!(s.fighters[1].health,1000);
        assert_eq!(s.fighters[1].x,x);
        s.step([0,0]);
        assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters[1].health,1000-THROW_DAMAGE);
        assert_eq!(s.fighters[1].stun,Stun::Knockdown);
        assert_eq!(s.fighters[0].stun,Stun::ThrowRecovery);
        assert_eq!(s.fighters[1].stun_left,KNOCKDOWN_TICKS);
    }
    #[test]
    fn throw_tech_last_frame_and_simultaneous_throw() {
        let mut s=grab(GUARD);
        for _ in 1..THROW_BREAK_TICKS {s.step([0,GUARD]);}
        s.step([0,GUARD|HEAVY]);
        assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters.map(|f| f.health),[1000,1000]);
        assert!(s.fighters.iter().all(|f| f.stun==Stun::ThrowBreak && f.result==ResultKind::ThrowBroken));
        let s=grab(GUARD|HEAVY);
        assert_eq!(s.throw_hold,None);
        assert!(s.fighters.iter().all(|f| f.stun==Stun::ThrowBreak));
    }
    #[test]
    fn held_heavy_cannot_tech_and_contact_edge_can() {
        let mut s=grab(HEAVY);
        assert!(s.throw_hold.is_some());
        for _ in 0..THROW_BREAK_TICKS {s.step([0,GUARD|HEAVY]);}
        assert_eq!(s.fighters[1].health,880); // no fresh heavy edge
        let mut s=close(); s.step([GUARD|HEAVY,0]);
        for _ in 1..THROW_ACTIVE-1 {s.step([0,0]);}
        s.step([0,GUARD|HEAVY]);
        assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters[1].stun,Stun::ThrowBreak);
    }
    #[test]
    fn strikes_beat_same_frame_throw_and_air_stun_are_not_grabbable() {
        let mut s=close(); s.step([GUARD|HEAVY,0]); s.step([0,ATTACK]);
        for _ in 0..3 {s.step([0,0]);}
        assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters[0].health,920);
        assert_eq!(s.fighters[0].stun,Stun::Hit);
        let s=grab(JUMP); assert_eq!(s.throw_hold,None);
        let mut s=close(); s.fighters[1].stun=Stun::Block; s.fighters[1].stun_left=10;
        s.step([GUARD|HEAVY,GUARD]);
        for _ in 1..THROW_ACTIVE {s.step([0,GUARD]);}
        assert_eq!(s.throw_hold,None);
    }
    #[test]
    fn dodge_evades_strike_in_window_but_not_throw_or_recovery() {
        let mut s=close(); s.step([ATTACK,0]); s.step([0,GUARD|JUMP]);
        for _ in 0..2 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,1000);
        assert_eq!(s.fighters[0].result,ResultKind::Dodged);
        assert_eq!(s.fighters[1].result,ResultKind::DodgeSuccess);
        assert_eq!(s.fighters[1].y,0);
        let mut s=close(); s.step([HEAVY,GUARD|JUMP]);
        for _ in 0..6 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,860);
        let mut s=close(); s.step([GUARD|HEAVY,0]); s.step([0,GUARD|JUMP]);
        for _ in 0..3 {s.step([0,0]);}
        assert!(s.throw_hold.is_some());
    }
    #[test]
    fn knockdown_and_wakeup_are_bounded_and_protected() {
        let mut s=grab(0);
        for _ in 0..THROW_BREAK_TICKS {s.step([0,0]);}
        let health=s.fighters[1].health;
        for i in 0..KNOCKDOWN_TICKS {
            if i==KNOCKDOWN_TICKS-1 {
                s.fighters[0].action=Move::Light;
                s.fighters[0].age=3;
                s.fighters[0].stun=Stun::None;
                s.fighters[0].stun_left=0;
            }
            s.step([0,JUMP|HEAVY]);
        }
        assert_eq!(s.fighters[1].health,health);
        assert_eq!(s.fighters[1].stun,Stun::Wakeup);
        assert_eq!(s.fighters[1].stun_left,WAKEUP_TICKS);
        for i in 0..WAKEUP_TICKS {
            if i==WAKEUP_TICKS-1 {
                s.fighters[0].action=Move::Throw;
                s.fighters[0].age=THROW_ACTIVE-1;
            }
            s.step([0,GUARD|HEAVY]);
        }
        assert_eq!(s.fighters[1].stun,Stun::None);
        assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters[1].health,health);
        s.step([0,0]);s.step([0,JUMP]);
        assert!(s.fighters[1].y>0);
    }
    #[test]
    fn timer_expires_during_grab_without_late_damage() {
        let mut s=close(); s.remaining=THROW_ACTIVE as u32+1;
        s.step([GUARD|HEAVY,0]);
        for _ in 0..THROW_ACTIVE {s.step([0,0]);}
        assert_eq!(s.remaining,0); assert_eq!(s.throw_hold,None);
        assert_eq!(s.fighters[1].health,1000);
        for _ in 0..10 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn rollback_late_throw_tech_reverses_knockdown() {
        use crate::rollback::Session;
        let s=close(); let mut a=Session::new(s,32); let mut truth=Session::new(s,32);
        for frame in 0..20u64 {
            let input=if frame==0 {GUARD|HEAVY}else{0};
            a.advance([input,0]).unwrap();
            truth.advance([input,if frame==8 {GUARD|HEAVY}else{0}]).unwrap();
        }
        assert_eq!(a.state().fighters[1].health,880);
        a.correct(8,[0,GUARD|HEAVY]).unwrap();
        assert_eq!(a.state(),truth.state());
        assert_eq!(a.state().fighters[1].health,1000);
    }
    fn unfrozen(s:&mut State) {
        while s.hitstop>0 {s.step([0,0]);}
    }
    fn down_at(left:u8)->State {
        let mut s=close();s.fighters[1].stun=Stun::Knockdown;s.fighters[1].stun_left=left;s
    }
    #[test]
    fn sweep_has_low_guard_matrix_and_knockdown() {
        let s=strike(CROUCH|HEAVY,0);
        assert_eq!(s.fighters[0].action,Move::Sweep);
        assert_eq!(s.fighters[1].health,910);
        assert_eq!(s.fighters[1].stun,Stun::Knockdown);
        assert_eq!(s.fighters[1].stun_left,KNOCKDOWN_TICKS);
        assert_eq!(s.hitstop,4);
        let s=strike(CROUCH|HEAVY,GUARD);
        assert_eq!(s.fighters[1].stun,Stun::Knockdown);
        let s=strike(CROUCH|HEAVY,GUARD|CROUCH);
        assert_eq!(s.fighters[1].health,1000);assert_eq!(s.fighters[1].stun,Stun::Block);
        assert_eq!(s.fighters[1].stun_left,10);
        let mut s=close();s.fighters[0].action=Move::Sweep;s.fighters[0].age=7;
        s.fighters[1].y=5;s.step([0,0]);assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn ground_strike_chord_requires_both_fresh_and_grounded() {
        assert_eq!(requested(ATTACK|HEAVY,0,true),Move::GroundStrike);
        assert_eq!(requested(ATTACK|HEAVY,ATTACK,true),Move::Heavy);
        assert_eq!(requested(ATTACK|HEAVY,HEAVY,true),Move::Light);
        assert_eq!(requested(ATTACK|HEAVY,0,false),Move::Light);
        assert_eq!(requested(ATTACK|HEAVY|CROUCH,0,true),Move::Sweep);
        assert_eq!(requested(ATTACK|HEAVY|GUARD,0,true),Move::Throw);
    }
    #[test]
    fn sweep_followup_hits_once_without_extending_down_time() {
        let mut s=strike(CROUCH|HEAVY,0);unfrozen(&mut s);
        for _ in 0..11 {s.step([0,0]);}
        assert_eq!(s.fighters[0].age,19);assert_eq!(s.fighters[1].stun_left,7);
        s.step([ATTACK|HEAVY,0]);
        for _ in 0..3 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,865);
        assert!(s.fighters[1].ground_hit);assert_eq!(s.fighters[1].stun_left,3);
        assert_eq!(s.fighters[0].result,ResultKind::GroundHit);assert_eq!(s.hitstop,GROUNDSTOP_TICKS);
        assert_eq!(s.fighters[1].combo_damage,GROUND_DAMAGE);
        unfrozen(&mut s);
        // Artificial second active contact while still down: cap is explicit,
        // not an accidental consequence of current recovery durations.
        s.fighters[0].action=Move::GroundStrike;s.fighters[0].age=3;
        s.step([0,0]);assert_eq!(s.fighters[1].health,865);
        assert_eq!(s.fighters[1].stun_left,2);
        s.step([0,0]);s.step([0,0]);assert_eq!(s.fighters[1].stun,Stun::Wakeup);
        assert!(!s.fighters[1].ground_hit);
    }
    #[test]
    fn throw_also_allows_ground_hit_but_not_ordinary_strike() {
        let mut s=grab(0);
        for _ in 0..THROW_BREAK_TICKS {s.step([0,0]);}
        for _ in 0..THROW_RECOVERY {s.step([0,0]);}
        s.step([ATTACK|HEAVY,0]);for _ in 0..3 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,835);assert!(s.fighters[1].ground_hit);
        let mut s=down_at(10);
        s.fighters[0].action=Move::Heavy;s.fighters[0].age=6;s.step([0,0]);
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn ground_strike_whiffs_standing_airborne_out_of_range_or_wakeup() {
        let mut s=strike(ATTACK|HEAVY,0);assert_eq!(s.fighters[1].health,1000);assert_eq!(s.hitstop,0);
        s=down_at(10);s.fighters[0].x=-200;s.step([ATTACK|HEAVY,0]);
        for _ in 0..3 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,1000);
        for (stun,left,y) in [(Stun::Wakeup,4,0),(Stun::Knockdown,1,0),(Stun::None,0,8)] {
            let mut s=close();s.fighters[1].stun=stun;s.fighters[1].stun_left=left;s.fighters[1].y=y;
            s.fighters[0].action=Move::GroundStrike;s.fighters[0].age=3;
            s.step([0,0]);assert_eq!(s.fighters[1].health,1000);
        }
    }
    #[test]
    fn quick_rise_requires_minimum_and_fresh_jump_not_held_input() {
        let mut s=down_at(KNOCKDOWN_TICKS);
        for _ in 0..7 {s.step([0,JUMP]);}
        assert_eq!(s.fighters[1].stun,Stun::Knockdown);assert_eq!(s.fighters[1].stun_left,11);
        s.step([0,0]);s.step([0,JUMP]);
        assert_eq!(s.fighters[1].stun,Stun::Wakeup);
        assert_eq!(s.fighters[1].stun_left,WAKEUP_TICKS);assert_eq!(s.fighters[1].rise_dir,0);
        for _ in 0..WAKEUP_TICKS {s.step([0,JUMP]);}
        s.step([0,JUMP]);assert_eq!(s.fighters[1].y,0); // no repeated jump
        s.step([0,0]);s.step([0,JUMP]);assert!(s.fighters[1].y>0);
    }
    #[test]
    fn same_tick_quick_rise_prevents_ground_strike() {
        let mut s=down_at(KNOCKDOWN_TICKS-MIN_DOWN_TICKS);
        s.fighters[0].action=Move::GroundStrike;s.fighters[0].age=3;
        let mut hit=s;hit.step([0,0]);assert_eq!(hit.fighters[1].health,955);
        s.step([0,JUMP]);assert_eq!(s.fighters[1].health,1000);
        assert_eq!(s.fighters[1].stun,Stun::Wakeup);
        assert_eq!(s.hitstop,0);
    }
    #[test]
    fn directional_rise_roll_is_fixed_in_world_space_and_protected() {
        let mut s=down_at(12);let x=s.fighters[1].x;
        s.step([0,RIGHT|JUMP]);assert_eq!(s.fighters[1].rise_dir,1);
        assert_eq!(s.fighters[1].x,x);
        for i in 0..WAKEUP_TICKS {
            if i==0 {s.fighters[0].action=Move::Heavy;s.fighters[0].age=6;}
            s.step([0,LEFT|JUMP]);
            assert_eq!(s.fighters[1].x,x+i32::from(i+1)*RISE_ROLL_SPEED);
            assert_eq!(s.fighters[1].health,1000);
        }
        assert_eq!(s.fighters[1].stun,Stun::None);assert_eq!(s.fighters[1].rise_dir,0);
        let mut s=down_at(12);s.fighters[1].x=995;s.step([0,RIGHT|JUMP]);
        for _ in 0..WAKEUP_TICKS {s.step([0,0]);}
        assert_eq!(s.fighters[1].x,1000);
        let mut s=down_at(12);s.step([0,LEFT|RIGHT|JUMP]);assert_eq!(s.fighters[1].rise_dir,0);
    }
    #[test]
    fn recovery_roll_toward_opponent_respects_pushbox_and_cannot_attack() {
        let mut s=down_at(12);s.step([0,LEFT|JUMP]);
        for _ in 0..WAKEUP_TICKS {
            s.step([0,ATTACK]);
            assert!(s.fighters[1].x-s.fighters[0].x>=48);
            assert_eq!(s.fighters[1].action,Move::None);
        }
        assert_eq!(s.fighters[1].stun,Stun::None);
        assert_eq!(s.fighters[1].rise_dir,0);
    }
    #[test]
    fn ground_ko_is_clamped_and_roll_stops_at_round_end() {
        let mut s=down_at(12);s.fighters[1].health=20;
        s.fighters[0].action=Move::GroundStrike;s.fighters[0].age=3;s.step([0,0]);
        assert_eq!(s.fighters[1].health,0);assert_eq!(s.fighters[1].combo_damage,20);
        assert_eq!(s.hitstop,0);let before=s;s.step([0,JUMP]);assert_eq!(s,before);
        let mut s=down_at(12);s.remaining=2;s.step([0,RIGHT|JUMP]);
        s.step([0,0]);assert_eq!(s.remaining,0);assert_eq!(s.fighters[1].rise_dir,0);
        let before=s;s.step([0,0]);assert_eq!(s,before);s.reset();assert_eq!(s,State::default());
    }
    #[test]
    fn normal_strike_can_hit_after_wakeup_but_not_final_locked_tick() {
        let mut s=down_at(12);s.step([0,JUMP]);
        for _ in 1..WAKEUP_TICKS {s.step([0,0]);}
        s.fighters[0].action=Move::Light;s.fighters[0].age=3;
        s.step([0,0]);assert_eq!(s.fighters[1].health,1000);assert_eq!(s.fighters[1].stun,Stun::None);
        s.fighters[0].age=3;s.step([0,0]);assert_eq!(s.fighters[1].health,920);
    }
    #[test]
    fn rollback_rise_correction_reverses_ground_damage_and_rolls() {
        use crate::rollback::Session;
        let mut start=down_at(12);
        start.fighters[0].action=Move::GroundStrike;start.fighters[0].age=3;
        let mut predicted=Session::new(start,32);let mut truth=Session::new(start,32);
        for f in 0..10 {predicted.advance([0,0]).unwrap();truth.advance([0,if f==0 {RIGHT|JUMP}else{0}]).unwrap();}
        assert_eq!(predicted.state().fighters[1].health,955);
        predicted.correct(0,[0,RIGHT|JUMP]).unwrap();
        assert_eq!(predicted.state(),truth.state());assert_eq!(truth.state().fighters[1].health,1000);
    }
    #[test]
    fn replay_seek_restores_sweep_ground_hit_and_rise_roll() {
        let mut trace=vec![[RIGHT,LEFT];12];trace.push([CROUCH|HEAVY,0]);
        trace.extend([[0,0];7+4+11]);trace.push([ATTACK|HEAVY,0]);trace.extend([[0,0];3]);
        trace.extend([[0,0];2]);trace.push([0,RIGHT|JUMP]);trace.extend([[0,0];8]);
        let replay=Replay::from_inputs(trace).unwrap();
        let decoded=Replay::decode(&replay.encode()).unwrap();
        let mut s=decoded.state_at(39).unwrap();
        assert!(s.fighters[1].ground_hit);assert_eq!(s.fighters[1].health,865);
        assert_eq!(decoded.state_at(42).unwrap().fighters[1].rise_dir,1);
        for &input in &decoded.inputs()[39..] {s.step(input);}
        assert_eq!(s.checksum(),decoded.final_checksum());
    }
    fn combo()->State {
        let mut s=strike(ATTACK,0);
        s.step([HEAVY,0]);unfrozen(&mut s);
        s.step([0,0]);for _ in 1..7 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,801);assert_eq!(s.fighters[1].combo_hits,2);
        s
    }
    fn escape_setup()->State {
        let mut s=close();s.fighters[1].stun=Stun::Hit;s.fighters[1].stun_left=12;
        s.fighters[1].combo_hits=2;s.fighters[1].combo_damage=199;s.fighters[1].health=801;s
    }
    #[test]
    fn escape_from_real_combo_queues_during_stop_and_separates_without_damage() {
        let mut s=combo();assert_eq!(s.hitstop,5);
        let x=s.fighters.map(|f| f.x);
        s.step([0,GUARD|JUMP]);
        assert!(s.fighters[1].escape_queued);assert!(s.fighters[1].escape_available);
        unfrozen(&mut s);assert_eq!(s.fighters[1].stun,Stun::Hit);
        s.step([0,0]);assert_eq!(s.fighters[1].stun,Stun::EscapeStartup);
        assert_eq!(s.fighters[1].stun_left,ESCAPE_STARTUP);assert!(!s.fighters[1].escape_available);
        for _ in 0..ESCAPE_STARTUP {s.step([0,0]);}
        assert_eq!(s.fighters[1].result,ResultKind::EscapeSuccess);
        assert_eq!(s.fighters[0].result,ResultKind::EscapeRecoil);
        assert_eq!(s.fighters.map(|f| f.health),[1000,801]);
        assert_eq!(s.fighters.map(|f| f.x),[x[0]-ESCAPE_PUSH,x[1]+ESCAPE_PUSH]);
        assert_eq!(s.fighters.map(|f| f.stun_left),[ESCAPE_SUCCESS_RECOVERY;2]);
        assert!(!s.fighters[1].escape_queued);assert!(s.fighters[0].escape_available);
        for _ in 0..ESCAPE_SUCCESS_RECOVERY {s.step([0,0]);}
        assert!(s.fighters.iter().all(|f|f.stun==Stun::None));
    }
    #[test]
    fn escape_is_explicit_and_needs_two_hits_remaining_stun_and_charge() {
        let mut s=strike(ATTACK,0);s.step([0,GUARD|JUMP]);
        assert!(!s.fighters[1].escape_queued);unfrozen(&mut s);s.step([0,0]);
        assert!(s.fighters[1].escape_available);
        for (stun,hits,left,charge) in [(Stun::Block,2,12,true),(Stun::Hit,1,12,true),
            (Stun::Hit,2,3,true),(Stun::Hit,2,12,false),(Stun::Knockdown,2,12,true),
            (Stun::Grabbed,2,12,true),(Stun::Wakeup,2,6,true)] {
            let mut s=escape_setup();s.fighters[1].stun=stun;s.fighters[1].combo_hits=hits;
            s.fighters[1].stun_left=left;s.fighters[1].escape_available=charge;
            s.step([0,GUARD|JUMP]);
            assert_ne!(s.fighters[1].stun,Stun::EscapeStartup);
            assert_eq!(s.fighters[1].escape_available,charge);
        }
        let mut s=escape_setup();s.fighters[1].health=1;s.step([0,0]);
        assert!(s.fighters[1].escape_available);assert_eq!(s.fighters[1].stun,Stun::Hit);
        let mut s=escape_setup();s.fighters[1].health=999;s.step([0,GUARD|JUMP]);
        assert!(!s.fighters[1].escape_available);
    }
    #[test]
    fn held_or_ambiguous_chord_does_not_spend_and_neutral_dodge_unchanged() {
        let mut s=escape_setup();s.fighters[1].previous=GUARD|JUMP;s.step([0,GUARD|JUMP]);
        assert!(s.fighters[1].escape_available);
        for command in [GUARD|JUMP|ATTACK,GUARD|JUMP|HEAVY,GUARD|JUMP|CROUCH] {
            let mut s=escape_setup();s.step([0,command]);assert!(s.fighters[1].escape_available);
        }
        let mut s=close();s.step([0,GUARD|JUMP]);
        assert_eq!(s.fighters[1].action,Move::Dodge);assert!(s.fighters[1].escape_available);
    }
    #[test]
    fn blocked_escape_spends_charge_and_is_punishable() {
        let mut s=escape_setup();s.step([GUARD,GUARD|JUMP]);
        for _ in 0..ESCAPE_STARTUP {s.step([GUARD,0]);}
        assert_eq!(s.fighters[1].result,ResultKind::EscapeBlocked);
        assert_eq!(s.fighters[1].stun_left,ESCAPE_FAIL_RECOVERY);
        assert_eq!(s.fighters[0].stun,Stun::None);assert!(!s.fighters[1].escape_available);
        s.step([ATTACK,GUARD]);for _ in 1..4 {s.step([0,GUARD]);}
        assert_eq!(s.fighters[1].health,721);assert_eq!(s.fighters[1].stun,Stun::Hit);
        assert_eq!(s.fighters[1].combo_hits,1);
    }
    #[test]
    fn whiff_range_dodge_parry_and_protected_target() {
        for kind in 0..4 {
            let mut s=escape_setup();s.step([0,GUARD|JUMP]);
            for _ in 1..ESCAPE_STARTUP {s.step([0,0]);}
            match kind {
                0=>s.fighters[0].x=-400,
                1=>{s.fighters[0].action=Move::Dodge;s.fighters[0].age=2;},
                2=>{s.fighters[0].action=Move::Parry;s.fighters[0].age=1;},
                _=>{s.fighters[0].stun=Stun::Wakeup;s.fighters[0].stun_left=4;}
            }
            s.step([0,0]);assert_eq!(s.fighters[1].result,ResultKind::EscapeWhiff);
            assert_eq!(s.fighters[1].stun_left,ESCAPE_FAIL_RECOVERY);assert!(!s.fighters[1].escape_available);
            assert_eq!(s.fighters.map(|f|f.health),[1000,801]);
        }
    }
    #[test]
    fn interrupt_during_startup_or_on_pulse_preserves_combo_and_spends() {
        for delay in 0..=ESCAPE_STARTUP {
            let mut s=escape_setup();
            for f in 0..=delay {
                if f==delay {s.fighters[0].action=Move::Light;s.fighters[0].age=3;}
                s.step([0,if f==0 {GUARD|JUMP}else{0}]);
            }
            assert_eq!(s.fighters[1].health,745); // third hit: 70% of light
            assert_eq!(s.fighters[1].combo_hits,3);
            assert_eq!(s.fighters[1].result,ResultKind::EscapeInterrupted);
            assert_eq!(s.fighters[1].stun,Stun::Hit);
            assert!(!s.fighters[1].escape_available);
        }
    }
    #[test]
    fn simultaneous_escapes_have_symmetric_single_separation() {
        let mut s=escape_setup();s.fighters[0].stun=Stun::Hit;s.fighters[0].stun_left=12;s.fighters[0].combo_hits=2;
        s.step([GUARD|JUMP,GUARD|JUMP]);for _ in 0..ESCAPE_STARTUP {s.step([0,0]);}
        assert_eq!(s.fighters.map(|f|f.x),[-88,88]);
        assert!(s.fighters.iter().all(|f| f.result==ResultKind::EscapeSuccess && !f.escape_available && f.stun_left==ESCAPE_SUCCESS_RECOVERY));
    }
    #[test]
    fn air_escape_preserves_gravity_and_wall_clamps() {
        let mut s=escape_setup();s.fighters[0].x=900;s.fighters[1].x=950;
        for f in &mut s.fighters {f.y=60;f.vy=2;f.motion.air_used=true;}
        s.step([0,GUARD|JUMP]);for _ in 0..ESCAPE_STARTUP {s.step([0,0]);}
        assert_eq!(s.fighters[1].result,ResultKind::EscapeSuccess);
        assert_eq!(s.fighters[0].x,852);assert_eq!(s.fighters[1].x,998);
        assert!(s.fighters.iter().all(|f| f.y==56 && f.vy==-6 && f.motion.air_used));
        let mut s=escape_setup();s.fighters[0].x=940;s.fighters[1].x=990;
        s.step([0,GUARD|JUMP]);for _ in 0..ESCAPE_STARTUP {s.step([0,0]);}
        assert_eq!(s.fighters[1].x,1000);assert_eq!(s.fighters[0].x,892);
    }
    #[test]
    fn spent_charge_does_not_recharge_and_reset_restores_it() {
        let mut s=escape_setup();s.step([0,GUARD|JUMP]);for _ in 0..ESCAPE_STARTUP {s.step([0,0]);}
        for _ in 0..300 {s.step([0,0]);}
        s.fighters[1].stun=Stun::Hit;s.fighters[1].stun_left=12;s.fighters[1].combo_hits=2;
        s.step([0,GUARD|JUMP]);assert_eq!(s.fighters[1].stun,Stun::Hit);assert!(!s.fighters[1].escape_available);
        s.reset();assert!(s.fighters.iter().all(|f| f.escape_available && !f.escape_queued));
    }
    #[test]
    fn timer_clears_queued_escape_without_spending() {
        let mut s=combo();s.remaining=1;s.step([0,GUARD|JUMP]);
        assert_eq!(s.remaining,0);assert!(!s.fighters[1].escape_queued);assert!(s.fighters[1].escape_available);
        let before=s;s.step([0,GUARD|JUMP]);assert_eq!(s,before);
    }
    #[test]
    fn terminal_round_cannot_activate_or_finish_escape() {
        let mut s=escape_setup();s.fighters[1].health=0;
        assert!(!s.fighters[1].escape_ready());let before=s;s.step([0,GUARD|JUMP]);assert_eq!(s,before);
        let mut s=escape_setup();s.remaining=2;s.step([0,GUARD|JUMP]);
        assert!(!s.fighters[1].escape_available);s.step([0,0]);assert_eq!(s.remaining,0);
        let before=s;for _ in 0..10 {s.step([0,0]);}assert_eq!(s,before);
        assert_ne!(s.fighters[1].result,ResultKind::EscapeSuccess);
    }
    #[test]
    fn late_rollback_reconstructs_queued_escape_and_replay_seek() {
        use crate::rollback::Session;
        let mut trace=vec![[RIGHT,LEFT];12];trace.push([ATTACK,0]);trace.extend([[0,0];3]);
        trace.push([HEAVY,0]);trace.extend([[0,0];9]); // second hit at frame 25
        trace.push([0,GUARD|JUMP]);trace.extend([[0,0];24]);
        let replay=Replay::from_inputs(trace.clone()).unwrap();
        let decoded=Replay::decode(&replay.encode()).unwrap();
        let state=decoded.state_at(27).unwrap();
        assert!(state.fighters[1].escape_queued);
        assert_eq!(decoded.state_at(35).unwrap().fighters[1].result,ResultKind::EscapeSuccess);
        let mut predicted=Session::new(State::default(),64);
        for (i,&input) in trace.iter().enumerate(){predicted.advance(if i==26 {[0,0]}else{input}).unwrap();}
        assert_ne!(predicted.state().checksum(),decoded.final_checksum());
        predicted.correct(26,[0,GUARD|JUMP]).unwrap();
        assert_eq!(predicted.state().checksum(),decoded.final_checksum());
        let mut restored=state;
        for &input in &decoded.inputs()[27..] {restored.step(input);}
        assert_eq!(restored.checksum(),decoded.final_checksum());
    }
    #[test]
    fn mixed_moves_rollback_and_replay_stay_deterministic() {
        let mut lab=LatencyLab::new(State::default());
        let mut truth=State::default();
        let mut trace=Vec::new();
        for f in 0..300u64 {
            let a=match f%41 {0=>GUARD|HEAVY,12=>ATTACK|CROUCH,24=>ATTACK,32=>GUARD|JUMP,_=>RIGHT};
            let b=match f%37 {0=>GUARD|ATTACK,8..=15=>GUARD|CROUCH,25=>GUARD|HEAVY,31=>GUARD|JUMP,_=>LEFT};
            lab.step(a,b).unwrap();
            let before=truth.tick; truth.step([a,b]);
            if truth.tick!=before {trace.push([a,b]);}
        }
        lab.flush().unwrap();
        assert_eq!(lab.peer().state(),truth);
        let replay=Replay::from_inputs(trace).unwrap();
        assert_eq!(Replay::decode(&replay.encode()).unwrap().state_at(replay.len()).unwrap(),truth);
        assert_eq!(truth.canonical_bytes()[0],7);
    }
}
