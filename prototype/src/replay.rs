//! Versioned deterministic input replays. Includes both validated strike loadouts.
use crate::{State, ROUND_TICKS,moveset::{self,Moveset},controls::{self,Style},profiles::{self,Profile},appearance::{self,Appearance}};
const MAGIC: &[u8;4] = b"ZFRP";
const FORMAT: u16 = 6;
// Bump on incompatible simulation or default-state changes (not transport changes).
const COMBAT_REVISION: u16 = 17;
const STYLE_OFFSET:usize=28+moveset::SLOT_COUNT*2;
const PROFILE_OFFSET:usize=STYLE_OFFSET+2;
const APPEARANCE_OFFSET:usize=PROFILE_OFFSET+2;
const HEADER:usize=APPEARANCE_OFFSET+2;
pub const MAX_FRAMES: usize = ROUND_TICKS as usize;
pub const MAX_BYTES: usize = HEADER + MAX_FRAMES*2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error { Length, Magic, Version, Input, RoundEnded, Checksum, Position, Moveset, Style, Profile, Appearance }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay { inputs: Vec<[u8;2]>, final_checksum: u64, movesets:[Moveset;2],styles:[Style;2],profiles:[Profile;2],appearance:[Appearance;2] }

fn trace_checksum(inputs: &[[u8;2]]) -> u64 {
    inputs.iter().flatten().fold(0xcbf29ce484222325u64, |h,&b| (h^u64::from(b)).wrapping_mul(0x100000001b3))
}
impl Replay {
    pub fn from_inputs(inputs: Vec<[u8;2]>) -> Result<Self,Error> {
        Self::with_movesets(inputs,[Moveset::default();2])
    }
    pub fn with_movesets(inputs:Vec<[u8;2]>,movesets:[Moveset;2])->Result<Self,Error>{Self::with_config(inputs,movesets,[Style::Classic;2])}
    pub fn with_config(inputs:Vec<[u8;2]>,movesets:[Moveset;2],styles:[Style;2])->Result<Self,Error>{
        Self::with_profiles(inputs,movesets,styles,[Profile::Balanced;2])
    }
    pub fn with_profiles(inputs:Vec<[u8;2]>,movesets:[Moveset;2],styles:[Style;2],profiles:[Profile;2])->Result<Self,Error>{
        Self::with_appearance(inputs,movesets,styles,profiles,appearance::DEFAULT_PAIR)
    }
    pub fn with_appearance(inputs:Vec<[u8;2]>,movesets:[Moveset;2],styles:[Style;2],profiles:[Profile;2],appearance:[Appearance;2])->Result<Self,Error>{
        if inputs.is_empty() || inputs.len()>MAX_FRAMES { return Err(Error::Length); }
        let mut state=State::with_appearance(movesets,styles,profiles,appearance);
        for &bits in &inputs {
            if !state.accepts(bits) { return Err(Error::Input); }
            let tick=state.tick;
            state.step(bits);
            if state.tick==tick { return Err(Error::RoundEnded); }
        }
        Ok(Self { inputs,final_checksum:state.checksum(),movesets,styles,profiles,appearance })
    }
    pub fn movesets(&self)->[Moveset;2] {self.movesets}
    pub fn styles(&self)->[Style;2]{self.styles}
    pub fn profiles(&self)->[Profile;2]{self.profiles}
    pub fn appearances(&self)->[Appearance;2]{self.appearance}
    pub fn inputs(&self) -> &[[u8;2]] { &self.inputs }
    pub fn len(&self) -> usize { self.inputs.len() }
    pub fn is_empty(&self) -> bool { self.inputs.is_empty() }
    pub fn final_checksum(&self) -> u64 { self.final_checksum }
    pub fn state_at(&self, frame:usize) -> Result<State,Error> {
        if frame>self.len() { return Err(Error::Position); }
        let mut state=State::with_appearance(self.movesets,self.styles,self.profiles,self.appearance);
        for &input in &self.inputs[..frame] { state.step(input); }
        Ok(state)
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes=Vec::with_capacity(HEADER+2*self.len());
        bytes.extend(MAGIC); bytes.extend(FORMAT.to_le_bytes()); bytes.extend(COMBAT_REVISION.to_le_bytes());
        bytes.extend((self.len() as u32).to_le_bytes());
        bytes.extend(self.final_checksum.to_le_bytes()); bytes.extend(trace_checksum(&self.inputs).to_le_bytes());
        bytes.extend(moveset::encode_pair(self.movesets));
        bytes.extend(self.styles.map(|s|s as u8));
        bytes.extend(self.profiles.map(|p|p as u8));
        bytes.extend(self.appearance.map(|a|a.id()));
        for bits in &self.inputs { bytes.extend(bits); }
        bytes
    }
    pub fn decode(bytes:&[u8]) -> Result<Self,Error> {
        if bytes.len()<HEADER || bytes.len()>MAX_BYTES { return Err(Error::Length); }
        if &bytes[..4]!=MAGIC { return Err(Error::Magic); }
        if u16::from_le_bytes(bytes[4..6].try_into().unwrap())!=FORMAT ||
            u16::from_le_bytes(bytes[6..8].try_into().unwrap())!=COMBAT_REVISION { return Err(Error::Version); }
        let count=u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if count==0 || count>MAX_FRAMES || bytes.len()!=HEADER+2*count { return Err(Error::Length); }
        let inputs=bytes[HEADER..].chunks_exact(2).map(|p| [p[0],p[1]]).collect::<Vec<_>>();
        let pair=moveset::decode_pair(&bytes[28..STYLE_OFFSET]).map_err(|_|Error::Moveset)?;
        let styles=controls::decode_pair(&bytes[STYLE_OFFSET..PROFILE_OFFSET]).ok_or(Error::Style)?;
        let profiles=profiles::decode_pair(&bytes[PROFILE_OFFSET..APPEARANCE_OFFSET]).ok_or(Error::Profile)?;
        let appearance=appearance::decode_pair(&bytes[APPEARANCE_OFFSET..HEADER]).ok_or(Error::Appearance)?;
        let replay=Self::with_appearance(inputs,pair,styles,profiles,appearance)?;
        if replay.final_checksum!=u64::from_le_bytes(bytes[12..20].try_into().unwrap()) ||
            trace_checksum(&replay.inputs)!=u64::from_le_bytes(bytes[20..28].try_into().unwrap()) { return Err(Error::Checksum); }
        Ok(replay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ATTACK,GUARD,RIGHT,LEFT,JUMP};
    #[test]
    fn exact_replay_and_seek() {
        let inputs=(0..180).map(|i| [if i%17==0 { ATTACK } else { RIGHT },if i%13==0 { GUARD } else { LEFT }]).collect();
        let replay=Replay::from_inputs(inputs).unwrap();
        let decoded=Replay::decode(&replay.encode()).unwrap();
        assert_eq!(decoded,replay);
        let mut state=decoded.state_at(77).unwrap();
        for &x in &decoded.inputs()[77..] { state.step(x); }
        assert_eq!(state.checksum(),decoded.final_checksum());
        assert_eq!(decoded.state_at(181),Err(Error::Position));
        assert_eq!(decoded.state_at(0).unwrap(),State::default());
    }
    #[test]
    fn rejects_invalid_and_corrupt_replays() {
        let replay=Replay::from_inputs(vec![[RIGHT,JUMP];32]).unwrap();
        let bytes=replay.encode();
        for n in 0..bytes.len() { assert!(Replay::decode(&bytes[..n]).is_err()); }
        for (index,value,error) in [(0,0,Error::Magic),(4,1,Error::Version),(6,7,Error::Version),(8,255,Error::Length),(12,bytes[12]^1,Error::Checksum),(20,bytes[20]^1,Error::Checksum),(28,255,Error::Moveset),(HEADER,255,Error::Input)] {
            let mut mutated=bytes.clone(); mutated[index]=value;
            assert_eq!(Replay::decode(&mutated),Err(error));
        }
        let mut trailing=bytes; trailing.push(0);
        assert_eq!(Replay::decode(&trailing),Err(Error::Length));
        assert_eq!(Replay::from_inputs(vec![]),Err(Error::Length));
        assert_eq!(Replay::from_inputs(vec![[0,0];MAX_FRAMES+1]),Err(Error::Length));
    }
    #[test]
    fn full_timer_round_and_post_ko_rejection() {
        let replay=Replay::from_inputs(vec![[0,0];MAX_FRAMES]).unwrap();
        assert_eq!(replay.encode().len(),MAX_BYTES);
        assert_eq!(Replay::decode(&replay.encode()).unwrap().state_at(MAX_FRAMES).unwrap().remaining,0);
        let mut state=State::default();
        let mut inputs=Vec::new();
        for f in 0..MAX_FRAMES {
            let x=[if f%15==0 {ATTACK} else {RIGHT},LEFT];
            if state.fighters[1].health==0 { break; }
            state.step(x); inputs.push(x);
        }
        assert_eq!(state.fighters[1].health,0);
        assert!(Replay::from_inputs(inputs.clone()).is_ok());
        inputs.push([0,0]);
        assert_eq!(Replay::from_inputs(inputs),Err(Error::RoundEnded));
    }
}
