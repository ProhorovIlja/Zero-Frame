//! Offline free training: the bot only submits normal inputs to the combat core.
use crate::{State, ROUND_TICKS, LEFT, RIGHT, ATTACK, HEAVY, GUARD, CROUCH, controls::Style, combat::Level};

pub const REACTION_TICKS: usize = 12;
const REFILL_TICKS:u16 = 90;
const KO_TICKS:u16 = 45;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BotMode { #[default] Idle, StandGuard, LowGuard, RepeatAttack, Sparring }
impl BotMode {
    pub fn from_id(id:u8)->Option<Self> {
        [Self::Idle,Self::StandGuard,Self::LowGuard,Self::RepeatAttack,Self::Sparring].get(id as usize).copied()
    }
}
pub struct Practice {
    state:State, mode:BotMode, history:[State;REACTION_TICKS], cursor:usize,
    quiet:u16, ko:u16, last_input:u8, refills:u32,
}
impl Default for Practice {
    fn default()->Self {
        let state=State::default();
        Self{state, mode:BotMode::Idle, history:[state;REACTION_TICKS],cursor:0,quiet:0,ko:0,last_input:0,refills:0}
    }
}
impl Practice {
    pub fn state(&self)->State {self.state}
    pub fn status(&self)->[i32;5] {[self.mode as i32,self.last_input as i32,self.ko as i32,self.refills.min(i32::MAX as u32) as i32,REACTION_TICKS as i32]}
    pub fn reset(&mut self) {
        self.state.reset(); self.history=[self.state;REACTION_TICKS];
        self.cursor=0;self.quiet=0;self.ko=0;self.last_input=0;
    }
    pub fn set_mode(&mut self,mode:BotMode) {
        self.mode=mode;self.history=[self.state;REACTION_TICKS];self.cursor=0;
    }
    pub fn set_style(&mut self,style:Style) {
        self.state.fighters[0].style=style;self.reset();
    }
    fn bot(&self,seen:State)->u8 {
        let [p,b]=seen.fighters;
        let dx=p.x-b.x;
        let approach=if dx<0 {LEFT}else{RIGHT};
        match self.mode {
            BotMode::Idle=>0, BotMode::StandGuard=>GUARD, BotMode::LowGuard=>GUARD|CROUCH,
            BotMode::RepeatAttack|BotMode::Sparring=>{
                if self.mode==BotMode::Sparring && p.move_data().is_some() && dx.abs()<160 && seen.tick%100<72 {
                    return GUARD|if p.move_data().is_some_and(|d|d.level==Level::Low){CROUCH}else{0};
                }
                if dx.abs()>75 {return approach;}
                let cycle=seen.tick%52;
                if cycle==0 {ATTACK} else if cycle==26 && self.mode==BotMode::Sparring {HEAVY} else {0}
            }
        }
    }
    pub fn step(&mut self,player:u8)->bool {
        if !self.state.fighters[0].style.accepts(player) {return false;}
        if self.state.fighters.iter().any(|f| f.health==0) {
            self.ko+=1;
            if self.ko>=KO_TICKS {self.reset();}
            return true;
        }
        let seen=self.history[self.cursor];
        self.history[self.cursor]=self.state;
        self.cursor=(self.cursor+1)%REACTION_TICKS;
        let bot=self.bot(seen);
        let hp=self.state.fighters.map(|f|f.health);
        self.last_input=bot;
        self.state.step([player,bot]);
        self.state.remaining=ROUND_TICKS;
        if self.state.fighters.map(|f|f.health)!=hp || self.state.hitstop!=0 ||
            self.state.throw_hold.is_some() || self.state.fighters.iter().any(|f|f.stun_left!=0 || f.age!=0) {self.quiet=0;}
        else {self.quiet=self.quiet.saturating_add(1);}
        if self.quiet>=REFILL_TICKS {
            for f in &mut self.state.fighters {
                if f.health<f.profile.data().health { f.health=f.profile.data().health; }
            }
            if self.state.fighters.map(|f|f.health)!=hp {self.refills=self.refills.saturating_add(1);}
            self.quiet=0;
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn idle_and_endless() {
        let mut p=Practice::default();
        for _ in 0..ROUND_TICKS+100 {assert!(p.step(0));}
        assert_eq!(p.state.tick,ROUND_TICKS+100);assert_eq!(p.state.remaining,ROUND_TICKS);assert_eq!(p.last_input,0);
    }
    #[test] fn guard_modes_and_invalid() {
        let mut p=Practice::default();p.set_mode(BotMode::LowGuard);assert!(p.step(0));assert_eq!(p.last_input,GUARD|CROUCH);
        p.set_mode(BotMode::StandGuard);assert!(p.step(0));assert_eq!(p.last_input,GUARD);
        assert!(!p.step(crate::SPECIAL));assert_eq!(p.state.tick,2);
    }
    #[test] fn real_attack_and_refill() {
        let mut p=Practice::default();p.set_mode(BotMode::RepeatAttack);
        for _ in 0..400 {p.step(0);if p.state.fighters[0].health<1000{break;}}
        assert!(p.state.fighters[0].health<1000);
        p.set_mode(BotMode::Idle);for _ in 0..250 {p.step(0);}
        assert_eq!(p.state.fighters[0].health,1000);assert!(p.refills>0);
    }
    #[test] fn ko_preserves_mode_and_style() {
        let mut p=Practice::default();p.set_mode(BotMode::Sparring);p.set_style(Style::Modern);p.state.fighters[1].health=0;
        for _ in 0..KO_TICKS {p.step(0);}
        assert_eq!(p.state.fighters[1].health,1000);assert_eq!(p.mode,BotMode::Sparring);assert_eq!(p.state.styles()[0],Style::Modern);
    }
    #[test] fn same_inputs_same_state() {
        let mut a=Practice::default();let mut b=Practice::default();
        a.set_mode(BotMode::Sparring);b.set_mode(BotMode::Sparring);
        for i in 0..1500 {let input=if i%42==0 {ATTACK}else{RIGHT};a.step(input);b.step(input);assert_eq!(a.state,b.state);}
    }
}
