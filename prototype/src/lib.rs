//! Experimental deterministic 60 Hz simulation. Values are placeholders.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const ATTACK: u8 = 4;
pub const JUMP: u8 = 8;
pub const GUARD: u8 = 16;
pub const ROUND_TICKS: u32 = 99 * 60;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter { pub x: i32, pub y: i32, pub vy: i32, pub health: u16, pub age: u8, pub facing: i8, pub previous: u8 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State { pub tick: u32, pub remaining: u32, pub fighters: [Fighter; 2] }
impl Default for State {
    fn default() -> Self {
        let f = Fighter { x: -100, y: 0, vy: 0, health: 1000, age: 0, facing: 1, previous: 0 };
        Self { tick: 0, remaining: ROUND_TICKS, fighters: [f, Fighter { x: 100, facing: -1, ..f }] }
    }
}
impl State {
    pub fn reset(&mut self) { *self = Self::default(); }
    /// Versioned canonical little-endian encoding, independent of struct padding.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.tick.to_le_bytes()); b.extend(self.remaining.to_le_bytes());
        for f in self.fighters {
            b.extend(f.x.to_le_bytes()); b.extend(f.y.to_le_bytes()); b.extend(f.vy.to_le_bytes());
            b.extend(f.health.to_le_bytes()); b.extend([f.age, f.facing as u8, f.previous]);
        }
        b
    }
    /// Diagnostic checksum, not a cryptographic integrity mechanism.
    pub fn checksum(&self) -> u64 {
        self.canonical_bytes().iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
    }
    pub fn step(&mut self, input: [u8; 2]) {
        if self.remaining == 0 || self.fighters.iter().any(|f| f.health == 0) { return; }
        let input = input.map(|b| b & (LEFT | RIGHT | ATTACK | JUMP | GUARD));
        let old = self.fighters;
        for (f, bits) in self.fighters.iter_mut().zip(input) {
            if f.age == 0 && bits & GUARD == 0 {
                let dx = i32::from(bits & RIGHT != 0) - i32::from(bits & LEFT != 0);
                f.x = (f.x + dx * 8).clamp(-1000, 1000);
                if bits & ATTACK != 0 && f.previous & ATTACK == 0 { f.age = 1; }
            } else if f.age != 0 { f.age = if f.age >= 12 { 0 } else { f.age + 1 }; }
            if f.y == 0 && f.age == 0 && bits & GUARD == 0 && bits & JUMP != 0 && f.previous & JUMP == 0 { f.vy = 24; }
            f.y = (f.y + f.vy).max(0);
            f.vy = if f.y == 0 { 0 } else { f.vy - 2 };
            f.previous = bits;
        }
        // Grounded pushboxes: preserve prior ordering and resolve symmetrically.
        if self.fighters.iter().all(|f| f.y < 48) {
            let (l,r) = if old[0].x <= old[1].x { (0,1) } else { (1,0) };
            if self.fighters[r].x - self.fighters[l].x < 48 {
                let center = ((self.fighters[l].x + self.fighters[r].x) / 2).clamp(-976,976);
                self.fighters[l].x = center - 24;
                self.fighters[r].x = center + 24;
            }
        }
        let [a,b] = self.fighters;
        if a.x != b.x {
            self.fighters[0].facing = if a.x < b.x { 1 } else { -1 };
            self.fighters[1].facing = -self.fighters[0].facing;
        }
        if a.x.abs_diff(b.x) <= 120 && a.y.abs_diff(b.y) <= 48 {
            if a.age == 4 { self.fighters[1].health = b.health.saturating_sub(if b.age == 0 && b.y == 0 && input[1] & GUARD != 0 { 0 } else { 80 }); }
            if b.age == 4 { self.fighters[0].health = a.health.saturating_sub(if a.age == 0 && a.y == 0 && input[0] & GUARD != 0 { 0 } else { 80 }); }
        }
        self.tick += 1;
        self.remaining -= 1;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn replay_and_restore() {
        let mut s = State::default();
        let trace: Vec<_> = (0..600).map(|i| [if i%17==0 { ATTACK } else { RIGHT }, if i%19==0 { ATTACK } else { LEFT }]).collect();
        for &x in &trace[..100] { s.step(x); }
        let snapshot = s;
        for &x in &trace[100..] { s.step(x); }
        let mut restored = snapshot;
        for &x in &trace[100..] { restored.step(x); }
        assert_eq!(s, restored);
        let mut fresh = State::default();
        for &x in &trace { fresh.step(x); }
        assert_eq!(s, fresh);
    }
    #[test] fn simultaneous_single_hit() {
        let mut s = State::default();
        s.fighters[0].x = -40; s.fighters[1].x = 40;
        for _ in 0..20 { s.step([ATTACK, ATTACK]); }
        assert_eq!(s.fighters.map(|f| f.health), [920,920]);
    }
    #[test] fn timer_and_bounds() {
        let mut s = State::default();
        for _ in 0..ROUND_TICKS+1 { s.step([LEFT, RIGHT]); }
        assert_eq!(s.tick, ROUND_TICKS);
        assert_eq!(s.remaining, 0);
        assert_eq!(s.fighters.map(|f| f.x), [-1000,1000]);
    }
}

