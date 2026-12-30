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
    pose.iter().map(|r|r.world(f))
}

/// One authored active volume per catalog strike. Horizontal tips retain
/// nominal reach vs the standing torso, not against every possible pose.
/// A ground attack uses the downed volume's width instead.
pub fn strikebox(f:&Fighter)->Option<Rect> {
    let strike=f.moveset.selected(f.action)?;
    if f.age!=strike.data.active {return None;}
    let (bottom,top)=match strike.id {
        0=>(38,68),1=>(44,70),2=>(42,106),3=>(34,82),
        4=>(6,28),5=>(4,26),6=>(0,24),7=>(0,22),
        8=>(0,18),9=>(0,12),_=>return None,
    };
    let target_half=if f.action==Move::GroundStrike {32}else{20};
    Some(Rect::new(0,bottom,strike.data.range as i32-target_half,top).world(f))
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
        let mut ids=f.moveset.ids();ids[crate::moveset::slot_index(slot).unwrap()]=id;
        f.moveset=Moveset::from_ids(ids).unwrap();f.age=f.move_data().unwrap().active;f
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
            let r=strikebox(&f).unwrap();
            assert!(r.left<r.right && r.bottom<r.top);
            f.facing=-1;assert_eq!(strikebox(&f),Some(Rect::new(-r.right,r.bottom,-r.left,r.top)));
            f.age-=1;assert!(strikebox(&f).is_none());
            f.age+=2;assert!(strikebox(&f).is_none());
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
