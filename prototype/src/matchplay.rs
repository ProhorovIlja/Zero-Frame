//! Local match scoring, layered above the existing deterministic single-round core.
//! Round results use remaining health as a fraction of each fighter's maximum.
use crate::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Outcome { Live=0, P1=1, P2=2, Draw=3 }

pub fn outcome(state: &State) -> Outcome {
    let [a,b]=state.fighters;
    match (a.health,b.health) {
        (0,0)=>Outcome::Draw,
        (0,_)=>Outcome::P2,
        (_,0)=>Outcome::P1,
        _ if state.remaining>0=>Outcome::Live,
        _=>{
            let left=u32::from(a.health)*u32::from(b.profile.data().health);
            let right=u32::from(b.health)*u32::from(a.profile.data().health);
            match left.cmp(&right) {
                std::cmp::Ordering::Greater=>Outcome::P1,
                std::cmp::Ordering::Less=>Outcome::P2,
                std::cmp::Ordering::Equal=>Outcome::Draw,
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct MatchSet {
    best_of:u8, wins:[u8;2], draws:u32, round:u32, result:Outcome,
}
impl MatchSet {
    pub fn new(best_of:u8)->Option<Self> {
        if !matches!(best_of,3|5) {return None;}
        Some(Self {best_of,wins:[0;2],draws:0,round:1,result:Outcome::Live})
    }
    pub fn reset(&mut self) {*self=Self::new(self.best_of).unwrap();}
    pub fn winner(&self)->Outcome {
        let target=self.best_of/2+1;
        if self.wins[0]>=target {Outcome::P1}
        else if self.wins[1]>=target {Outcome::P2}
        else {Outcome::Live}
    }
    /// Score exactly one terminal result per round. Draws do not award wins.
    pub fn observe(&mut self,state:&State) {
        if self.result!=Outcome::Live || self.winner()!=Outcome::Live {return;}
        self.result=outcome(state);
        match self.result {
            Outcome::P1=>self.wins[0]+=1,
            Outcome::P2=>self.wins[1]+=1,
            Outcome::Draw=>self.draws=self.draws.saturating_add(1),
            Outcome::Live=>{},
        }
    }
    pub fn can_advance(&self)->bool {self.result!=Outcome::Live && self.winner()==Outcome::Live && self.round<u32::MAX}
    pub fn advance(&mut self)->bool {
        if !self.can_advance() {return false;}
        self.round+=1;
        self.result=Outcome::Live;
        true
    }
    /// Fixed presentation ABI: enabled, best-of, round, P1/P2 wins, draws,
    /// round outcome, match winner, next-round availability.
    pub fn status(&self)->[i64;9] {
        [1,i64::from(self.best_of),i64::from(self.round),i64::from(self.wins[0]),i64::from(self.wins[1]),i64::from(self.draws),self.result as i64,self.winner() as i64,i64::from(self.can_advance())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{moveset::Moveset,controls::Style,profiles::Profile};
    fn terminal(winner:Outcome)->State {
        let mut s=State::default();
        match winner {
            Outcome::P1=>s.fighters[1].health=0,
            Outcome::P2=>s.fighters[0].health=0,
            Outcome::Draw=>s.remaining=0,
            Outcome::Live=>{},
        }
        s
    }
    #[test] fn outcomes_ko_double_ko_and_live() {
        for expected in [Outcome::Live,Outcome::P1,Outcome::P2,Outcome::Draw] {
            assert_eq!(outcome(&terminal(expected)),expected);
        }
        let mut s=terminal(Outcome::P1); s.fighters[0].health=0;
        assert_eq!(outcome(&s),Outcome::Draw);
        s.remaining=0; assert_eq!(outcome(&s),Outcome::Draw);
    }
    #[test] fn timeout_compares_exact_fraction_not_absolute_hp() {
        let mut s=State::with_profiles([Moveset::default();2],[Style::Classic;2],[Profile::Agile,Profile::Power]);
        s.remaining=0;
        assert_eq!(outcome(&s),Outcome::Draw);
        s.fighters[0].health=450; s.fighters[1].health=550;
        assert_eq!(outcome(&s),Outcome::Draw);
        s.fighters[1].health=549; assert_eq!(outcome(&s),Outcome::P1);
        s.fighters[1].health=551; assert_eq!(outcome(&s),Outcome::P2);
        s.fighters.swap(0,1); assert_eq!(outcome(&s),Outcome::P1);
        s.fighters[0].health=0; assert_eq!(outcome(&s),Outcome::P2);
    }
    #[test] fn best_three_draws_and_idempotent_score() {
        assert!(MatchSet::new(1).is_none()); assert!(MatchSet::new(4).is_none());
        let mut m=MatchSet::new(3).unwrap();
        assert!(!m.advance());
        m.observe(&terminal(Outcome::Live)); assert!(!m.advance());
        m.observe(&terminal(Outcome::Draw)); m.observe(&terminal(Outcome::P1));
        assert_eq!(m.status(),[1,3,1,0,0,1,3,0,1]); assert!(m.advance());
        m.observe(&terminal(Outcome::P1)); m.observe(&terminal(Outcome::P1));
        assert_eq!(m.status(),[1,3,2,1,0,1,1,0,1]); assert!(m.advance());
        m.observe(&terminal(Outcome::P2)); assert!(m.advance());
        m.observe(&terminal(Outcome::P1));
        assert_eq!(m.status(),[1,3,4,2,1,1,1,1,0]); assert!(!m.advance());
        m.observe(&terminal(Outcome::P2)); assert_eq!(m.winner(),Outcome::P1);
        m.reset(); assert_eq!(m.status(),[1,3,1,0,0,0,0,0,0]);
    }
    #[test] fn best_five_first_to_three() {
        let mut m=MatchSet::new(5).unwrap();
        for r in [Outcome::P2,Outcome::P1,Outcome::P2,Outcome::P1] {
            m.observe(&terminal(r)); assert!(m.advance());
        }
        m.observe(&terminal(Outcome::P2));
        assert_eq!(m.status(),[1,5,5,2,3,0,2,2,0]);
        assert!(!m.advance());
    }
}