/// Bounded local rollback history. Inputs are authoritative only when supplied by caller.
#[derive(Debug, PartialEq, Eq)]
pub enum RollbackError { OutsideHistory, RoundEnded }
pub struct Timeline { pub state: State, history: std::collections::VecDeque<(State, [u8;2])>, capacity: usize }
impl Timeline {
    pub fn new(capacity: usize) -> Self { Self { state: State::default(), history: Default::default(), capacity } }
    pub fn advance(&mut self, input: [u8;2]) -> Result<(), RollbackError> {
        let before = self.state;
        self.state.step(input);
        if before.tick == self.state.tick { return Err(RollbackError::RoundEnded); }
        self.history.push_back((before,input));
        while self.history.len() > self.capacity { self.history.pop_front(); }
        Ok(())
    }
    pub fn correct(&mut self, tick: u32, input: [u8;2]) -> Result<(), RollbackError> {
        let i = self.history.iter().position(|(s,_)| s.tick == tick).ok_or(RollbackError::OutsideHistory)?;
        let mut replay: Vec<_> = self.history.iter().skip(i).map(|(_,x)| *x).collect();
        replay[0] = input;
        self.state = self.history[i].0;
        self.history.truncate(i);
        for x in replay { if self.advance(x).is_err() { break; } }
        Ok(())
    }
}
#[cfg(test)]
mod extended_tests {
    use super::*;
    #[test] fn jump_lands_and_reset() {
        let mut s = State::default(); s.step([JUMP,0]); assert!(s.fighters[0].y > 0);
        for _ in 0..60 { s.step([JUMP,0]); } assert_eq!(s.fighters[0].y,0);
        s.reset(); assert_eq!(s,State::default());
    }
    #[test] fn pushboxes_and_unknown_bits() {
        let mut s = State::default(); for _ in 0..100 { s.step([RIGHT,LEFT]); }
        assert_eq!(s.fighters[1].x-s.fighters[0].x,48);
        let mut a = s; let mut b = s; a.step([0xe0,0]); b.step([0,0]); assert_eq!(a,b);
    }
    #[test] fn correction_matches_authoritative_trace() {
        let mut t = Timeline::new(32); let mut truth = State::default();
        for i in 0..30 { let x = if i==12 {[JUMP,LEFT]} else {[RIGHT,LEFT]}; truth.step(x); t.advance([RIGHT,LEFT]).unwrap(); }
        assert_ne!(t.state,truth); t.correct(12,[JUMP,LEFT]).unwrap();
        assert_eq!(t.state,truth); assert_eq!(t.state.checksum(),truth.checksum());
    }
    #[test] fn expired_history_rejected() {
        let mut t = Timeline::new(2); for _ in 0..3 { t.advance([0,0]).unwrap(); }
        let before=t.state; assert_eq!(t.correct(0,[JUMP,0]),Err(RollbackError::OutsideHistory)); assert_eq!(before,t.state);
    }
}

#[cfg(test)]
mod defense_tests {
    use super::*;
    #[test] fn grounded_guard_blocks_normal() {
        let mut s = State::default(); s.fighters[0].x = -40; s.fighters[1].x = 40;
        for _ in 0..4 { s.step([ATTACK, GUARD]); }
        assert_eq!(s.fighters[1].health,1000);
    }
    #[test] fn attacking_fighter_cannot_cancel_into_guard() {
        let mut s = State::default(); s.fighters[0].x = -40; s.fighters[1].x = 40;
        s.step([ATTACK,ATTACK]); for _ in 0..3 { s.step([0,GUARD]); }
        assert_eq!(s.fighters.map(|f| f.health),[920,920]);
    }
}

pub mod rollback;

pub mod peer;

pub mod wire;

pub mod transport;

pub mod replay;
pub mod training;
