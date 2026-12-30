//! Frame-indexed rollback, including frames after a predicted KO.
use crate::State;
use std::collections::VecDeque;
#[derive(Debug, PartialEq, Eq)]
pub enum Error { Expired, Future, Overflow, InvalidLength }
pub struct Session { state: State, frame: u64, capacity: usize, history: VecDeque<(u64, State, [u8;2])> }
impl Session {
    pub fn new(state: State, capacity: usize) -> Self { Self { state, frame: 0, capacity, history: VecDeque::new() } }
    pub fn state(&self) -> State { self.state }
    pub fn frame(&self) -> u64 { self.frame }
    /// State before input frame n, or the current state at the current boundary.
    pub fn state_at(&self, frame: u64) -> Option<State> {
        if frame == self.frame { Some(self.state) }
        else { self.history.iter().find(|e| e.0 == frame).map(|e| e.1) }
    }
    pub fn advance(&mut self, input: [u8;2]) -> Result<(),Error> {
        let next = self.frame.checked_add(1).ok_or(Error::Overflow)?;
        self.history.push_back((self.frame,self.state,input));
        self.state.step(input); self.frame=next;
        while self.history.len()>self.capacity { self.history.pop_front(); }
        Ok(())
    }
    /// Replace the input suffix and replay once. Validation precedes mutation.
    pub fn correct_suffix(&mut self, frame: u64, inputs: &[[u8; 2]]) -> Result<(), Error> {
        if frame >= self.frame { return Err(Error::Future); }
        let i = self.history.iter().position(|e| e.0 == frame).ok_or(Error::Expired)?;
        if inputs.len() != self.history.len() - i { return Err(Error::InvalidLength); }
        self.state = self.history[i].1;
        self.frame = frame;
        self.history.truncate(i);
        for &input in inputs { self.advance(input)?; }
        Ok(())
    }
    pub fn correct(&mut self, frame: u64, input: [u8;2]) -> Result<(),Error> {
        if frame>=self.frame { return Err(Error::Future); }
        let i=self.history.iter().position(|e| e.0==frame).ok_or(Error::Expired)?;
        let mut replay: Vec<_>=self.history.iter().skip(i).map(|e|e.2).collect();
        replay[0]=input; self.state=self.history[i].1; self.frame=frame; self.history.truncate(i);
        for x in replay { self.advance(x)?; } Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*; use crate::{ATTACK,GUARD,RIGHT,LEFT};
    #[test] fn predicted_ko_can_be_reversed() {
        let mut s=State::default(); s.fighters[0].x=-40; s.fighters[1].x=40; s.fighters[1].health=80;
        let mut a=Session::new(s,32); let mut b=Session::new(s,32);
        for i in 0..20 { let x=if i==0 {ATTACK} else {0}; a.advance([x,0]).unwrap(); b.advance([x,if i==3 {GUARD} else {0}]).unwrap(); }
        assert_eq!(a.state().fighters[1].health,0); a.correct(3,[0,GUARD]).unwrap(); assert_eq!(a.state(),b.state()); assert_eq!(a.frame(),20);
    }
    #[test] fn multiple_corrections() {
        let mut a=Session::new(State::default(),64); let mut b=Session::new(State::default(),64);
        for i in 0..40 { a.advance([RIGHT,LEFT]).unwrap(); b.advance(if i==10 || i==22 {[0,0]} else {[RIGHT,LEFT]}).unwrap(); }
        a.correct(22,[0,0]).unwrap(); a.correct(10,[0,0]).unwrap(); assert_eq!(a.state(),b.state());
    }
    #[test] fn rejects_missing_frames_without_mutation() {
        let mut a=Session::new(State::default(),1); a.advance([0,0]).unwrap(); a.advance([0,0]).unwrap(); let s=a.state();
        assert_eq!(a.correct(0,[0,0]),Err(Error::Expired)); assert_eq!(a.correct(2,[0,0]),Err(Error::Future)); assert_eq!(a.state(),s);
    }
}
