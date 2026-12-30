//! Experimental per-fighter input style and execution provenance.
use crate::{ATTACK,HEAVY,GUARD,JUMP,CROUCH,LEFT,RIGHT,SPECIAL,combat::Move};

#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Style {#[default] Classic=0,Modern=1}
impl Style {
    pub fn from_id(id:u8)->Option<Self>{match id {0=>Some(Self::Classic),1=>Some(Self::Modern),_=>None}}
    pub fn mask(self)->u8 {if self==Self::Modern {u8::MAX}else{u8::MAX^SPECIAL}}
    pub fn accepts(self,bits:u8)->bool {bits&!self.mask()==0}
}
/// Provisional tradeoff applies to shortcut execution, not the player style.
pub const SHORTCUT_DAMAGE_PERCENT:u16=80;
pub fn damage(base:u16,shortcut:bool)->u16{
    if shortcut {(u32::from(base)*u32::from(SHORTCUT_DAMAGE_PERCENT)/100) as u16}else{base}
}
/// Dedicated fresh Special; neutral or forward selects Arc drive, back
/// selects Return kick. Conflicting controls cannot trigger the shortcut.
/// No auto-combos, reaction logic, or injected direction/button sequences.
pub fn shortcut(bits:u8,previous:u8,grounded:bool,facing:i8)->Option<Move>{
    if !grounded || bits&SPECIAL==0 || previous&SPECIAL!=0 ||
        bits&(ATTACK|HEAVY|GUARD|JUMP|CROUCH)!=0 || bits&(LEFT|RIGHT)==LEFT|RIGHT {return None;}
    let back=if facing==1 {LEFT}else{RIGHT};
    Some(if bits&back!=0 {Move::BackSpecial}else{Move::ForwardSpecial})
}
pub fn decode_pair(bytes:&[u8])->Option<[Style;2]>{
    if bytes.len()!=2 {return None;}
    Some([Style::from_id(bytes[0])?,Style::from_id(bytes[1])?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,moveset::Moveset,rollback::Session,replay::Replay,training::Lab,combat::ResultKind};
    fn modern()->State {
        let mut s=State::with_config([Moveset::default();2],[Style::Modern,Style::Classic]);
        s.fighters[0].x=-30;s.fighters[1].x=30;s
    }
    fn finish_hit(s:&mut State) {
        let d=s.fighters[0].move_data().unwrap();
        for _ in 1..d.active {s.step([0,0]);}
    }
    #[test]
    fn shortcut_mirror_fresh_edge_and_conflicts() {
        for (facing,forward,back) in [(1,RIGHT,LEFT),(-1,LEFT,RIGHT)] {
            assert_eq!(shortcut(SPECIAL,0,true,facing),Some(Move::ForwardSpecial));
            assert_eq!(shortcut(SPECIAL|forward,0,true,facing),Some(Move::ForwardSpecial));
            assert_eq!(shortcut(SPECIAL|back,0,true,facing),Some(Move::BackSpecial));
            assert_eq!(shortcut(SPECIAL|back,SPECIAL,true,facing),None);
            assert_eq!(shortcut(SPECIAL,0,false,facing),None);
            for b in [ATTACK,HEAVY,GUARD,JUMP,CROUCH,LEFT|RIGHT] {
                assert_eq!(shortcut(SPECIAL|b,0,true,facing),None);
            }
        }
        assert!(!Style::Classic.accepts(SPECIAL));assert!(Style::Modern.accepts(255));
        assert_eq!(decode_pair(&[1,0]),Some([Style::Modern,Style::Classic]));
        for invalid in [&[2,0][..],&[1][..],&[1,0,1][..]] {assert_eq!(decode_pair(invalid),None);}
    }
    #[test]
    fn actual_damage_depends_on_execution_not_style() {
        for (dir,btn,move_id,full,reduced) in [(RIGHT,HEAVY,Move::ForwardSpecial,105,84),(LEFT,ATTACK,Move::BackSpecial,90,72)] {
            let mut short=modern();short.step([dir|SPECIAL,0]);
            assert_eq!(short.fighters[0].action,move_id);assert!(short.fighters[0].action_shortcut);
            finish_hit(&mut short);assert_eq!(short.fighters[1].health,1000-reduced);
            assert_eq!(short.fighters[1].combo_damage,reduced);
            for style in [Style::Modern,Style::Classic] {
                let mut manual=modern();manual.fighters[0].style=style;
                manual.step([CROUCH,0]);manual.step([CROUCH|dir,0]);manual.step([dir|btn,0]);
                assert_eq!(manual.fighters[0].action,move_id);assert!(!manual.fighters[0].action_shortcut);
                finish_hit(&mut manual);assert_eq!(manual.fighters[1].health,1000-full);
            }
        }
    }
    #[test]
    fn classic_core_defensively_ignores_special_ordinary_chords_survive() {
        let mut s=State::default();let mut t=s;s.step([SPECIAL,0]);t.step([0,0]);assert_eq!(s,t);
        let mut s=modern();s.step([SPECIAL|ATTACK|HEAVY,0]);assert_eq!(s.fighters[0].action,Move::GroundStrike);
        assert!(!s.fighters[0].action_shortcut);
        let mut s=modern();s.step([SPECIAL|GUARD|HEAVY,0]);assert_eq!(s.fighters[0].action,Move::Throw);
        let mut s=modern();s.step([SPECIAL|LEFT|RIGHT,0]);assert_eq!(s.fighters[0].action,Move::None);
    }
    #[test]
    fn buffered_shortcut_keeps_penalty_through_confirm_and_scaling() {
        let mut s=modern();s.step([ATTACK,0]);for _ in 1..4{s.step([0,0]);}
        assert_eq!(s.fighters[1].health,920);
        s.step([SPECIAL,0]);assert_eq!(s.fighters[0].buffered,Move::ForwardSpecial);assert!(s.fighters[0].buffer_shortcut);
        while s.hitstop>0{s.step([0,0]);}
        s.step([0,0]);assert!(s.fighters[0].action_shortcut);assert!(!s.fighters[0].buffer_shortcut);
        finish_hit(&mut s);assert_eq!(s.fighters[1].combo_hits,2);
        // 84 shortcut base, then 85% second-hit scaling = 71.
        assert_eq!(s.fighters[1].health,849);assert_eq!(s.fighters[1].combo_damage,151);
    }
    #[test]
    fn manual_replacement_clears_buffer_provenance_and_held_special_no_repeat() {
        let mut s=modern();s.hitstop=5;s.step([SPECIAL,0]);assert!(s.fighters[0].buffer_shortcut);
        s.step([ATTACK,0]);assert_eq!(s.fighters[0].buffered,Move::Light);assert!(!s.fighters[0].buffer_shortcut);
        while s.hitstop>0{s.step([0,0]);}
        s.step([0,0]);assert_eq!(s.fighters[0].action,Move::Light);assert!(!s.fighters[0].action_shortcut);
        let mut s=modern();for _ in 0..50{s.step([SPECIAL,0]);}
        assert_eq!(s.fighters[1].health,916);assert_eq!(s.fighters[0].action,Move::None);
        assert!(!s.fighters[0].action_shortcut);
    }
    #[test]
    fn blocked_light_does_not_cancel_to_shortcut() {
        let mut s=modern();s.step([ATTACK,GUARD]);for _ in 1..4{s.step([0,GUARD]);}
        assert_eq!(s.fighters[0].result,ResultKind::Blocked);
        s.step([SPECIAL,GUARD]);while s.hitstop>0{s.step([0,GUARD]);}
        s.step([0,GUARD]);assert_eq!(s.fighters[0].action,Move::Light);
        assert!(!s.fighters[0].action_shortcut);assert_eq!(s.fighters[1].health,1000);
    }
    #[test]
    fn replay_and_rollback_preserve_styles_and_provenance() {
        let pair=[Moveset::default();2];let styles=[Style::Modern,Style::Classic];
        let initial=State::with_config(pair,styles);
        let mut inputs=vec![[RIGHT,LEFT];12];inputs.push([SPECIAL,0]);inputs.extend([[0,0];20]);
        let mut a=Session::new(initial,64);let mut b=Session::new(initial,64);
        for (i,p) in inputs.iter().copied().enumerate(){a.advance(if i==12 {[0,0]}else{p}).unwrap();b.advance(p).unwrap();}
        assert_eq!(a.state().fighters[1].health,1000);assert_eq!(b.state().fighters[1].health,916);
        a.correct(12,inputs[12]).unwrap();assert_eq!(a.state(),b.state());
        let replay=Replay::with_config(inputs.clone(),pair,styles).unwrap();let decoded=Replay::decode(&replay.encode()).unwrap();
        assert_eq!(decoded.styles(),styles);assert_eq!(decoded.state_at(decoded.len()).unwrap(),b.state());
        let mut changed=decoded.state_at(13).unwrap();assert!(changed.fighters[0].action_shortcut);
        changed.fighters[0].action_shortcut=false;assert_ne!(changed.checksum(),decoded.state_at(13).unwrap().checksum());
        assert_eq!(Replay::with_movesets(inputs,pair),Err(crate::replay::Error::Input));
        let mut invalid=replay.encode();invalid[28+crate::moveset::SLOT_COUNT*2]=2;assert_eq!(Replay::decode(&invalid),Err(crate::replay::Error::Style));
        invalid[28+crate::moveset::SLOT_COUNT*2]=0;assert_eq!(Replay::decode(&invalid),Err(crate::replay::Error::Input));
    }
    #[test]
    fn delayed_modern_p2_inputs_converge_with_mirrored_shortcut() {
        let initial=State::with_config([Moveset::default();2],[Style::Classic,Style::Modern]);
        let mut lab=crate::peer::LatencyLab::new(initial);let mut truth=initial;
        for i in 0..120 {
            let input=if i<12 {[RIGHT,LEFT]}else if i==12 {[0,RIGHT|SPECIAL]}else{[0,0]};
            lab.step(input[0],input[1]).unwrap();truth.step(input);
        }
        lab.flush().unwrap();assert_eq!(lab.peer().state(),truth);
        assert_eq!(truth.fighters[0].health,928);assert!(lab.peer().corrections()>0);
        assert_eq!(lab.peer().pending(),0);
    }
    #[test]
    fn lab_style_lock_reset_takeover_and_dummy_validation() {
        let pair=[Moveset::default();2];let styles=[Style::Classic,Style::Modern];let mut l=Lab::with_config(pair,styles);
        l.toggle_dummy_record().unwrap();l.step([0,SPECIAL]).unwrap();l.toggle_dummy_record().unwrap();
        assert!(l.configure_match(pair,[Style::Classic;2]).is_err());l.reset();assert_eq!(l.state().styles(),styles);
        l.configure_match(pair,[Style::Classic;2]).unwrap();assert!(l.toggle_dummy_loop().is_err());
        l.configure_match(pair,styles).unwrap();l.toggle_dummy_loop().unwrap();l.step([0,0]).unwrap();
        l.toggle_dummy_loop().unwrap();for _ in 0..15{l.step([0,0]).unwrap();}
        let bytes=l.export().unwrap().encode();let mut fresh=Lab::default();fresh.load_bytes(&bytes).unwrap();
        assert_eq!(fresh.state().styles(),styles);fresh.seek(1).unwrap();fresh.takeover(0).unwrap();
        fresh.step([0,0]).unwrap();assert_eq!(fresh.export().unwrap().styles(),styles);
    }
}
