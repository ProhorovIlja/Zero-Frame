//! Transport-independent two-player rollback prediction. No sockets or wall clock.
use crate::{rollback::Session, State};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidPlayer, InvalidCapacity, InvalidInput, Expired, Future, Conflict, WindowFull, Internal }

#[derive(Clone, Copy)]
struct Entry { frame: u64, local: u8, remote: Option<u8>, used: u8 }

/// Last-known-input prediction. Unknown frames are never evicted.
/// The caller handles transport, future input buffering and retransmission.
pub struct Peer {
    session: Session,
    local_player: usize,
    capacity: usize,
    history: VecDeque<Entry>,
    prior_remote: u8,
    corrections: u64,
    replayed: u64,
}

impl Peer {
    pub fn new(state: State, local_player: usize, capacity: usize) -> Result<Self, Error> {
        if local_player > 1 { return Err(Error::InvalidPlayer); }
        if capacity == 0 { return Err(Error::InvalidCapacity); }
        Ok(Self { session: Session::new(state,capacity), local_player, capacity, history: VecDeque::new(), prior_remote: 0, corrections: 0, replayed: 0 })
    }
    pub fn frame(&self) -> u64 { self.session.frame() }
    pub fn state(&self) -> State { self.session.state() }
    pub fn corrections(&self) -> u64 { self.corrections }
    pub fn replayed(&self) -> u64 { self.replayed }
    pub fn pending(&self) -> usize { self.history.iter().filter(|e| e.remote.is_none()).count() }
    /// All frames strictly below this boundary have authoritative remote input.
    pub fn confirmed_before(&self) -> u64 {
        self.history.iter().find(|e| e.remote.is_none()).map_or(self.frame(), |e| e.frame)
    }
    /// Only fully confirmed state boundaries can be used for desync checks.
    pub fn confirmed_state_at(&self, frame: u64) -> Option<State> {
        if frame > self.confirmed_before() { None } else { self.session.state_at(frame) }
    }
    fn ordered(&self, local: u8, remote: u8) -> [u8; 2] {
        if self.local_player == 0 { [local,remote] } else { [remote,local] }
    }
    pub fn advance(&mut self, local: u8, remote: Option<u8>) -> Result<(), Error> {
        if !self.state().styles()[self.local_player].accepts(local) || remote.is_some_and(|b| !self.state().styles()[1-self.local_player].accepts(b)) { return Err(Error::InvalidInput); }
        if self.history.len() == self.capacity && self.history.front().is_some_and(|e| e.remote.is_none()) {
            return Err(Error::WindowFull);
        }
        let predicted = remote.unwrap_or_else(|| self.history.back().map_or(self.prior_remote, |e| e.used));
        let frame = self.frame();
        self.session.advance(self.ordered(local,predicted)).map_err(|_| Error::Internal)?;
        self.history.push_back(Entry { frame,local,remote,used:predicted });
        if self.history.len() > self.capacity {
            self.prior_remote = self.history.pop_front().unwrap().remote.unwrap();
        }
        Ok(())
    }
    /// Validate a retained input before a transport commits a received batch.
    pub fn validate_remote(&self, frame: u64, remote: u8) -> Result<(), Error> {
        if !self.state().styles()[1-self.local_player].accepts(remote) { return Err(Error::InvalidInput); }
        if frame >= self.frame() { return Err(Error::Future); }
        let entry = self.history.iter().find(|e| e.frame == frame).ok_or(Error::Expired)?;
        if entry.remote.is_some_and(|old| old != remote) { return Err(Error::Conflict); }
        Ok(())
    }
    /// Accept an authoritative remote input for a previously simulated frame.
    /// Identical duplicates are harmless while retained; conflicts are rejected.
    pub fn receive(&mut self, frame: u64, remote: u8) -> Result<(), Error> {
        if !self.state().styles()[1-self.local_player].accepts(remote) { return Err(Error::InvalidInput); }
        if frame >= self.frame() { return Err(Error::Future); }
        let pos = self.history.iter().position(|e| e.frame == frame).ok_or(Error::Expired)?;
        if let Some(old) = self.history[pos].remote {
            return if old == remote { Ok(()) } else { Err(Error::Conflict) };
        }
        self.history[pos].remote = Some(remote);
        let mut last = self.prior_remote;
        let mut first_change = None;
        for (i,e) in self.history.iter_mut().enumerate() {
            if let Some(value) = e.remote { last = value; }
            if e.used != last {
                first_change.get_or_insert(i);
                e.used = last;
            }
        }
        if let Some(i) = first_change {
            let inputs: Vec<_> = self.history.iter().skip(i).map(|e| self.ordered(e.local,e.used)).collect();
            self.session.correct_suffix(self.history[i].frame,&inputs).map_err(|_| Error::Internal)?;
            self.corrections = self.corrections.saturating_add(1);
            self.replayed = self.replayed.saturating_add(inputs.len() as u64);
        }
        Ok(())
    }
}

