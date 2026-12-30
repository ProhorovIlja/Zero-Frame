//! Bounded rollback-owned presentation markers. Never consulted by combat rules.
use crate::{Fighter,combat::ResultKind,geometry};
pub const LIFETIME:u32=14;
pub const COUNT:usize=4;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Impact {
    pub kind:ResultKind,pub tick:u32,pub x:i32,pub y:i32,pub facing:i8,
}
impl Impact {
    pub fn new(kind:ResultKind,tick:u32,x:i32,y:i32,facing:i8)->Self{Self{kind,tick,x,y,facing}}
    pub fn age(self,tick:u32)->Option<u32>{
        if self.kind==ResultKind::None{return None;}
        tick.checked_sub(self.tick).filter(|&age|age<LIFETIME)
    }
    pub fn canonical(self)->[u8;14]{
        let mut b=[0;14];b[0]=self.kind as u8;b[1]=self.facing as u8;
        b[2..6].copy_from_slice(&self.tick.to_le_bytes());b[6..10].copy_from_slice(&self.x.to_le_bytes());b[10..14].copy_from_slice(&self.y.to_le_bytes());b
    }
}
/// First overlapping hurt volume in the authoritative order. Closed edges
/// produce a valid zero-width intersection; mirrored coordinates remain exact.
pub fn contact_point(a:&Fighter,b:&Fighter)->(i32,i32){
    if let Some(hit)=geometry::strikebox(a){
        if let Some(hurt)=geometry::hurtboxes(b).find(|r|hit.overlaps(*r)){
            return ((hit.left.max(hurt.left)+hit.right.min(hurt.right))/2,
                (hit.bottom.max(hurt.bottom)+hit.top.min(hurt.top))/2);
        }
    }
    midpoint(a,b)
}
pub fn midpoint(a:&Fighter,b:&Fighter)->(i32,i32){((a.x+b.x)/2,(a.y+b.y)/2+48)}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{State,ATTACK,GUARD,HEAVY,JUMP,RIGHT,LEFT,combat::{self,Stun},replay::Replay,rollback::Session};
    fn close()->State{let mut s=State::default();s.fighters[0].x=-40;s.fighters[1].x=40;s}
    fn jab(b:u8)->State{let mut s=close();s.step([ATTACK,b]);for _ in 1..4{s.step([0,b]);}s}
    #[test]
    fn exact_contact_anchor_age_and_expiry(){
        let mut s=jab(0);let e=s.impacts[0];assert_eq!(e.kind,ResultKind::Hit);
        assert_eq!((e.x,e.y,e.facing),(40,53,1));assert_eq!(e.age(s.tick),Some(0));
        assert_eq!(s.fighters[1].health,920);
        for age in 1..LIFETIME{s.step([0,0]);assert_eq!(s.impacts[0],e);assert_eq!(e.age(s.tick),Some(age));}
        s.step([0,0]);assert_eq!(s.impacts,[Impact::default();COUNT]);
    }
    #[test]
    fn block_parry_dodge_and_trade_do_not_depend_on_result_persistence(){
        assert_eq!(jab(GUARD).impacts[0].kind,ResultKind::Blocked);
        assert_eq!(jab(GUARD|ATTACK).impacts[0].kind,ResultKind::Parried);
        assert_eq!(jab(GUARD|JUMP).impacts[0].kind,ResultKind::Dodged);
        let mut s=close();s.step([ATTACK,ATTACK]);for _ in 1..4{s.step([0,0]);}
        assert_eq!(s.impacts[0].kind,ResultKind::Hit);assert_eq!(s.impacts[1].kind,ResultKind::Hit);
        assert_eq!(s.impacts[1].facing,-1);assert_eq!(s.impacts[0].tick,s.impacts[1].tick);
        assert_eq!(s.fighters.map(|f|f.health),[920,920]);
    }
    #[test]
    fn grab_pending_replaced_by_throw_hit_or_break(){
        let mut s=close();s.step([GUARD|HEAVY,0]);for _ in 1..combat::THROW_ACTIVE{s.step([0,0]);}
        assert_eq!(s.impacts[2].kind,ResultKind::ThrowPending);
        let mut tech=s;tech.step([0,GUARD|HEAVY]);assert_eq!(tech.impacts[2].kind,ResultKind::ThrowBroken);
        for _ in 0..combat::THROW_BREAK_TICKS{s.step([0,0]);}
        assert_eq!(s.impacts[2].kind,ResultKind::ThrowHit);assert_eq!(s.impacts[2].age(s.tick),Some(0));
    }
    #[test]
    fn escape_pulse_uses_independent_lane_and_preseparation_position(){
        let mut s=close();s.fighters[1].stun=Stun::Hit;s.fighters[1].stun_left=12;s.fighters[1].combo_hits=2;
        s.step([0,GUARD|JUMP]);for _ in 0..combat::ESCAPE_STARTUP{s.step([0,0]);}
        assert_eq!(s.impacts[3].kind,ResultKind::EscapeSuccess);
        assert_eq!((s.impacts[3].x,s.impacts[3].y),(0,48));assert_ne!(s.fighters[1].x,40);
    }
    #[test]
    fn replay_seek_and_rollback_remove_predicted_effect(){
        let mut trace=vec![[RIGHT,LEFT];12];trace.extend([[ATTACK,0],[0,0],[0,0],[0,0]]);
        let mut a=Session::new(State::default(),64);let mut b=Session::new(State::default(),64);
        for (i,p) in trace.iter().copied().enumerate(){a.advance(p).unwrap();b.advance(if i==15{[0,GUARD]}else{p}).unwrap();}
        assert_eq!(a.state().impacts[0].kind,ResultKind::Hit);
        assert_eq!(b.state().impacts[0].kind,ResultKind::Blocked);
        a.correct(15,[0,GUARD]).unwrap();assert_eq!(a.state(),b.state());
        trace[15]=[0,GUARD];let r=Replay::from_inputs(trace).unwrap();
        assert_eq!(r.state_at(15).unwrap().impacts,[Impact::default();COUNT]);assert_eq!(r.state_at(16).unwrap(),b.state());
        let mut changed=b.state();changed.impacts[0].x+=1;assert_ne!(changed.checksum(),b.state().checksum());
        changed.reset();assert_eq!(changed.impacts,[Impact::default();COUNT]);
    }
}
