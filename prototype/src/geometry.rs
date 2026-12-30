//! Original deterministic strike/hurt volumes on the combat plane.
//! Coordinates are integer world units, Y up. Closed edges count as contact.
//! No render/physics dependency, allocation or floating-point in collision.
use crate::{Fighter,combat::{Move,Stun}};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Rect {pub left:i32,pub bottom:i32,pub right:i32,pub top:i32}
impl Rect {
    pub const fn new(left:i32,bottom:i32,right:i32,top:i32)->Self {
        Self{left,bottom,right,top}
    }
    pub fn world(self,f:&Fighter)->Self {
        let (left,right)=if f.facing<0 {(-self.right,-self.left)}else{(self.left,self.right)};
        Self::new(f.x+left,f.y+self.bottom,f.x+right,f.y+self.top)
    }
    pub fn overlaps(self,b:Self)->bool {
        self.left<=b.right && b.left<=self.right && self.bottom<=b.top && b.bottom<=self.top
    }
}
const STAND:[Rect;3]=[Rect::new(-16,0,16,20),Rect::new(-20,20,20,72),Rect::new(-14,72,14,100)];
const CROUCH:[Rect;2]=[Rect::new(-20,0,20,14),Rect::new(-20,14,20,52)];
const AIR:[Rect;3]=[Rect::new(-16,0,16,18),Rect::new(-20,18,20,64),Rect::new(-14,64,14,88)];
const DOWN:[Rect;1]=[Rect::new(-32,0,32,20)];

/// Physical volumes, not an invulnerability flag. Existing dodge, parry,
/// throw, wakeup and same-tick protection policy is applied separately.
pub fn hurtboxes(f:&Fighter)->impl Iterator<Item=Rect>+'_ {
    let pose:&[Rect]=if f.stun==Stun::Knockdown && f.stun_left>0 {&DOWN}
        else if f.y>0 {&AIR} else if f.crouched {&CROUCH} else {&STAND};
    let percent=f.profile.data().body_percent;
    pose.iter().map(move |r|Rect::new(r.left*percent/100,r.bottom*percent/100,r.right*percent/100,r.top*percent/100).world(f))
}

