//! Experimental deterministic 60 Hz simulation. Values are placeholders.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const ATTACK: u8 = 4;
pub const ROUND_TICKS: u32 = 99 * 60;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter { pub x: i32, pub health: u16, pub age: u8, pub facing: i8, pub previous: u8 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State { pub tick: u32, pub remaining: u32, pub fighters: [Fighter; 2] }
impl Default for State {
    fn default() -> Self {
        let f = Fighter { x: -100, health: 1000, age: 0, facing: 1, previous: 0 };
        Self { tick: 0, remaining: ROUND_TICKS, fighters: [f, Fighter { x: 100, facing: -1, ..f }] }
    }
}
impl State {
    pub fn step(&mut self, input: [u8; 2]) {
        if self.remaining == 0 || self.fighters.iter().any(|f| f.health == 0) { return; }
        for (f, bits) in self.fighters.iter_mut().zip(input) {
            if f.age == 0 {
                let dx = i32::from(bits & RIGHT != 0) - i32::from(bits & LEFT != 0);
                f.x = (f.x + dx * 8).clamp(-1000, 1000);
                if bits & ATTACK != 0 && f.previous & ATTACK == 0 { f.age = 1; }
            } else { f.age = if f.age >= 12 { 0 } else { f.age + 1 }; }
            f.previous = bits;
        }
        let [a,b] = self.fighters;
        if a.x != b.x {
            self.fighters[0].facing = if a.x < b.x { 1 } else { -1 };
            self.fighters[1].facing = -self.fighters[0].facing;
        }
        if a.x.abs_diff(b.x) <= 120 {
            if a.age == 4 { self.fighters[1].health = b.health.saturating_sub(80); }
            if b.age == 4 { self.fighters[0].health = a.health.saturating_sub(80); }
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
