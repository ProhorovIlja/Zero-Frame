//! Versioned, cosmetic-only original palette. Packed IDs are validated; no
//! arbitrary materials, shaders or external assets can enter a network match.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Appearance(u8);
pub const COUNT:u8=96;
pub const DEFAULT_PAIR:[Appearance;2]=[Appearance(0),Appearance(1)];
pub const PRIMARY:[(&str,u32);6]=[("Jade",0x33d5c6),("Ember",0xf08e65),("Cobalt",0x548df2),("Violet",0xb78af2),("Gold",0xe8c75d),("Ivory",0xd3ddd8)];
pub const SHELL:[(&str,u32);4]=[("Graphite",0x23343e),("Titanium",0x899ca5),("Obsidian",0x192028),("Oxide",0x6a423d)];
pub const VISOR:[(&str,u32);4]=[("Match armor",0),("Ice",0xa1edff),("Amber",0xffd26c),("Lilac",0xd5a7ff)];
impl Appearance{
    pub fn from_id(id:u8)->Option<Self>{if id<COUNT{Some(Self(id))}else{None}}
    pub fn from_channels(primary:u8,shell:u8,visor:u8)->Option<Self>{
        if primary<6&&shell<4&&visor<4 {Some(Self(primary+6*shell+24*visor))}else{None}
    }
    pub const fn id(self)->u8{self.0}
    pub const fn channels(self)->[u8;3]{[self.0%6,(self.0/6)%4,self.0/24]}
    pub fn cycle(self,channel:usize)->Option<Self>{
        let mut c=self.channels();
        let limit=*([6,4,4].get(channel)?);
        c[channel]=(c[channel]+1)%limit;
        Self::from_channels(c[0],c[1],c[2])
    }
    pub fn names(self)->[&'static str;3]{let [a,b,c]=self.channels();[PRIMARY[a as usize].0,SHELL[b as usize].0,VISOR[c as usize].0]}
    /// Visor RGB zero denotes automatic primary lightening by presentation.
    pub fn rgb(self)->[u32;3]{let [a,b,c]=self.channels();[PRIMARY[a as usize].1,SHELL[b as usize].1,VISOR[c as usize].1]}
}
pub fn decode_pair(raw:&[u8])->Option<[Appearance;2]>{
    if raw.len()!=2{return None;}
    Some([Appearance::from_id(raw[0])?,Appearance::from_id(raw[1])?])
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{State,ATTACK,RIGHT,LEFT,controls::Style,profiles::Profile,moveset::Moveset,replay::{Replay,Error as ReplayError},training::Lab,transport::{Endpoint,Error as NetError},rollback::Session};
    #[test]
    fn all_color_combinations_roundtrip_and_cycle_independently(){
        for n in 0..=255 {assert_eq!(Appearance::from_id(n).is_some(),n<COUNT);}
        for a in 0..6{for b in 0..4{for c in 0..4{
            let ap=Appearance::from_channels(a,b,c).unwrap();
            assert_eq!(ap.channels(),[a,b,c]);assert_eq!(Appearance::from_id(ap.id()),Some(ap));
            for ch in 0..3{
                let mut expected=ap.channels();expected[ch]=(expected[ch]+1)%[6,4,4][ch];
                assert_eq!(ap.cycle(ch).unwrap().channels(),expected);
            }
            assert!(ap.cycle(3).is_none());
        }}}
        assert!(Appearance::from_channels(6,0,0).is_none());
        assert!(Appearance::from_channels(0,4,0).is_none());
        assert!(Appearance::from_channels(0,0,4).is_none());
        assert_eq!(decode_pair(&[0,1]),Some(DEFAULT_PAIR));
        assert!(decode_pair(&[0,96]).is_none());assert!(decode_pair(&[0]).is_none());assert!(decode_pair(&[0,1,2]).is_none());
    }
    #[test]
    fn appearance_changes_checksum_not_combat_and_reset_preserves_pair(){
        let mut a=State::default();let pair=[Appearance(95),Appearance(24)];
        let mut b=State::with_appearance(a.movesets(),a.styles(),a.profiles(),pair);
        assert_ne!(a.checksum(),b.checksum());
        for i in 0..100{
            let input=if i<12{[RIGHT,LEFT]}else if i==12{[ATTACK,0]}else{[0,0]};
            a.step(input);b.step(input);
            let mut normalized=b;
            for (f,ap) in normalized.fighters.iter_mut().zip(DEFAULT_PAIR){f.appearance=ap;}
            assert_eq!(a,normalized);
        }
        b.reset();assert_eq!(b.appearances(),pair);assert_eq!(b.tick,0);
    }
    #[test]
    fn replay_and_rollback_preserve_appearance_and_reject_tampering(){
        let pair=[Appearance(95),Appearance(29)];let init=State::with_appearance([Moveset::default();2],[Style::Classic;2],[Profile::Balanced;2],pair);
        let mut trace=vec![[RIGHT,LEFT];12];trace.push([ATTACK,0]);trace.extend([[0,0];20]);
        let mut a=Session::new(init,64);let mut b=Session::new(init,64);
        for (i,p) in trace.iter().copied().enumerate(){a.advance(if i==12{[0,0]}else{p}).unwrap();b.advance(p).unwrap();}
        a.correct(12,trace[12]).unwrap();assert_eq!(a.state(),b.state());assert_eq!(a.state().appearances(),pair);
        let r=Replay::with_appearance(trace,init.movesets(),init.styles(),init.profiles(),pair).unwrap();
        let bytes=r.encode();assert_eq!(&bytes[46..48],&[95,29]);
        let restored=Replay::decode(&bytes).unwrap();assert_eq!(restored.appearances(),pair);assert_eq!(restored.state_at(restored.len()).unwrap(),a.state());
        let mut bad=bytes.clone();bad[46]=96;assert_eq!(Replay::decode(&bad),Err(ReplayError::Appearance));
        let mut changed=bytes;changed[46]=0;assert_eq!(Replay::decode(&changed),Err(ReplayError::Checksum));
    }
    #[test]
    fn lab_configuration_lock_and_match_handshake(){
        let pair=[Appearance(80),Appearance(36)];let mut l=Lab::default();let s=l.state();
        l.configure_appearance(s.movesets(),s.styles(),s.profiles(),pair).unwrap();
        l.configure_profiles(s.movesets(),s.styles(),[Profile::Agile,Profile::Power]).unwrap();
        assert_eq!(l.state().appearances(),pair);l.toggle_dummy_record().unwrap();
        assert!(l.configure_appearance(s.movesets(),s.styles(),s.profiles(),DEFAULT_PAIR).is_err());
        l.toggle_dummy_record().unwrap();l.step([RIGHT,LEFT]).unwrap();
        assert!(l.configure_appearance(s.movesets(),s.styles(),s.profiles(),DEFAULT_PAIR).is_err());
        let r=l.export().unwrap();l.reset();assert_eq!(l.state().appearances(),pair);
        let mut restored=Lab::default();restored.start_playback(r);restored.seek(0).unwrap();
        restored.takeover(1).unwrap();restored.step([0,0]).unwrap();assert_eq!(restored.export().unwrap().appearances(),pair);
        let init=State::with_appearance(s.movesets(),s.styles(),s.profiles(),pair);
        let mut a=Endpoint::new(init,123,0).unwrap();
        let wrong=Endpoint::new(s,123,1).unwrap();assert_eq!(a.receive(&wrong.control()),Err(NetError::Rules));assert!(!a.ready());
        let mut b=Endpoint::new(init,123,1).unwrap();a.receive(&b.control()).unwrap();b.receive(&a.control()).unwrap();assert!(a.ready()&&b.ready());
    }
}
