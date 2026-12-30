//! Experimental original move rules, measured in 60 Hz simulation ticks.
//! Numeric values are provisional, not approved balance decisions.

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Move { #[default] None=0, Light=1, Heavy=2, Low=3, Parry=4 }
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stun { #[default] None=0, Hit=1, Block=2, Parried=3 }
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultKind { #[default] None=0, Hit=1, Blocked=2, Parried=3, ParrySuccess=4 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Mid, Overhead, Low }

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
            _ => None,
        }
    }
    pub fn total(self) -> u8 {
        if self==Self::Parry { 18 } else { self.data().map_or(0, |d|d.total) }
    }
}

/// Phase index for the HUD. Parry ages 1–4 are active.
pub fn phase(action:Move,age:u8,stun:Stun,stun_left:u8) -> u8 {
    if stun_left>0 {
        return match stun { Stun::Hit=>4,Stun::Block=>5,Stun::Parried=>6,Stun::None=>0 };
    }
    if action==Move::Parry { return if age<=4 { 2 } else { 3 }; }
    match action.data() {
        Some(data)=>if age<data.active { 1 } else if age==data.active { 2 } else { 3 },
        None=>0,
    }
}

/// The edge order is deliberate: guard+light = parry, heavy, crouch+light, light.
/// Holding attack does not retrigger. Simultaneous left/right cancels movement.
pub fn requested(bits:u8,previous:u8,grounded:bool) -> Move {
    use crate::{ATTACK,HEAVY,CROUCH,GUARD};
    let edge=bits & !previous;
    if grounded && bits & GUARD!=0 && bits & CROUCH==0 && edge & ATTACK!=0 { return Move::Parry; }
    if bits & GUARD!=0 { return Move::None; }
    if grounded && edge & HEAVY!=0 { return Move::Heavy; }
    if edge & ATTACK!=0 {
        if grounded && bits & CROUCH!=0 { Move::Low } else { Move::Light }
    } else { Move::None }
}

pub fn blocks(level:Level,crouching:bool) -> bool {
    match level { Level::Mid=>true,Level::Overhead=>!crouching,Level::Low=>crouching }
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
    fn mixed_moves_rollback_and_replay_stay_deterministic() {
        let mut lab=LatencyLab::new(State::default());
        let mut truth=State::default();
        let mut trace=Vec::new();
        for f in 0..300u64 {
            let a=match f%41 {0=>HEAVY,12=>ATTACK|CROUCH,24=>ATTACK,_=>RIGHT};
            let b=match f%37 {0=>GUARD|ATTACK,8..=15=>GUARD|CROUCH,25=>HEAVY,_=>LEFT};
            lab.step(a,b).unwrap();
            let before=truth.tick; truth.step([a,b]);
            if truth.tick!=before {trace.push([a,b]);}
        }
        lab.flush().unwrap();
        assert_eq!(lab.peer().state(),truth);
        let replay=Replay::from_inputs(trace).unwrap();
        assert_eq!(Replay::decode(&replay.encode()).unwrap().state_at(replay.len()).unwrap(),truth);
        assert_eq!(truth.canonical_bytes()[0],2);
    }
}