/// Authored per-tick volume. Geometry remains visible even after contact
/// is consumed; eligibility is evaluated by the combat resolver.
pub fn strikebox(f:&Fighter)->Option<Rect> {
    let strike=f.moveset.selected(f.action)?;
    let offset=f.age.checked_sub(strike.data.active)?;
    let frame=strike.frames.get(usize::from(offset))?;
    let target_half=if f.action==Move::GroundStrike {32}else{20};
    Some(Rect::new(0,frame.bottom,strike.data.range as i32-target_half+frame.tip_delta,frame.top).world(f))
}
pub fn strike_overlaps(a:&Fighter,b:&Fighter)->bool {
    strikebox(a).is_some_and(|hit|hurtboxes(b).any(|hurt|hit.overlaps(hurt)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,ATTACK,CROUCH,HEAVY,RIGHT,LEFT,rollback::Session,replay::Replay,moveset::Moveset};
    fn active(slot:Move,id:u8)->Fighter {
        let mut f=State::default().fighters[0];f.x=0;f.action=slot;
        if let Some(index)=crate::moveset::slot_index(slot) {
            let mut ids=f.moveset.ids();ids[index]=id;f.moveset=Moveset::from_ids(ids).unwrap();
        }
        assert_eq!(f.moveset.selected(slot).unwrap().id,id);f.age=f.move_data().unwrap().active;f
    }
    #[test]
    fn closed_edges_and_mirrored_coordinates() {
        let a=Rect::new(0,0,10,10);
        assert!(a.overlaps(Rect::new(10,10,20,20)));
        assert!(!a.overlaps(Rect::new(11,10,20,20)));
        assert!(!a.overlaps(Rect::new(0,11,10,20)));
        let mut f=active(Move::Light,0);
        f.x=20;f.y=7;f.facing=-1;
        assert_eq!(a.world(&f),Rect::new(10,7,20,17));
    }
    #[test]
    fn all_catalog_boxes_active_only_and_mirrored() {
        for d in crate::moveset::CATALOG {
            let mut f=active(d.slot,d.id);
            assert_eq!(d.frames.len(),usize::from(d.data.active_ticks));
            assert!(d.data.active_last()<d.data.total);
            let mut previous=None;
            for age in d.data.active..=d.data.active_last() {
                f.age=age;f.facing=1;
                let r=strikebox(&f).unwrap();
                assert!(r.left<r.right && r.bottom<r.top);
                assert_ne!(previous,Some(r));previous=Some(r);
                f.facing=-1;assert_eq!(strikebox(&f),Some(Rect::new(-r.right,r.bottom,-r.left,r.top)));
            }
            f.age=d.data.active-1;assert!(strikebox(&f).is_none());
            f.age=d.data.active_last()+1;assert!(strikebox(&f).is_none());
        }
    }
    #[test]
    fn exact_nominal_reach_and_no_rear_contact() {
        let a=active(Move::Light,0);let mut b=State::default().fighters[1];
        b.x=120;assert!(strike_overlaps(&a,&b));
        b.x=121;assert!(!strike_overlaps(&a,&b));
        b.x=-60;assert!(!strike_overlaps(&a,&b));
        let mut a=a;a.facing=-1;b.x=-120;assert!(strike_overlaps(&a,&b));
    }
    #[test]
    fn pose_height_and_variant_vertical_profile() {
        let a=active(Move::Light,0);let mut b=State::default().fighters[1];b.x=60;
        b.y=69;assert!(!strike_overlaps(&a,&b));
        b.y=60;assert!(strike_overlaps(&a,&b));
        let a=active(Move::Light,1);b.y=69;assert!(strike_overlaps(&a,&b));
        b.y=0;b.crouched=true;
        assert_eq!(hurtboxes(&b).count(),2);
        b.stun=Stun::Knockdown;b.stun_left=10;
        assert_eq!(hurtboxes(&b).count(),1);assert!(!strike_overlaps(&a,&b));
    }
    #[test]
    fn simulation_uses_vertical_overlap_not_old_center_threshold() {
        let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
        s.fighters[0].action=Move::Light;s.fighters[0].age=3;
        s.fighters[1].y=60;s.step([0,0]);assert_eq!(s.fighters[1].health,920);
        let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
        s.fighters[0].action=Move::Light;s.fighters[0].age=3;s.fighters[0].y=16;
        let mut stand=s;stand.step([0,0]);assert_eq!(stand.fighters[1].health,920);
        s.step([0,CROUCH]);assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn late_crouch_correction_reverses_predicted_aerial_hit() {
        let mut start=State::default();start.fighters[0].x=-30;start.fighters[1].x=30;
        start.fighters[0].y=16;start.fighters[0].action=Move::Light;start.fighters[0].age=3;
        let mut predicted=Session::new(start,16);let mut truth=Session::new(start,16);
        predicted.advance([0,0]).unwrap();truth.advance([0,CROUCH]).unwrap();
        assert_eq!(predicted.state().fighters[1].health,920);
        assert_eq!(truth.state().fighters[1].health,1000);
        for _ in 0..5 {predicted.advance([0,0]).unwrap();truth.advance([0,0]).unwrap();}
        predicted.correct(0,[0,CROUCH]).unwrap();
        assert_eq!(predicted.state(),truth.state());
        assert_eq!(predicted.state().checksum(),truth.state().checksum());
    }
    #[test]
    fn crouch_pose_stable_through_hitstop_and_releases_after() {
        let mut s=State::default();s.step([CROUCH,0]);assert!(s.fighters[0].crouched);
        s.hitstop=2;s.step([0,0]);s.step([0,0]);assert!(s.fighters[0].crouched);
        s.step([0,0]);assert!(!s.fighters[0].crouched);
        s.step([CROUCH|HEAVY,0]);s.step([0,0]);assert!(s.fighters[0].crouched);
    }
    fn unfreeze(s:&mut State) {while s.hitstop>0 {s.step([0,0]);}}
    fn late_jab()->State {
        let mut s=State::default();s.fighters[0].x=-60;s.fighters[1].x=61;
        s.step([ATTACK,0]);for _ in 0..3{s.step([0,0]);}
        assert_eq!(s.fighters[0].age,4);assert_eq!(s.fighters[0].contact_age,0);
        assert_eq!(s.fighters[1].health,1000);
        s.step([0,LEFT]);assert_eq!(s.fighters[0].contact_age,5);
        assert_eq!(s.fighters[1].health,920);s
    }
    #[test]
    fn later_active_contact_moves_hit_confirm_window() {
        let mut s=late_jab();unfreeze(&mut s);
        s.step([0,0]);s.step([0,0]);assert_eq!(s.fighters[0].age,7);
        let mut expired=s;expired.step([0,0]);expired.step([HEAVY,0]);
        assert_eq!(expired.fighters[0].action,Move::Light);
        s.step([HEAVY,0]);assert_eq!(s.fighters[0].action,Move::Heavy);
        assert_eq!(s.fighters[0].contact_age,0);
    }
    #[test]
    fn hit_and_block_consume_all_later_frames() {
        for guard in [0,crate::GUARD] {
            let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
            s.step([HEAVY,guard]);for _ in 1..7{s.step([0,guard]);}
            assert_eq!(s.fighters[0].contact_age,7);
            let hp=s.fighters[1].health;let stun=s.fighters[1].stun_left;
            unfreeze(&mut s);
            for age in 8..=9 {
                s.step([0,0]);assert_eq!(s.fighters[0].age,age);
                assert_eq!(s.fighters[0].phase(),2);
                assert!(strikebox(&s.fighters[0]).is_some());
                assert_eq!(s.hitstop,0);assert_eq!(s.fighters[1].health,hp);
                assert_eq!(s.fighters[1].stun_left,stun-(age-7));
            }
            s.step([0,0]);assert_eq!(s.fighters[0].phase(),3);
            assert!(strikebox(&s.fighters[0]).is_none());
        }
    }
    #[test]
    fn dodge_consumes_swing_even_after_dodge_ends() {
        use crate::combat::ResultKind;
        let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
        s.fighters[0].action=Move::Heavy;s.fighters[0].age=6;
        s.fighters[1].action=Move::Dodge;s.fighters[1].age=5;
        s.step([0,0]);assert_eq!(s.fighters[0].result,ResultKind::Dodged);
        assert_eq!(s.fighters[0].contact_age,7);
        s.step([0,0]);s.step([0,0]);assert_eq!(s.fighters[1].age,8);
        assert_eq!(s.fighters[1].health,1000);assert_eq!(s.hitstop,0);
    }
    #[test]
    fn protected_tick_does_not_consume_then_wakeup_can_be_hit() {
        let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
        s.fighters[0].action=Move::Light;s.fighters[0].age=3;
        s.fighters[1].stun=Stun::Wakeup;s.fighters[1].stun_left=1;
        s.step([0,0]);assert_eq!(s.fighters[1].health,1000);
        assert_eq!(s.fighters[0].contact_age,0);
        s.step([0,0]);assert_eq!(s.fighters[1].health,920);
        assert_eq!(s.fighters[0].contact_age,5);
    }
    #[test]
    fn late_parry_clears_strike_and_prevents_remaining_contact() {
        use crate::combat::ResultKind;
        let mut s=State::default();s.fighters[0].x=-60;s.fighters[1].x=61;
        s.fighters[0].action=Move::Heavy;s.fighters[0].age=6;
        // Outside heavy's 145 first-frame nominal range, then deliberately
        // move into range before the next tick to isolate late parry.
        s.fighters[1].x=86;s.step([0,0]);assert_eq!(s.fighters[0].contact_age,0);
        s.fighters[1].x=60;s.step([0,crate::GUARD|ATTACK]);
        assert_eq!(s.fighters[0].result,ResultKind::Parried);
        assert_eq!(s.fighters[0].action,Move::None);
        assert_eq!(s.fighters[0].contact_age,0);
        unfreeze(&mut s);s.step([0,0]);
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn a_late_hit_rollback_and_replay_preserve_contact_age() {
        let pair=[Moveset::from_ids([1,2,4,6,8,10,11]).unwrap(),Moveset::default()];
        let initial=State::with_movesets(pair);
        let mut inputs=vec![[0,LEFT];6];inputs.push([ATTACK,0]);
        inputs.extend([[0,0];4]);inputs.push([0,LEFT]);inputs.extend([[0,0];12]);
        let mut a=Session::new(initial,64);let mut b=Session::new(initial,64);
        for (i,p) in inputs.iter().copied().enumerate() {
            a.advance(if i==11 {[0,0]}else{p}).unwrap();b.advance(p).unwrap();
            if i==10 {assert_eq!(b.state().fighters[0].contact_age,0);}
            if i==11 {assert_eq!(b.state().fighters[0].contact_age,6);}
        }
        assert_eq!(a.state().fighters[1].health,1000);assert_eq!(b.state().fighters[1].health,925);
        a.correct(11,[0,LEFT]).unwrap();assert_eq!(a.state(),b.state());
        let replay=Replay::with_movesets(inputs,pair).unwrap();
        let during=replay.state_at(12).unwrap();assert_eq!(during.fighters[0].contact_age,6);
        assert_eq!(replay.state_at(replay.len()).unwrap(),b.state());
        let mut altered=during;altered.fighters[0].contact_age=0;
        assert_ne!(altered.checksum(),during.checksum());
    }
    #[test]
    fn trade_clears_contact_age_and_new_swing_can_hit() {
        let mut s=State::default();s.fighters[0].x=-30;s.fighters[1].x=30;
        s.step([ATTACK,ATTACK]);for _ in 1..4{s.step([0,0]);}
        assert_eq!(s.fighters.map(|f| f.health),[920,920]);
        assert_eq!(s.fighters.map(|f| f.contact_age),[0,0]);
        unfreeze(&mut s);for _ in 0..10{s.step([0,0]);}
        s.step([ATTACK,0]);for _ in 1..4{s.step([0,0]);}
        assert_eq!(s.fighters[1].health,840);assert_eq!(s.fighters[0].contact_age,4);
    }
    #[test]
    fn pose_is_replay_and_rollback_state() {
        let inputs=[[RIGHT,LEFT],[CROUCH,0],[0,ATTACK],[CROUCH,0],[0,0]];
        let mut a=Session::new(State::default(),16);let mut b=Session::new(State::default(),16);
        for (i,p) in inputs.into_iter().enumerate(){a.advance(if i==3 {[0,0]}else{p}).unwrap();b.advance(p).unwrap();}
        a.correct(3,inputs[3]).unwrap();assert_eq!(a.state(),b.state());
        let replay=Replay::from_inputs(inputs.to_vec()).unwrap();
        assert!(replay.state_at(4).unwrap().fighters[0].crouched);
        assert_eq!(replay.state_at(5).unwrap(),b.state());
        let mut changed=b.state();changed.fighters[0].crouched=true;
        assert_ne!(changed.checksum(),b.state().checksum());
    }
}
