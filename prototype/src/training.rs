//! Local-only replay, branch takeover and dummy input recording.
//! No changes to authoritative combat rules or networked modes.
use crate::{State, controls::Style, profiles::Profile, appearance::{self,Appearance}, moveset::Moveset, rollback::Session, replay::{Replay,Error as ReplayError}};

pub const DUMMY_LIMIT: usize = 600;
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error { Input, Mode, Position, Empty, Simulation, Replay(ReplayError) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DummyMode { Idle, Record, Loop }

struct Playback { source:Replay, cursor:usize, takeover:Option<usize> }

pub struct Lab {
    session:Session,
    trace:Vec<[u8;2]>,
    playback:Option<Playback>,
    dummy:Vec<u8>,
    dummy_mode:DummyMode,
    dummy_pos:usize,
}
impl Default for Lab {
    fn default() -> Self {
        Self::with_movesets([Moveset::default();2])
    }
}
impl Lab {
    pub fn with_movesets(pair:[Moveset;2])->Self {Self::with_config(pair,[Style::Classic;2])}
    pub fn with_config(pair:[Moveset;2],styles:[Style;2])->Self {
        Self::with_profiles(pair,styles,[Profile::Balanced;2])
    }
    pub fn with_profiles(pair:[Moveset;2],styles:[Style;2],profiles:[Profile;2])->Self {
        Self::with_appearance(pair,styles,profiles,appearance::DEFAULT_PAIR)
    }
    pub fn with_appearance(pair:[Moveset;2],styles:[Style;2],profiles:[Profile;2],appearance:[Appearance;2])->Self {
        Self {session:Session::new(State::with_appearance(pair,styles,profiles,appearance),32),trace:Vec::new(),playback:None,
            dummy:Vec::new(),dummy_mode:DummyMode::Idle,dummy_pos:0}
    }
    pub fn configure(&mut self,pair:[Moveset;2])->Result<(),Error>{self.configure_match(pair,self.state().styles())}
    pub fn configure_match(&mut self,pair:[Moveset;2],styles:[Style;2])->Result<(),Error>{
        self.configure_profiles(pair,styles,self.state().profiles())
    }
    pub fn configure_profiles(&mut self,pair:[Moveset;2],styles:[Style;2],profiles:[Profile;2])->Result<(),Error>{
        self.configure_appearance(pair,styles,profiles,self.state().appearances())
    }
    pub fn configure_appearance(&mut self,pair:[Moveset;2],styles:[Style;2],profiles:[Profile;2],appearance:[Appearance;2])->Result<(),Error>{
        if self.frame()!=0 || self.playback.is_some() || self.dummy_mode!=DummyMode::Idle {return Err(Error::Mode);}
        self.session=Session::new(State::with_appearance(pair,styles,profiles,appearance),32);Ok(())
    }
    pub fn state(&self) -> State { self.session.state() }
    pub fn frame(&self) -> u64 { self.session.frame() }
    pub fn reset(&mut self) {
        self.session=Session::new(State::with_appearance(self.state().movesets(),self.state().styles(),self.state().profiles(),self.state().appearances()),32); self.trace.clear(); self.playback=None;
        self.dummy_mode=DummyMode::Idle; self.dummy_pos=0; // keep the recorded clip
    }
    pub fn recorded_len(&self) -> usize { self.trace.len() }
    pub fn playback_info(&self) -> (u8,usize,usize,Option<usize>) {
        match &self.playback {
            None => (0,self.trace.len(),0,None),
            Some(p) => (if p.takeover.is_some(){2}else{1},p.cursor,p.source.len(),p.takeover),
        }
    }
    pub fn dummy_info(&self) -> (DummyMode,usize,usize) { (self.dummy_mode,self.dummy.len(),self.dummy_pos) }

    pub fn toggle_dummy_record(&mut self) -> Result<(),Error> {
        if self.playback.is_some() { return Err(Error::Mode); }
        if self.dummy_mode==DummyMode::Record { self.dummy_mode=DummyMode::Idle; }
        else { self.dummy.clear(); self.dummy_pos=0; self.dummy_mode=DummyMode::Record; }
        Ok(())
    }
    pub fn toggle_dummy_loop(&mut self) -> Result<(),Error> {
        if self.playback.is_some() || self.dummy_mode==DummyMode::Record { return Err(Error::Mode); }
        if self.dummy_mode==DummyMode::Loop { self.dummy_mode=DummyMode::Idle; }
        else {
            if self.dummy.is_empty() { return Err(Error::Empty); }
            if self.dummy.iter().any(|&b|!self.state().styles()[1].accepts(b)){return Err(Error::Input);}
            self.dummy_mode=DummyMode::Loop; self.dummy_pos=0;
        }
        Ok(())
    }

    pub fn step(&mut self, live:[u8;2]) -> Result<(),Error> {
        if !self.state().accepts(live) { return Err(Error::Input); }
        let mut actual=live;
        let state=self.state();
        if let Some(p)=&mut self.playback {
            if p.cursor>=p.source.len() || state.remaining==0 || state.fighters.iter().any(|f| f.health==0) { return Ok(()); }
            actual=p.source.inputs()[p.cursor];
            if let Some(player)=p.takeover { actual[player]=live[player]; }
            p.cursor+=1;
        } else if self.dummy_mode==DummyMode::Loop {
            actual[1]=self.dummy[self.dummy_pos];
        }
        let tick=self.session.state().tick;
        self.session.advance(actual).map_err(|_|Error::Simulation)?;
        if self.session.state().tick!=tick {
            self.trace.push(actual);
            if self.dummy_mode==DummyMode::Record {
                self.dummy.push(actual[1]);
                if self.dummy.len()==DUMMY_LIMIT { self.dummy_mode=DummyMode::Idle; }
            } else if self.dummy_mode==DummyMode::Loop {
                self.dummy_pos=(self.dummy_pos+1)%self.dummy.len();
            }
        }
        Ok(())
    }

    /// During ordinary playback export the complete source, not a partial
    /// prefix. During takeover or live play, export the actual recorded branch.
    pub fn export(&self) -> Result<Replay,Error> {
        if let Some(p)=&self.playback {
            if p.takeover.is_none() { return Ok(p.source.clone()); }
        }
        Replay::with_appearance(self.trace.clone(),self.state().movesets(),self.state().styles(),self.state().profiles(),self.state().appearances()).map_err(Error::Replay)
    }
    pub fn start_playback(&mut self, source:Replay) {
        self.reset();
        self.session=Session::new(State::with_appearance(source.movesets(),source.styles(),source.profiles(),source.appearances()),32);
        self.playback=Some(Playback { source,cursor:0,takeover:None });
    }
    pub fn replay_current(&mut self) -> Result<(),Error> {
        let source=self.export()?; self.start_playback(source); Ok(())
    }
    pub fn load_bytes(&mut self, bytes:&[u8]) -> Result<(),Error> {
        let source=Replay::decode(bytes).map_err(Error::Replay)?;
        self.start_playback(source); Ok(())
    }
    pub fn seek(&mut self, frame:usize) -> Result<(),Error> {
        let p=self.playback.as_mut().ok_or(Error::Mode)?;
        if p.takeover.is_some() { return Err(Error::Mode); }
        if frame>p.source.len() { return Err(Error::Position); }
        let mut session=Session::new(State::with_appearance(p.source.movesets(),p.source.styles(),p.source.profiles(),p.source.appearances()),32);
        for &input in &p.source.inputs()[..frame] { session.advance(input).map_err(|_|Error::Simulation)?; }
        self.session=session;
        self.trace=p.source.inputs()[..frame].to_vec();
        p.cursor=frame; Ok(())
    }
    pub fn takeover(&mut self, player:usize) -> Result<(),Error> {
        let p=self.playback.as_mut().ok_or(Error::Mode)?;
        if player>1 || p.takeover.is_some() || p.cursor>=p.source.len() { return Err(Error::Mode); }
        p.takeover=Some(player); Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ATTACK,GUARD,LEFT,RIGHT,JUMP};
    #[test]
    fn record_play_seek_and_branch() {
        let mut lab=Lab::default();
        for i in 0..120 { lab.step([if i%17==0 { ATTACK } else {RIGHT},LEFT]).unwrap(); }
        let recorded=lab.export().unwrap();
        let original=lab.state();
        assert_eq!(recorded.len(),120);
        lab.replay_current().unwrap();
        for _ in 0..120 { lab.step([JUMP,GUARD]).unwrap(); }
        assert_eq!(lab.state(),original);
        lab.step([0,0]).unwrap(); assert_eq!(lab.frame(),120);
        lab.seek(40).unwrap();
        assert_eq!(lab.state(),recorded.state_at(40).unwrap());
        lab.takeover(0).unwrap();
        for _ in 40..120 { lab.step([LEFT,GUARD]).unwrap(); }
        let branch=lab.export().unwrap();
        assert_eq!(&branch.inputs()[..40],&recorded.inputs()[..40]);
        assert!(branch.inputs()[40..].iter().all(|i|i[0]==LEFT && i[1]==LEFT));
        assert_ne!(lab.state(),original);
        assert_eq!(branch.state_at(branch.len()).unwrap(),lab.state());
        assert_eq!(lab.seek(0),Err(Error::Mode));
    }
    #[test]
    fn takeover_second_player_and_invalid_import_atomic() {
        let mut lab=Lab::default();
        for _ in 0..20 { lab.step([RIGHT,LEFT]).unwrap(); }
        let bytes=lab.export().unwrap().encode();
        let before=lab.state();
        assert!(lab.load_bytes(&bytes[..12]).is_err());
        assert_eq!(lab.state(),before);
        lab.load_bytes(&bytes).unwrap(); lab.seek(4).unwrap(); lab.takeover(1).unwrap();
        for _ in 4..20 { lab.step([0,GUARD]).unwrap(); }
        let branch=lab.export().unwrap();
        assert!(branch.inputs()[4..].iter().all(|&x|x==[RIGHT,GUARD]));
    }
    #[test]
    fn dummy_records_loops_and_resets_without_affecting_p1() {
        let mut lab=Lab::default(); lab.toggle_dummy_record().unwrap();
        for &v in &[LEFT,GUARD,JUMP] { lab.step([0,v]).unwrap(); }
        lab.toggle_dummy_record().unwrap(); lab.reset();
        assert_eq!(lab.dummy_info(),(DummyMode::Idle,3,0));
        lab.toggle_dummy_loop().unwrap();
        let mut truth=State::default();
        for i in 0..12 {
            lab.step([RIGHT,ATTACK]).unwrap();
            truth.step([RIGHT,[LEFT,GUARD,JUMP][i%3]]);
        }
        assert_eq!(lab.state(),truth);
        assert_eq!(lab.dummy_info(),(DummyMode::Loop,3,0));
        lab.toggle_dummy_loop().unwrap(); lab.step([0,ATTACK]).unwrap();
        assert_eq!(lab.export().unwrap().inputs()[12],[0,ATTACK]);
    }
    #[test]
    fn bounded_dummy_and_replay_stays_local() {
        let mut lab=Lab::default(); lab.toggle_dummy_record().unwrap();
        for _ in 0..DUMMY_LIMIT+5 { lab.step([0,0]).unwrap(); }
        assert_eq!(lab.dummy_info(),(DummyMode::Idle,DUMMY_LIMIT,0));
        lab.replay_current().unwrap();
        assert_eq!(lab.toggle_dummy_record(),Err(Error::Mode));
        assert_eq!(lab.toggle_dummy_loop(),Err(Error::Mode));
        assert_eq!(lab.takeover(2),Err(Error::Mode));
        assert_eq!(lab.seek(DUMMY_LIMIT+6),Err(Error::Position));
    }
}
