//! Strict, bounded, facing-relative motion recognition from raw directional/normal attack input.
//! No input macros, event timing, dynamic allocation or host dependence.
use crate::{ATTACK,HEAVY,CROUCH,GUARD,JUMP,LEFT,RIGHT,combat::Move};

/// Inclusive input window in session ticks, including impact stop.
pub const WINDOW:u8=14;
/// Exact back or down-back held for half a second at 60 Hz.
pub const CHARGE_TICKS:u8=30;
#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Stage {#[default] Idle=0,Down=1,DownForward=2,DownBack=3,Forward=4,Back=5}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Command {
    pub stage:Stage,pub left:u8,pub facing:i8,
    pub dp:bool,pub lead_facing:i8,pub charge:u8,pub charge_facing:i8,
}
impl Command {
    pub fn clear(&mut self){*self=Self::default();}
    fn clear_motion(&mut self){
        self.stage=Stage::Idle;self.left=0;self.facing=0;self.dp=false;
    }
    pub fn sync_facing(&mut self,facing:i8) {
        if (self.stage!=Stage::Idle && self.facing!=facing) ||
            (self.lead_facing!=0 && self.lead_facing!=facing) ||
            (self.charge_facing!=0 && self.charge_facing!=facing) {self.clear();}
    }
    pub fn canonical(self)->[u8;7]{
        [self.stage as u8,self.left,self.facing as u8,u8::from(self.dp),
            self.lead_facing as u8,self.charge,self.charge_facing as u8]
    }
    /// QCF+Heavy or F,D,DF+Heavy: forward special.
    /// QCB+Light or charged B/DB,F+Light: back special.
    /// Exact directions and fresh attack edges; ordinary chords retain priority.
    pub fn sample(&mut self,bits:u8,previous:u8,grounded:bool,facing:i8)->Option<Move> {
        self.sync_facing(facing);
        if !grounded || bits&(GUARD|JUMP)!=0 || bits&(LEFT|RIGHT)==LEFT|RIGHT {
            self.clear();return None;
        }
        let raw=bits&(LEFT|RIGHT|CROUCH);
        let forward=if facing==1 {RIGHT}else{LEFT};
        let back=if facing==1 {LEFT}else{RIGHT};
        let buttons=bits&(ATTACK|HEAVY);
        // Charge is independent of the quarter-circle attempt. It saturates,
        // consumes on the very next sample, and never crosses a facing change.
        if self.charge==CHARGE_TICKS && raw==forward && buttons==ATTACK && previous&ATTACK==0 {
            self.clear();return Some(Move::BackSpecial);
        }
        if (raw==back || raw==back|CROUCH) && buttons==0 {
            self.charge=self.charge.saturating_add(1).min(CHARGE_TICKS);
            self.charge_facing=facing;
        } else {
            self.charge=0;self.charge_facing=0;
        }
        let dp_lead=self.lead_facing==facing;
        self.lead_facing=if raw==forward && buttons==0 {facing}else{0};
        if self.left>0 {
            self.left-=1;
            if self.left==0 {self.clear_motion();}
        }
        // A new exact-down edge restarts a motion, never a held down.
        // DP is armed only by a preceding exact forward on the same side.
        if raw==CROUCH && previous&(LEFT|RIGHT|CROUCH)!=CROUCH && buttons==0 {
            self.stage=Stage::Down;self.left=WINDOW;self.facing=facing;self.dp=dp_lead;return None;
        }
        self.stage=match self.stage {
            Stage::Down if raw==CROUCH=>Stage::Down,
            Stage::Down if raw==CROUCH|forward=>Stage::DownForward,
            Stage::Down if raw==CROUCH|back=>{self.dp=false;Stage::DownBack},
            Stage::DownForward if raw==CROUCH|forward=>Stage::DownForward,
            Stage::DownForward if raw==forward=>{self.dp=false;Stage::Forward},
            Stage::DownBack if raw==CROUCH|back=>Stage::DownBack,
            Stage::DownBack if raw==back=>Stage::Back,
            Stage::Forward if raw==forward=>Stage::Forward,
            Stage::Back if raw==back=>Stage::Back,
            _=>{self.clear_motion();return None;}
        };
        if buttons==0 {return None;}
        let result=match (self.stage,buttons) {
            (Stage::DownForward,HEAVY) if self.dp && previous&HEAVY==0=>Some(Move::ForwardSpecial),
            (Stage::Forward,HEAVY) if previous&HEAVY==0=>Some(Move::ForwardSpecial),
            (Stage::Back,ATTACK) if previous&ATTACK==0=>Some(Move::BackSpecial),
            _=>None,
        };
        self.clear();result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,rollback::Session,replay::Replay,combat::{ResultKind,Stun}};
    fn run(seq:&[u8],facing:i8)->(Command,Vec<Option<Move>>){
        let mut c=Command::default();let mut p=0;let mut results=vec![];
        for &bits in seq {results.push(c.sample(bits,p,true,facing));p=bits;}
        (c,results)
    }
    #[test]
    fn exact_commands_both_sides_and_both_buttons() {
        for (facing,f,b) in [(1,RIGHT,LEFT),(-1,LEFT,RIGHT)] {
            for (dir,btn,expected) in [(f,HEAVY,Move::ForwardSpecial),(b,ATTACK,Move::BackSpecial)] {
                let (c,r)=run(&[CROUCH,CROUCH|dir,dir|btn,dir|btn,dir,dir|btn],facing);
                assert_eq!(r,[None,None,Some(expected),None,None,None]);assert_eq!(c,Command::default());
                assert_eq!(run(&[CROUCH,CROUCH|dir,dir,dir|btn],facing).1[3],Some(expected));
            }
        }
    }
    #[test]
    fn shortcuts_wrong_button_opposites_and_chords_never_trigger() {
        for sequence in [
            vec![CROUCH,RIGHT|HEAVY],vec![CROUCH,CROUCH|RIGHT,LEFT|HEAVY],
            vec![CROUCH,CROUCH|RIGHT,RIGHT|ATTACK],vec![CROUCH,CROUCH|LEFT,LEFT|HEAVY],
            vec![CROUCH,CROUCH|RIGHT,RIGHT|LEFT|HEAVY],vec![CROUCH,CROUCH|RIGHT,RIGHT|GUARD|HEAVY],
            vec![CROUCH,CROUCH|RIGHT,RIGHT|ATTACK|HEAVY],vec![CROUCH,CROUCH|RIGHT,RIGHT|JUMP|HEAVY],
            vec![CROUCH,CROUCH|RIGHT,0,RIGHT|HEAVY],vec![CROUCH,CROUCH|RIGHT|HEAVY,RIGHT|HEAVY],
        ] {assert!(run(&sequence,1).1.iter().all(Option::is_none));}
    }
    #[test]
    fn deadline_is_inclusive_and_held_down_does_not_restart() {
        let mut seq=vec![CROUCH;usize::from(WINDOW)-2];seq.extend([CROUCH|RIGHT,RIGHT|HEAVY]);
        assert_eq!(run(&seq,1).1.last(),Some(&Some(Move::ForwardSpecial)));
        seq.insert(0,CROUCH);assert!(run(&seq,1).1.iter().all(Option::is_none));
        let (c,_)=run(&vec![CROUCH;40],1);assert_eq!(c,Command::default());
    }
    #[test]
    fn side_switch_and_air_invalidate_partial_motion() {
        let mut c=Command::default();c.sample(CROUCH,0,true,1);
        c.sample(CROUCH|RIGHT,CROUCH,true,1);
        assert_eq!(c.sample(LEFT|HEAVY,CROUCH|RIGHT,true,-1),None);
        c.sample(CROUCH,LEFT|HEAVY,true,-1);c.sample(CROUCH|LEFT,CROUCH,true,-1);
        assert_eq!(c.sample(LEFT|HEAVY,CROUCH|LEFT,false,-1),None);
        assert_eq!(c,Command::default());
    }
    fn close()->State {let mut s=State::default();s.fighters[0].x=-40;s.fighters[1].x=40;s}
    #[test]
    fn both_command_strikes_have_actual_combat_geometry() {
        for (dir,button,m,hp) in [(RIGHT,HEAVY,Move::ForwardSpecial,895),(LEFT,ATTACK,Move::BackSpecial,910)] {
            let mut s=close();s.step([CROUCH,0]);s.step([CROUCH|dir,0]);s.step([dir|button,0]);
            assert_eq!(s.fighters[0].action,m);assert_eq!(s.fighters[0].command,Command::default());
            let d=s.fighters[0].move_data().unwrap();
            for _ in 1..d.active{s.step([0,0]);}
            assert_eq!(s.fighters[1].health,hp);assert_eq!(s.fighters[0].result,ResultKind::Hit);
        }
    }
    #[test]
    fn ordinary_chords_win_and_wrong_motion_falls_back() {
        let mut s=close();s.step([CROUCH,0]);s.step([CROUCH|RIGHT,0]);s.step([RIGHT|ATTACK|HEAVY,0]);
        assert_eq!(s.fighters[0].action,Move::GroundStrike);
        let mut s=close();s.step([CROUCH,0]);s.step([RIGHT|HEAVY,0]);assert_eq!(s.fighters[0].action,Move::Heavy);
        let mut s=close();s.step([CROUCH,0]);s.step([CROUCH|RIGHT,0]);s.step([RIGHT|GUARD|HEAVY,0]);
        assert_eq!(s.fighters[0].action,Move::Throw);
    }
    #[test]
    fn hitstop_motion_buffers_hit_confirm_but_never_block_confirm() {
        for guard in [0,GUARD] {
            let mut s=close();s.step([ATTACK,guard]);for _ in 1..4{s.step([0,guard]);}
            s.step([CROUCH,guard]);s.step([CROUCH|RIGHT,guard]);s.step([RIGHT|HEAVY,guard]);
            if guard==0 {
                assert_eq!(s.fighters[0].buffered,Move::ForwardSpecial);
                assert!(s.fighters[0].buffer_cancel);
                s.step([0,guard]);assert_eq!(s.fighters[0].action,Move::ForwardSpecial);
            } else {
                assert_eq!(s.fighters[0].action,Move::Light);
                assert!(!s.fighters[0].buffer_cancel);
            }
        }
    }
    #[test]
    fn p2_command_hits_and_special_ids_are_slot_compatible() {
        let mut s=close();s.step([0,CROUCH]);s.step([0,CROUCH|LEFT]);s.step([0,LEFT|HEAVY]);
        assert_eq!(s.fighters[1].action,Move::ForwardSpecial);
        for _ in 1..9{s.step([0,0]);}assert_eq!(s.fighters[0].health,895);
        use crate::moveset::{Moveset,Error,next_id};
        for id in [10,11] {
            assert_eq!(Moveset::from_ids([id,2,4,6,8,10,11]),Err(Error::IncompatibleSlot));
            assert_eq!(next_id(id),Some(id+2));
        }
    }
    #[test]
    fn command_window_ages_in_hitstop_but_completed_buffer_freezes() {
        let mut s=close();s.hitstop=15;
        s.step([CROUCH,0]);
        for _ in 0..13{s.step([CROUCH,0]);}
        assert_eq!(s.fighters[0].command.left,1);
        s.step([CROUCH|RIGHT,0]);assert_eq!(s.fighters[0].command,Command::default());
        s.step([RIGHT|HEAVY,0]);assert_eq!(s.fighters[0].action,Move::Heavy);
        let mut s=close();s.hitstop=6;
        s.step([CROUCH,0]);s.step([CROUCH|RIGHT,0]);s.step([RIGHT|HEAVY,0]);
        assert_eq!(s.fighters[0].buffered,Move::ForwardSpecial);
        for _ in 0..3{s.step([0,0]);}
        assert_eq!(s.fighters[0].buffer_left,crate::combat::BUFFER_TICKS);
        s.step([0,0]);assert_eq!(s.fighters[0].action,Move::ForwardSpecial);
    }
    #[test]
    fn interruption_and_reset_clear_motion() {
        let mut s=close();s.step([CROUCH,0]);assert_eq!(s.fighters[0].command.stage,Stage::Down);
        s.fighters[1].action=Move::Light;s.fighters[1].age=3;
        s.step([CROUCH|RIGHT,0]);assert_eq!(s.fighters[0].stun,Stun::Hit);
        assert_eq!(s.fighters[0].command,Command::default());s.reset();
        assert_eq!(s.fighters[0].command,Command::default());
    }
    #[test]
    fn correction_restores_motion_and_replay_matches() {
        let mut inputs=vec![[RIGHT,LEFT];12];inputs.extend([[CROUCH,0],[CROUCH|RIGHT,0],[RIGHT|HEAVY,0]]);
        inputs.extend([[0,0];25]);
        let mut a=Session::new(State::default(),64);let mut b=Session::new(State::default(),64);
        for (i,p) in inputs.iter().copied().enumerate(){a.advance(if i==13 {[CROUCH,0]}else{p}).unwrap();b.advance(p).unwrap();}
        assert_ne!(a.state(),b.state());a.correct(13,inputs[13]).unwrap();assert_eq!(a.state(),b.state());
        let r=Replay::from_inputs(inputs).unwrap();assert_eq!(r.state_at(r.len()).unwrap(),b.state());
        let down=r.state_at(13).unwrap();assert_eq!(down.fighters[0].command.stage,Stage::Down);
        let mut changed=down;changed.fighters[0].command.clear();assert_ne!(changed.checksum(),down.checksum());
    }
    #[test]
    fn dp_exact_mirrored_and_keeps_quarter_circle() {
        for (facing,f,b) in [(1,RIGHT,LEFT),(-1,LEFT,RIGHT)] {
            for seq in [vec![f,CROUCH,CROUCH|f|HEAVY],vec![f,CROUCH,CROUCH|f,CROUCH|f|HEAVY],
                vec![f,CROUCH,CROUCH|f,f|HEAVY]] {
                assert_eq!(run(&seq,facing).1.last(),Some(&Some(Move::ForwardSpecial)));
            }
            for seq in [vec![b,CROUCH,CROUCH|f|HEAVY],vec![f,0,CROUCH,CROUCH|f|HEAVY],
                vec![f,CROUCH,CROUCH|b|HEAVY],vec![f,CROUCH,CROUCH|f|HEAVY|ATTACK],
                vec![f,CROUCH,CROUCH|f|HEAVY|GUARD]] {
                assert!(run(&seq,facing).1.iter().all(Option::is_none));
            }
        }
        let mut seq=vec![RIGHT];seq.extend(vec![CROUCH;usize::from(WINDOW)-1]);seq.push(CROUCH|RIGHT|HEAVY);
        assert_eq!(run(&seq,1).1.last(),Some(&Some(Move::ForwardSpecial)));
        seq.insert(1,CROUCH);assert!(run(&seq,1).1.iter().all(Option::is_none));
    }
    #[test]
    fn charge_exact_threshold_saturation_and_mirror() {
        for (facing,f,b) in [(1,RIGHT,LEFT),(-1,LEFT,RIGHT)] {
            for duration in [CHARGE_TICKS-1,CHARGE_TICKS,CHARGE_TICKS+1,255] {
                let mut seq=(0..duration).map(|i|if i%2==0{b}else{b|CROUCH}).collect::<Vec<_>>();
                let c=run(&seq,facing).0;
                assert_eq!(c.charge,duration.min(CHARGE_TICKS));
                seq.push(f|ATTACK);
                assert_eq!(run(&seq,facing).1.last(),Some(&if duration>=CHARGE_TICKS{Some(Move::BackSpecial)}else{None}));
                assert_eq!(run(&seq,facing).0.charge,0);
            }
            for invalid in [0,CROUCH,f,b|GUARD,b|JUMP,b|f,b|HEAVY] {
                let mut seq=vec![b;CHARGE_TICKS as usize];seq.extend([invalid,f|ATTACK]);
                assert!(run(&seq,facing).1.iter().all(Option::is_none));
            }
        }
    }
    #[test]
    fn alt_histories_cancel_on_side_change_or_air() {
        let mut c=run(&[RIGHT],1).0;
        c.sync_facing(-1);
        c.sample(CROUCH,RIGHT,true,-1);
        assert!(!c.dp);
        assert_eq!(c.sample(CROUCH|LEFT|HEAVY,CROUCH,true,-1),None);
        let mut c=run(&vec![LEFT;CHARGE_TICKS as usize],1).0;
        c.sync_facing(-1);
        assert_eq!(c.sample(LEFT|ATTACK,LEFT,true,-1),None);
        assert_eq!(c,Command::default());
        let mut c=run(&vec![LEFT;CHARGE_TICKS as usize],1).0;
        assert_eq!(c.sample(RIGHT|ATTACK,LEFT,false,1),None);
        assert_eq!(c,Command::default());
    }
    #[test]
    fn alternate_moves_use_equipped_variant_and_manual_damage() {
        use crate::{moveset::Moveset,controls::Style};
        let variant=Moveset::from_ids([0,2,4,6,8,12,13]).unwrap();
        for style in [Style::Classic,Style::Modern] {
            let mut s=State::with_config([variant;2],[style;2]);
            s.fighters[0].x=-40;s.fighters[1].x=40;
            s.step([RIGHT,0]);s.step([CROUCH,0]);s.step([CROUCH|RIGHT|HEAVY,0]);
            assert_eq!(s.fighters[0].action,Move::ForwardSpecial);
            assert!(!s.fighters[0].action_shortcut);
            for _ in 1..7{s.step([0,0]);}assert_eq!(s.fighters[1].health,918);
            let mut s=State::with_config([variant;2],[style;2]);
            for _ in 0..CHARGE_TICKS{s.step([LEFT|CROUCH,0]);}
            assert_eq!(s.fighters[0].command.charge,CHARGE_TICKS);
            // Isolate hit geometry after charging, not range gained by movement.
            s.fighters[0].x=-40;s.fighters[1].x=40;
            s.step([RIGHT|ATTACK,0]);
            assert_eq!(s.fighters[0].action,Move::BackSpecial);
            assert!(!s.fighters[0].action_shortcut);
            for _ in 1..11{s.step([0,0]);}assert_eq!(s.fighters[1].health,875);
        }
    }
    #[test]
    fn charge_during_hitstop_and_interruption() {
        let mut s=close();s.hitstop=CHARGE_TICKS+2;
        for _ in 0..CHARGE_TICKS{s.step([LEFT,0]);}
        assert_eq!(s.fighters[0].command.charge,CHARGE_TICKS);
        s.step([RIGHT|ATTACK,0]);
        assert_eq!(s.fighters[0].buffered,Move::BackSpecial);
        s.step([0,0]);s.step([0,0]);assert_eq!(s.fighters[0].action,Move::BackSpecial);
        let mut s=close();s.step([LEFT,0]);assert_eq!(s.fighters[0].command.charge,1);
        s.fighters[1].action=Move::Light;s.fighters[1].age=3;
        s.step([LEFT,0]);assert_eq!(s.fighters[0].command,Command::default());
    }
    #[test]
    fn alternate_history_rollback_replay_and_checksum() {
        let mut inputs=vec![[RIGHT,LEFT];12];
        inputs.extend([[CROUCH,0],[CROUCH|RIGHT|HEAVY,0]]);
        inputs.extend([[0,0];40]);
        inputs.extend(vec![[LEFT|CROUCH,0];CHARGE_TICKS as usize]);
        inputs.push([RIGHT|ATTACK,0]);inputs.extend([[0,0];30]);
        let mut a=Session::new(State::default(),128);let mut b=Session::new(State::default(),128);
        for (i,p) in inputs.iter().copied().enumerate(){a.advance(if i==60 {[0,0]}else{p}).unwrap();b.advance(p).unwrap();}
        assert_ne!(a.state(),b.state());a.correct(60,inputs[60]).unwrap();assert_eq!(a.state(),b.state());
        let r=Replay::from_inputs(inputs).unwrap();assert_eq!(r.state_at(r.len()).unwrap(),b.state());
        let charged=r.state_at(84).unwrap();assert_eq!(charged.fighters[0].command.charge,CHARGE_TICKS);
        let mut changed=charged;changed.fighters[0].command.charge-=1;assert_ne!(charged.checksum(),changed.checksum());
        let dp=r.state_at(13).unwrap();assert!(dp.fighters[0].command.dp);
        let mut changed=dp;changed.fighters[0].command.dp=false;assert_ne!(dp.checksum(),changed.checksum());
    }

}
