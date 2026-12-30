//! Original, versioned strike catalog. Slot compatibility is enforced; no
//! points budget, mandatory archetype, arbitrary data imports or unlock grind.
use crate::combat::{Move,MoveData,Level,KNOCKDOWN_TICKS,GROUND_DAMAGE};

pub const SLOT_COUNT:usize=5;
pub const SLOTS:[Move;SLOT_COUNT]=[Move::Light,Move::Heavy,Move::Low,Move::Sweep,Move::GroundStrike];

/// Local active-frame geometry: tip adjustment relative to nominal reach,
/// plus vertical interval. Each entry is one unfrozen tick.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StrikeFrame {pub tip_delta:i32,pub bottom:i32,pub top:i32}
const fn frame(tip_delta:i32,bottom:i32,top:i32)->StrikeFrame {StrikeFrame{tip_delta,bottom,top}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StrikeDef {pub id:u8,pub slot:Move,pub name:&'static str,pub data:MoveData,pub frames:&'static [StrikeFrame]}
const fn entry(id:u8,slot:Move,name:&'static str,active:u8,total:u8,damage:u16,range:u32,hitstun:u8,blockstun:u8,level:Level,frames:&'static [StrikeFrame])->StrikeDef {
    StrikeDef{id,slot,name,data:MoveData{active,active_ticks:frames.len() as u8,total,damage,range,hitstun,blockstun,level},frames}
}
/// Stable IDs; do not reorder or reuse without changing the combat revision.
pub const CATALOG:[StrikeDef;10]=[
    entry(0,Move::Light,"Quick jab",4,12,80,120,10,6,Level::Mid,&[frame(0,38,68),frame(-4,40,66)]),
    entry(1,Move::Light,"Long straight",5,15,75,145,10,6,Level::Mid,&[frame(0,44,70),frame(0,42,72),frame(-12,39,66)]),
    entry(2,Move::Heavy,"High hammer",7,24,140,145,18,10,Level::Overhead,&[frame(0,42,106),frame(0,30,87),frame(-15,22,65)]),
    entry(3,Move::Heavy,"Close elbow",6,22,110,105,16,8,Level::Overhead,&[frame(0,34,82),frame(-6,30,75)]),
    entry(4,Move::Low,"Low poke",5,18,65,105,12,7,Level::Low,&[frame(0,6,28),frame(-5,8,26)]),
    entry(5,Move::Low,"Long low kick",6,20,55,130,12,7,Level::Low,&[frame(0,4,26),frame(0,6,28),frame(-14,8,23)]),
    entry(6,Move::Sweep,"Wide sweep",8,19,90,110,KNOCKDOWN_TICKS,10,Level::Low,&[frame(0,0,24),frame(-4,0,22),frame(-12,0,20)]),
    entry(7,Move::Sweep,"Short sweep",7,20,80,90,KNOCKDOWN_TICKS,9,Level::Low,&[frame(0,0,22),frame(-4,0,21)]),
    entry(8,Move::GroundStrike,"Ground palm",4,18,GROUND_DAMAGE,105,0,0,Level::Grounded,&[frame(0,0,18),frame(-6,0,16)]),
    entry(9,Move::GroundStrike,"Ground heel",5,21,55,95,0,0,Level::Grounded,&[frame(0,0,12),frame(-4,0,16),frame(-10,0,14)]),
];
/// Provisional universal motion strikes, independent of the five loadout slots.
pub const COMMAND_STRIKES:[StrikeDef;2]=[
    entry(10,Move::ArcDrive,"Arc drive",9,30,105,165,14,9,Level::Mid,&[frame(0,28,66),frame(-4,30,72),frame(-16,28,60)]),
    entry(11,Move::ReturnKick,"Return kick",8,28,90,135,13,8,Level::Overhead,&[frame(0,42,92),frame(-8,34,82)]),
];
pub fn definition(id:u8)->Option<StrikeDef> {
    CATALOG.get(usize::from(id)).copied().or_else(||COMMAND_STRIKES.iter().find(|d|d.id==id).copied())
}
pub fn next_id(id:u8)->Option<u8>{
    let slot=definition(id)?.slot;
    slot_index(slot)?;
    CATALOG.iter().skip(usize::from(id)+1).chain(CATALOG.iter()).find(|d|d.slot==slot).map(|d|d.id)
}
pub fn slot_index(slot:Move)->Option<usize>{SLOTS.iter().position(|&s|s==slot)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error {UnknownId,IncompatibleSlot,Length}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Moveset([u8;SLOT_COUNT]);
impl Default for Moveset {fn default()->Self {Self([0,2,4,6,8])}}
impl Moveset {
    pub fn from_ids(ids:[u8;SLOT_COUNT])->Result<Self,Error>{
        for (i,&id) in ids.iter().enumerate(){
            let d=definition(id).ok_or(Error::UnknownId)?;
            if d.slot!=SLOTS[i] {return Err(Error::IncompatibleSlot);}
        }
        Ok(Self(ids))
    }
    pub fn ids(self)->[u8;SLOT_COUNT]{self.0}
    pub fn selected(self,slot:Move)->Option<StrikeDef>{slot_index(slot).and_then(|i|definition(self.0[i])).or_else(||COMMAND_STRIKES.iter().find(|d|d.slot==slot).copied())}
    pub fn data(self,slot:Move)->Option<MoveData>{self.selected(slot).map(|d|d.data)}
}
pub fn encode_pair(pair:[Moveset;2])->[u8;SLOT_COUNT*2]{
    let mut ids=[0;SLOT_COUNT*2];ids[..SLOT_COUNT].copy_from_slice(&pair[0].ids());ids[SLOT_COUNT..].copy_from_slice(&pair[1].ids());ids
}
pub fn decode_pair(ids:&[u8])->Result<[Moveset;2],Error>{
    if ids.len()!=SLOT_COUNT*2 {return Err(Error::Length);}
    Ok([Moveset::from_ids(ids[..SLOT_COUNT].try_into().unwrap())?,Moveset::from_ids(ids[SLOT_COUNT..].try_into().unwrap())?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,ATTACK,HEAVY,CROUCH,GUARD,RIGHT,LEFT,rollback::Session,replay::Replay,training::Lab};
    fn custom()->Moveset {Moveset::from_ids([1,3,5,7,9]).unwrap()}
    #[test]
    fn catalog_is_unique_compatible_and_all_32_combinations_allowed() {
        for (i,d) in CATALOG.iter().enumerate() {
            assert_eq!(usize::from(d.id),i);assert_eq!(d.slot,SLOTS[i/2]);
            assert_eq!(next_id(d.id),Some(d.id^1));
            assert!(!d.name.is_empty());assert!(d.data.active>0 && d.data.total>d.data.active);
            assert!(d.data.damage>0 && d.data.range>0);
        }
        for mask in 0..32 {
            let ids=std::array::from_fn(|i| (i*2+((mask>>i)&1)) as u8);
            let m=Moveset::from_ids(ids).unwrap();
            assert_eq!(m.ids(),ids);
            for (i,slot) in SLOTS.into_iter().enumerate(){assert_eq!(m.selected(slot).unwrap().id,ids[i]);}
        }
        assert_eq!(Moveset::default().ids(),[0,2,4,6,8]);
        assert!(Moveset::default().selected(Move::Parry).is_none());
    }
    #[test]
    fn rejects_every_invalid_id_in_each_slot_and_bad_pair_lengths() {
        for i in 0..SLOT_COUNT {
            for id in 0..=255u8 {
                let mut ids=Moveset::default().ids();ids[i]=id;
                assert_eq!(Moveset::from_ids(ids).is_ok(),usize::from(id)/2==i);
            }
        }
        for n in 0..=20 {if n!=10 {assert_eq!(decode_pair(&vec![0;n]),Err(Error::Length));}}
        let pair=[custom(),Moveset::default()];assert_eq!(decode_pair(&encode_pair(pair)).unwrap(),pair);
    }
    #[test]
    fn variant_reach_timing_damage_and_phase_change_in_simulation() {
        let mut s=State::with_movesets([custom(),Moveset::default()]);
        s.fighters[0].x=-70;s.fighters[1].x=70;
        s.step([ATTACK,0]);
        for _ in 1..4 {s.step([0,0]);}
        assert_eq!(s.fighters[0].age,4);assert_eq!(s.fighters[0].phase(),1);
        assert_eq!(s.fighters[1].health,1000);
        s.step([0,0]);
        assert_eq!(s.fighters[0].phase(),2);assert_eq!(s.fighters[1].health,925);
        assert_eq!(s.fighters[0].move_total(),15);
        while s.hitstop>0 {s.step([0,0]);}
        for _ in 5..15 {s.step([0,0]);}
        assert_eq!(s.fighters[0].age,15);
        s.step([0,0]);assert_eq!(s.fighters[0].action,Move::None);
    }
    #[test]
    fn variant_hit_confirm_window_uses_selected_active_age() {
        let mut s=State::with_movesets([custom(),Moveset::default()]);
        s.fighters[0].x=-30;s.fighters[1].x=30;
        s.step([ATTACK,0]);for _ in 1..5{s.step([0,0]);}
        while s.hitstop>0 {s.step([0,0]);}
        s.step([0,0]);s.step([0,0]);assert_eq!(s.fighters[0].age,7);
        let mut late=s;s.step([HEAVY,0]);assert_eq!(s.fighters[0].action,Move::Heavy);
        assert_eq!(s.fighters[0].move_data().unwrap().damage,110);
        late.step([0,0]);late.step([HEAVY,0]);assert_eq!(late.fighters[0].action,Move::Light);
    }
    #[test]
    fn variant_low_sweep_ground_have_fixed_semantics() {
        for (bits,slot,hp) in [(CROUCH|ATTACK,Move::Low,945),(CROUCH|HEAVY,Move::Sweep,920)] {
            let mut s=State::with_movesets([custom(),Moveset::default()]);
            s.fighters[0].x=-30;s.fighters[1].x=30;
            s.step([bits,0]);let active=custom().data(slot).unwrap().active;
            for _ in 1..active{s.step([0,0]);}
            assert_eq!(s.fighters[1].health,hp);
            if slot==Move::Sweep {assert_eq!(s.fighters[1].stun,crate::combat::Stun::Knockdown);}
        }
        let mut s=State::with_movesets([custom(),Moveset::default()]);
        s.fighters[0].x=-30;s.fighters[1].x=30;s.fighters[1].stun=crate::combat::Stun::Knockdown;s.fighters[1].stun_left=18;
        s.step([ATTACK|HEAVY,0]);for _ in 1..5 {s.step([0,0]);}
        assert_eq!(s.fighters[1].health,945);assert!(s.fighters[1].ground_hit);
        let mut s=State::with_movesets([custom(),Moveset::default()]);
        s.fighters[0].x=-30;s.fighters[1].x=30;s.step([CROUCH|HEAVY,GUARD|CROUCH]);
        for _ in 1..7{s.step([0,GUARD|CROUCH]);}
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn replay_binds_both_loadouts_and_detects_compatible_id_tamper() {
        let pair=[custom(),Moveset::default()];let mut inputs=vec![[RIGHT,LEFT];12];inputs.push([ATTACK,0]);inputs.extend([[0,0];15]);
        let replay=Replay::with_movesets(inputs.clone(),pair).unwrap();
        let other=Replay::from_inputs(inputs).unwrap();assert_ne!(replay.final_checksum(),other.final_checksum());
        let bytes=replay.encode();let decoded=Replay::decode(&bytes).unwrap();
        assert_eq!(decoded.movesets(),pair);assert_eq!(decoded.state_at(17).unwrap().fighters[1].health,925);
        assert_eq!(decoded.state_at(0).unwrap().movesets(),pair);
        let mut tampered=bytes;tampered[28]=0;
        assert_eq!(Replay::decode(&tampered),Err(crate::replay::Error::Checksum));
    }
    #[test]
    fn rollback_restores_selected_moves_and_custom_reset_preserves_pair() {
        let pair=[custom(),Moveset::default()];let initial=State::with_movesets(pair);
        let mut a=Session::new(initial,32);let mut b=Session::new(initial,32);
        for f in 0..25 {
            let input=if f<12 {[RIGHT,LEFT]}else if f==12 {[ATTACK,0]}else{[0,0]};
            a.advance(if f==12 {[0,0]}else{input}).unwrap();b.advance(input).unwrap();
        }
        a.correct(12,[ATTACK,0]).unwrap();assert_eq!(a.state(),b.state());assert_eq!(b.state().fighters[1].health,925);
        let mut s=a.state();s.reset();assert_eq!(s,initial);
    }
    #[test]
    fn lab_rejects_live_change_and_replay_takeover_preserves_loadouts() {
        let pair=[custom(),Moveset::default()];let mut l=Lab::default();l.configure(pair).unwrap();
        for _ in 0..12 {l.step([RIGHT,LEFT]).unwrap();}
        let before=l.state();assert_eq!(l.configure([Moveset::default();2]),Err(crate::training::Error::Mode));assert_eq!(l.state(),before);
        for _ in 0..10 {l.step([ATTACK,0]).unwrap();}
        let bytes=l.export().unwrap().encode();
        let mut fresh=Lab::default();fresh.load_bytes(&bytes).unwrap();
        assert_eq!(fresh.state().movesets(),pair);
        fresh.seek(15).unwrap();fresh.takeover(1).unwrap();
        for _ in 15..22 {fresh.step([0,GUARD]).unwrap();}
        assert_eq!(fresh.export().unwrap().movesets(),pair);
        fresh.reset();assert_eq!(fresh.state().movesets(),pair);
    }
    #[test]
    fn initial_handshake_rejects_different_loadouts_without_advancing() {
        use crate::transport::{Endpoint,Error};
        let pair=[custom(),Moveset::default()];
        let mut a=Endpoint::new(State::with_movesets(pair),123,0).unwrap();
        let b=Endpoint::new(State::default(),123,1).unwrap();
        assert_eq!(a.receive(&b.control()),Err(Error::Rules));assert!(!a.ready());assert_eq!(a.advance(ATTACK),Ok(false));
        let b=Endpoint::new(State::with_movesets(pair),123,1).unwrap();
        assert!(a.receive(&b.control()).is_ok());assert!(a.ready());
    }
}