/// Deterministic local test harness: P2's input is delivered later, with jitter,
/// out-of-order arrival, and a delayed copy standing in for a retry after loss.
pub struct LatencyLab {
    peer: Peer,
    packets: Vec<(u64,u64,u8)>,
    clock: u64,
}
impl LatencyLab {
    pub fn new(state: State) -> Self {
        Self { peer: Peer::new(state,0,32).unwrap(), packets: Vec::new(), clock: 0 }
    }
    pub fn peer(&self) -> &Peer { &self.peer }
    pub fn step(&mut self, p1: u8, p2: u8) -> Result<(), Error> {
        if !self.peer.state().accepts([p1,p2]) { return Err(Error::InvalidInput); }
        let frame = self.peer.frame();
        self.deliver_due()?;
        self.peer.advance(p1,None)?;
        let delay = 3 + frame % 4 + if frame % 7 == 0 { 6 } else { 0 };
        self.packets.push((self.clock + delay,frame,p2));
        self.clock += 1;
        Ok(())
    }
    fn deliver_due(&mut self) -> Result<(),Error> {
        let mut i = 0;
        while i < self.packets.len() {
            if self.packets[i].0 <= self.clock {
                let (_,frame,input) = self.packets.remove(i);
                self.peer.receive(frame,input)?;
            } else { i += 1; }
        }
        Ok(())
    }
    /// Drain the simulated link without simulating any additional game frames.
    pub fn flush(&mut self) -> Result<(),Error> {
        self.packets.sort_by_key(|p| p.0);
        for (_,frame,input) in self.packets.drain(..) { self.peer.receive(frame,input)?; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ATTACK,GUARD,JUMP,LEFT,RIGHT};
    #[test]
    fn predicts_last_known_and_replays_suffix() {
        let mut p = Peer::new(State::default(),0,8).unwrap();
        let mut truth = State::default();
        for _ in 0..5 { p.advance(0,None).unwrap(); truth.step([0,LEFT]); }
        p.receive(0,LEFT).unwrap();
        assert_eq!(p.state(),truth);
        assert_eq!(p.replayed(),5);
        assert_eq!(p.confirmed_before(),1);
        p.receive(0,LEFT).unwrap();
        assert_eq!(p.corrections(),1);
        assert_eq!(p.receive(0,RIGHT),Err(Error::Conflict));
    }
    #[test]
    fn stalls_before_eviction_of_unconfirmed_input() {
        let mut p = Peer::new(State::default(),0,2).unwrap();
        p.advance(0,None).unwrap();
        p.advance(0,Some(0)).unwrap();
        let before = p.state();
        assert_eq!(p.advance(0,Some(0)),Err(Error::WindowFull));
        assert_eq!((p.state(),p.frame()),(before,2));
        p.receive(0,0).unwrap();
        p.advance(0,None).unwrap();
        assert_eq!(p.receive(0,0),Err(Error::Expired));
        assert_eq!(p.receive(3,0),Err(Error::Future));
    }
    #[test]
    fn late_guard_reverses_predicted_ko() {
        let mut s = State::default();
        s.fighters[0].x=-40; s.fighters[1].x=40; s.fighters[1].health=80;
        let mut p = Peer::new(s,0,32).unwrap();
        let mut truth = s;
        for i in 0..20 {
            let a = if i==0 { ATTACK } else { 0 };
            p.advance(a,None).unwrap();
            truth.step([a,if i>=3 { GUARD } else { 0 }]);
        }
        assert_eq!(p.state().fighters[1].health,0);
        p.receive(3,GUARD).unwrap();
        assert_eq!(p.state(),truth);
        assert_eq!(p.frame(),20);
    }
    #[test]
    fn two_peers_converge_with_reordering_and_delayed_delivery() {
        let mut a=LatencyLab::new(State::default());
        let mut b=Peer::new(State::default(),1,32).unwrap();
        let mut truth=State::default();
        let mut pending=Vec::new();
        for f in 0..600u64 {
            let x = if f%19==0 { ATTACK } else if f%21==0 { JUMP } else { RIGHT };
            let y = if f%17==0 { ATTACK } else if f%5==0 { GUARD } else { LEFT };
            a.step(x,y).unwrap();
            b.advance(y,None).unwrap();
            pending.push((f+1+f%8,f,x));
            let mut i=0;
            while i<pending.len() {
                if pending[i].0<=f {
                    let (_,frame,v)=pending.remove(i); b.receive(frame,v).unwrap();
                } else { i+=1; }
            }
            truth.step([x,y]);
        }
        a.flush().unwrap();
        pending.reverse();
        for (_,frame,v) in pending { b.receive(frame,v).unwrap(); }
        assert_eq!(a.peer().state(),truth);
        assert_eq!(b.state(),truth);
        assert_eq!(a.peer().confirmed_before(),600);
        assert_eq!(b.confirmed_before(),600);
        assert!(a.peer().corrections()>0 && b.corrections()>0);
        println!("600 frames: peer A corrections={}, replayed={}; peer B corrections={}, replayed={}",a.peer().corrections(),a.peer().replayed(),b.corrections(),b.replayed());
    }
    #[test]
    fn validates_inputs_and_configuration() {
        assert!(matches!(Peer::new(State::default(),2,32),Err(Error::InvalidPlayer)));
        assert!(matches!(Peer::new(State::default(),0,0),Err(Error::InvalidCapacity)));
        let mut p=Peer::new(State::default(),0,4).unwrap();
        assert_eq!(p.advance(128,None),Err(Error::InvalidInput));
        assert_eq!(p.frame(),0);
        p.advance(0,None).unwrap();
        assert_eq!(p.receive(0,128),Err(Error::InvalidInput));
        assert_eq!(p.pending(),1);
    }
}
