//! Fixed original physical archetypes. Versioned IDs, no runtime tuning or floats.
#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Profile {#[default] Balanced=0, Agile=1, Power=2}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Data {
    pub name:&'static str,pub health:u16,pub walk:i32,pub air:i32,pub jump:i32,
    pub forward_dash:i32,pub back_dash:i32,pub air_dash:i32,
    pub push_half:i32,pub body_percent:i32,
}
impl Profile {
    pub fn from_id(id:u8)->Option<Self>{match id{0=>Some(Self::Balanced),1=>Some(Self::Agile),2=>Some(Self::Power),_=>None}}
    pub const fn data(self)->Data {match self {
        Self::Balanced=>Data{name:"Balanced",health:1000,walk:8,air:8,jump:24,forward_dash:14,back_dash:12,air_dash:16,push_half:24,body_percent:100},
        Self::Agile=>Data{name:"Agile",health:900,walk:10,air:10,jump:26,forward_dash:16,back_dash:14,air_dash:18,push_half:22,body_percent:90},
        Self::Power=>Data{name:"Power",health:1100,walk:6,air:6,jump:22,forward_dash:12,back_dash:10,air_dash:14,push_half:26,body_percent:110},
    }}
}
pub fn decode_pair(raw:&[u8])->Option<[Profile;2]>{
    if raw.len()!=2{return None;}
    Some([Profile::from_id(raw[0])?,Profile::from_id(raw[1])?])
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{State,RIGHT,LEFT,JUMP,ATTACK,controls::Style,moveset::Moveset,geometry,combat::Move,
        rollback::Session,replay::{Replay,Error as ReplayError},training::Lab,transport::{Endpoint,Error as NetError}};
    fn state(pair:[Profile;2])->State{State::with_profiles([Moveset::default();2],[Style::Classic;2],pair)}
    const ALL:[Profile;3]=[Profile::Balanced,Profile::Agile,Profile::Power];
    #[test]
    fn catalog_validated_and_reset_preserves_profiles(){
        for id in 0..=255 {assert_eq!(Profile::from_id(id).is_some(),id<3);}
        for a in ALL {for b in ALL{
            let pair=[a,b];assert_eq!(decode_pair(&[a as u8,b as u8]),Some(pair));
            let mut s=state(pair);assert_eq!(s.fighters.map(|f|f.health),pair.map(|p|p.data().health));
            s.step([RIGHT,LEFT]);s.fighters[0].health=1;s.reset();assert_eq!(s,state(pair));
        }}
        assert!(decode_pair(&[0]).is_none());assert!(decode_pair(&[0,1,2]).is_none());
        assert_eq!(state([Profile::Balanced;2]),State::default());
    }
    #[test]
    fn grounded_air_jump_and_dash_speeds_are_authoritative(){
        for profile in ALL {
            let d=profile.data();let mut s=state([profile;2]);
            s.step([RIGHT,0]);assert_eq!(s.fighters[0].x,-100+d.walk);
            s.step([0,0]);s.step([RIGHT,0]);
            assert_eq!(s.fighters[0].motion.vx,d.forward_dash);
            for _ in 1..crate::movement::FORWARD_TICKS{s.step([0,0]);}
            assert_eq!(s.fighters[0].x,-100+d.walk+d.forward_dash*i32::from(crate::movement::FORWARD_TICKS));
            let mut s=state([profile;2]);s.step([LEFT,0]);s.step([0,0]);s.step([LEFT,0]);
            assert_eq!(s.fighters[0].motion.vx,-d.back_dash);
            s=state([profile;2]);s.step([JUMP,0]);assert_eq!(s.fighters[0].y,d.jump);
            for _ in 0..6{s.step([LEFT,0]);}assert_eq!(s.fighters[0].motion.vx,-d.air);
            s=state([profile;2]);s.step([JUMP,0]);s.step([LEFT,0]);s.step([0,0]);s.step([LEFT,0]);
            assert_eq!(s.fighters[0].motion.vx,-d.air_dash);
        }
    }
    #[test]
    fn mixed_pushboxes_resolve_at_both_walls_and_center(){
        for a in ALL {for b in ALL{
            for center in [-1000,0,1000] {
                let mut s=state([a,b]);s.fighters[0].x=center;s.fighters[1].x=center;
                s.step([RIGHT,LEFT]);
                assert_eq!(s.fighters[1].x-s.fighters[0].x,a.data().push_half+b.data().push_half);
                assert!(s.fighters[0].x>=-1000&&s.fighters[1].x<=1000);
            }
        }}
    }
    #[test]
    fn body_shapes_change_contact_without_scaling_attack(){
        let mut a=state([Profile::Balanced;2]).fighters[0];a.x=0;a.action=Move::Light;a.age=4;
        let mut agile=state([Profile::Balanced,Profile::Agile]).fighters[1];agile.x=120;
        let mut power=state([Profile::Balanced,Profile::Power]).fighters[1];power.x=120;
        assert!(!geometry::strike_overlaps(&a,&agile));assert!(geometry::strike_overlaps(&a,&power));
        assert_eq!(geometry::hurtboxes(&agile).last().unwrap().top,90);
        assert_eq!(geometry::hurtboxes(&power).last().unwrap().top,110);
        let hit=geometry::strikebox(&a);a.profile=Profile::Power;assert_eq!(geometry::strikebox(&a),hit);
    }
    #[test]
    fn health_changes_not_damage_and_rollback_replay_preserve_pair(){
        let pair=[Profile::Agile,Profile::Power];let initial=state(pair);
        let mut trace=vec![[RIGHT,LEFT];12];trace.extend([[ATTACK,0]]);trace.extend([[0,0];20]);
        let mut a=Session::new(initial,64);let mut b=Session::new(initial,64);
        for (i,p) in trace.iter().copied().enumerate(){a.advance(if i==12{[0,0]}else{p}).unwrap();b.advance(p).unwrap();}
        assert_eq!(b.state().fighters[1].health,1020);
        a.correct(12,trace[12]).unwrap();assert_eq!(a.state(),b.state());
        let r=Replay::with_profiles(trace,initial.movesets(),initial.styles(),pair).unwrap();
        let bytes=r.encode();assert_eq!(&bytes[44..46],&[1,2]);
        let restored=Replay::decode(&bytes).unwrap();assert_eq!(restored.profiles(),pair);assert_eq!(restored.state_at(restored.len()).unwrap(),b.state());
        let mut bad=bytes.clone();bad[44]=255;assert_eq!(Replay::decode(&bad),Err(ReplayError::Profile));
        let mut changed=bytes;changed[44]=0;assert_eq!(Replay::decode(&changed),Err(ReplayError::Checksum));
    }
    #[test]
    fn local_config_lock_playback_takeover_and_handshake(){
        let pair=[Profile::Agile,Profile::Power];let init=state(pair);
        let mut lab=Lab::with_profiles(init.movesets(),init.styles(),pair);
        lab.step([RIGHT,LEFT]).unwrap();assert!(lab.configure_profiles(init.movesets(),init.styles(),[Profile::Balanced;2]).is_err());
        lab.reset();assert_eq!(lab.state(),init);
        for _ in 0..10{lab.step([RIGHT,LEFT]).unwrap();}
        let bytes=lab.export().unwrap().encode();let mut other=Lab::default();other.load_bytes(&bytes).unwrap();other.seek(3).unwrap();other.takeover(1).unwrap();other.step([0,0]).unwrap();assert_eq!(other.export().unwrap().profiles(),pair);
        let mut x=Endpoint::new(init,111,0).unwrap();
        let y=Endpoint::new(State::default(),111,1).unwrap();
        assert_eq!(x.receive(&y.control()),Err(NetError::Rules));
    }
}
