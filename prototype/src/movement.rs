//! Original fixed-step planar mobility. All values are provisional.
use crate::{LEFT,RIGHT,GUARD,CROUCH,profiles::Profile};

pub const TAP_WINDOW:u8=9;
pub const WALK_SPEED:i32=8;
pub const AIR_SPEED:i32=8;
pub const AIR_ACCEL:i32=2;
pub const AIR_DRAG:i32=1;
pub const FORWARD_TICKS:u8=7;
pub const BACK_TICKS:u8=8;
pub const AIR_TICKS:u8=6;

#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Dash { #[default] None=0, Forward=1, Back=2, Air=3 }
impl Dash {
    pub fn speed(self)->i32 { match self {Self::None=>0,Self::Forward=>14,Self::Back=>12,Self::Air=>16} }
    fn duration(self)->u8 { match self {Self::None=>0,Self::Forward=>FORWARD_TICKS,Self::Back=>BACK_TICKS,Self::Air=>AIR_TICKS} }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Motion {
    pub vx:i32,
    pub dash:Dash,
    pub dash_dir:i8,
    pub dash_left:u8,
    pub tap_dir:i8,
    pub tap_left:u8,
    pub air_used:bool,
}
pub fn direction(bits:u8)->i8 { i8::from(bits&RIGHT!=0)-i8::from(bits&LEFT!=0) }
fn approach(value:i32,target:i32,step:i32)->i32 {
    if value<target {(value+step).min(target)}else{(value-step).max(target)}
}
impl Motion {
    pub fn clear_tap(&mut self) {self.tap_dir=0;self.tap_left=0;}
    pub fn clear_dash(&mut self) {self.dash=Dash::None;self.dash_dir=0;self.dash_left=0;}
    pub fn interrupt(&mut self) {self.clear_tap();self.clear_dash();self.vx=0;}
    pub fn landed(&mut self) {self.interrupt();self.air_used=false;}
    pub fn age_tap(&mut self) {
        self.tap_left=self.tap_left.saturating_sub(1);
        if self.tap_left==0 {self.clear_tap();}
    }
    /// Only neutral actionable, non-guarding ticks call this. A raw neutral
    /// direction tick is required between presses; SOCD clears the candidate.
    pub fn try_dash(&mut self,bits:u8,previous:u8,grounded:bool,facing:i8)->bool {
        let mask=bits&(LEFT|RIGHT);
        let dir=direction(bits);
        if bits&(GUARD|CROUCH)!=0 || mask==LEFT|RIGHT {self.clear_tap();return false;}
        if dir==0 {return false;}
        if self.tap_dir!=0 && self.tap_dir!=dir {self.clear_tap();}
        if previous&(LEFT|RIGHT)!=0 {return false;}
        if self.tap_left>0 && self.tap_dir==dir && (grounded || !self.air_used) {
            self.dash=if !grounded {Dash::Air}else if dir==facing {Dash::Forward}else{Dash::Back};
            self.dash_dir=dir;self.dash_left=self.dash.duration();
            if !grounded {self.air_used=true;}
            self.clear_tap();
            return true;
        }
        self.tap_dir=dir;self.tap_left=TAP_WINDOW+1;false
    }
    pub fn steer(&mut self,bits:u8,grounded:bool,profile:Profile) {
        let data=profile.data();
        let dir=if bits&(GUARD|CROUCH)!=0 {0}else{direction(bits)};
        if grounded {self.vx=i32::from(dir)*data.walk;}
        else {
            // Inertia continues through aerial moves, but player steering is
            // only sampled while actionable.
            self.vx=approach(self.vx.clamp(-data.air,data.air),i32::from(dir)*data.air,if dir==0 {AIR_DRAG}else{AIR_ACCEL});
        }
    }
    pub fn dash_tick(&mut self,profile:Profile) {
        let data=profile.data();
        let speed=match self.dash {Dash::None=>0,Dash::Forward=>data.forward_dash,Dash::Back=>data.back_dash,Dash::Air=>data.air_dash};
        self.vx=i32::from(self.dash_dir)*speed;
        self.dash_left-=1;
        if self.dash_left==0 {self.clear_dash();}
    }
    pub fn canonical(&self)->[u8;10] {
        let v=self.vx.to_le_bytes();
        [v[0],v[1],v[2],v[3],self.dash as u8,self.dash_dir as u8,self.dash_left,
            self.tap_dir as u8,self.tap_left,u8::from(self.air_used)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State,ATTACK,HEAVY,JUMP,GUARD,combat::{Move,Stun},rollback::Session,replay::Replay};
    fn step(s:&mut State,input:u8) {s.step([input,0]);}
    fn space()->State {
        let mut s=State::default();s.fighters[0].x=-400;s.fighters[1].x=400;s
    }
    fn double(s:&mut State,bits:u8) {
        step(s,bits);step(s,0);step(s,bits);
    }
    #[test]
    fn exact_ground_dash_distance_and_duration() {
        for (dir,kind,ticks) in [(RIGHT,Dash::Forward,FORWARD_TICKS),(LEFT,Dash::Back,BACK_TICKS)] {
            let mut s=space();let start=s.fighters[0].x;
            double(&mut s,dir);
            let f=s.fighters[0];
            assert_eq!(f.motion.dash,kind);assert_eq!(f.motion.dash_left,ticks-1);
            assert_eq!(f.x,start+i32::from(direction(dir))*(WALK_SPEED+kind.speed()));
            for _ in 1..ticks {step(&mut s,0);}
            let f=s.fighters[0];
            assert_eq!(f.x,start+i32::from(direction(dir))*(WALK_SPEED+kind.speed()*i32::from(ticks)));
            assert_eq!(f.motion.dash,Dash::None);
            step(&mut s,0);assert_eq!(s.fighters[0].x,f.x);
        }
    }
    #[test]
    fn nine_tick_window_and_no_held_repeat() {
        let mut s=space();step(&mut s,RIGHT);
        for _ in 1..TAP_WINDOW {step(&mut s,0);}
        step(&mut s,RIGHT);assert_eq!(s.fighters[0].motion.dash,Dash::Forward);
        let mut s=space();step(&mut s,RIGHT);
        for _ in 0..TAP_WINDOW {step(&mut s,0);}
        step(&mut s,RIGHT);assert_eq!(s.fighters[0].motion.dash,Dash::None);
        for _ in 0..12 {step(&mut s,RIGHT);assert_eq!(s.fighters[0].motion.dash,Dash::None);}
    }
    #[test]
    fn opposite_socd_and_guard_invalidate_candidate() {
        for middle in [LEFT,LEFT|RIGHT,GUARD] {
            let mut s=space();step(&mut s,RIGHT);step(&mut s,middle);step(&mut s,0);step(&mut s,RIGHT);
            assert_eq!(s.fighters[0].motion.dash,Dash::None);
        }
        let mut s=space();step(&mut s,RIGHT);step(&mut s,0);
        step(&mut s,RIGHT|ATTACK);
        assert_eq!(s.fighters[0].action,Move::Light);assert_eq!(s.fighters[0].motion.dash,Dash::None);
        let mut s=space();step(&mut s,RIGHT);step(&mut s,0);
        step(&mut s,RIGHT|JUMP);
        assert!(s.fighters[0].y>0);assert_eq!(s.fighters[0].motion.dash,Dash::None);
    }
    #[test]
    fn facing_changes_relative_kind_but_not_world_direction() {
        let mut s=space();s.fighters[0].x=400;s.fighters[1].x=-400;s.fighters[0].facing=-1;
        double(&mut s,LEFT);
        assert_eq!(s.fighters[0].motion.dash,Dash::Forward);
        assert_eq!(s.fighters[0].motion.dash_dir,-1);
        let x=s.fighters[0].x;s.fighters[0].facing=1;step(&mut s,RIGHT);
        assert_eq!(s.fighters[0].x,x-14);
    }
    #[test]
    fn ground_dash_does_not_pass_pushbox_or_wall() {
        let mut s=State::default();s.fighters[0].x=-35;s.fighters[1].x=35;
        double(&mut s,RIGHT);
        for _ in 1..FORWARD_TICKS {step(&mut s,RIGHT);assert_eq!(s.fighters[1].x-s.fighters[0].x,48);}
        assert!(s.fighters[1].x>35); // existing symmetric pushbox separation

        s.fighters[0].x=-990;
        step(&mut s,0);double(&mut s,LEFT);
        for _ in 1..BACK_TICKS {step(&mut s,0);}
        assert_eq!(s.fighters[0].x,-1000);
        assert_eq!(s.fighters[0].motion.vx,0);
    }
    #[test]
    fn simultaneous_dashes_stay_ordered_and_bounded_at_wall() {
        let mut s=State::default();s.fighters[0].x=940;s.fighters[1].x=1000;
        s.step([RIGHT,LEFT]);s.step([0,0]);s.step([RIGHT,LEFT]);
        assert_eq!(s.fighters[0].motion.dash,Dash::Forward);
        assert_eq!(s.fighters[1].motion.dash,Dash::Forward);
        for _ in 0..FORWARD_TICKS {
            assert!(s.fighters[0].x>=-1000&&s.fighters[1].x<=1000);
            assert!(s.fighters[1].x-s.fighters[0].x>=48);
            s.step([0,0]);
        }
    }
    #[test]
    fn dash_is_committed_and_late_strike_can_buffer() {
        let mut s=space();double(&mut s,RIGHT);
        step(&mut s,ATTACK);assert_eq!(s.fighters[0].action,Move::None);
        for _ in 0..FORWARD_TICKS-2 {step(&mut s,0);}
        step(&mut s,0);assert_eq!(s.fighters[0].action,Move::None); // early input expires
        double(&mut s,RIGHT);
        for _ in 0..FORWARD_TICKS-3 {step(&mut s,0);}
        step(&mut s,HEAVY);step(&mut s,0);
        assert_eq!(s.fighters[0].action,Move::None);
        step(&mut s,0);assert_eq!(s.fighters[0].action,Move::Heavy);
    }
    #[test]
    fn dash_is_vulnerable_even_to_guard_on_final_tick() {
        let mut s=State::default();s.fighters[0].x=-40;s.fighters[1].x=40;
        s.fighters[0].motion.dash=Dash::Forward;
        s.fighters[0].motion.dash_dir=1;s.fighters[0].motion.dash_left=1;
        s.fighters[1].action=Move::Light;s.fighters[1].age=3;
        step(&mut s,GUARD);
        assert_eq!(s.fighters[0].health,920);assert_eq!(s.fighters[0].stun,Stun::Hit);
        assert_eq!(s.fighters[0].motion,Motion::default());
    }
    #[test]
    fn air_steering_accelerates_and_reverses_with_inertia() {
        let mut s=space();step(&mut s,JUMP);
        for v in [2,4,6,8,8] {step(&mut s,RIGHT);assert_eq!(s.fighters[0].motion.vx,v);}
        step(&mut s,0);assert_eq!(s.fighters[0].motion.vx,7);
        step(&mut s,LEFT);assert_eq!(s.fighters[0].motion.vx,5);
        // Current velocity persists through an air light, then landing resets.
        step(&mut s,LEFT|ATTACK);assert_eq!(s.fighters[0].motion.vx,3);
        step(&mut s,RIGHT);assert_eq!(s.fighters[0].motion.vx,3);
        for _ in 0..40 {step(&mut s,0);}
        assert_eq!(s.fighters[0].y,0);assert_eq!(s.fighters[0].motion,Motion::default());
    }
    #[test]
    fn single_air_dash_recharges_only_on_landing() {
        let mut s=space();step(&mut s,JUMP);double(&mut s,RIGHT);
        assert_eq!(s.fighters[0].motion.dash,Dash::Air);
        assert_eq!(s.fighters[0].motion.dash_left,AIR_TICKS-1);
        assert!(s.fighters[0].motion.air_used);
        let y=s.fighters[0].y;
        for _ in 1..AIR_TICKS {step(&mut s,0);}
        assert!(s.fighters[0].y>y); // gravity never paused
        double(&mut s,LEFT);
        assert_eq!(s.fighters[0].motion.dash,Dash::None);assert!(s.fighters[0].motion.air_used);
        for _ in 0..40 {step(&mut s,0);}
        assert!(!s.fighters[0].motion.air_used);
        step(&mut s,JUMP);double(&mut s,LEFT);
        assert_eq!(s.fighters[0].motion.dash,Dash::Air);
    }
    #[test]
    fn hit_interrupt_does_not_recharge_air_dash_and_stop_freezes_motion() {
        let mut s=space();step(&mut s,JUMP);double(&mut s,RIGHT);
        s.hitstop=2;let f=s.fighters[0];
        step(&mut s,LEFT);step(&mut s,0);
        assert_eq!(s.fighters[0].motion,f.motion);assert_eq!((s.fighters[0].x,s.fighters[0].y),(f.x,f.y));
        s.fighters[1].x=s.fighters[0].x+40;s.fighters[1].y=s.fighters[0].y;
        s.fighters[1].vy=s.fighters[0].vy;s.fighters[1].action=Move::Light;s.fighters[1].age=3;
        step(&mut s,0);
        assert_eq!(s.fighters[0].health,920);assert_eq!(s.fighters[0].motion.dash,Dash::None);
        assert!(s.fighters[0].motion.air_used);assert_eq!(s.fighters[0].motion.vx,0);
    }
    #[test]
    fn rollback_corrects_dash_and_replay_seek_preserves_tap_state() {
        let mut trace=vec![[RIGHT,0],[0,0],[RIGHT,0]];
        trace.extend([[0,0];15]);
        let replay=Replay::from_inputs(trace.clone()).unwrap();
        let decoded=Replay::decode(&replay.encode()).unwrap();
        assert_eq!(decoded.state_at(2).unwrap().fighters[0].motion.tap_dir,1);
        assert_eq!(decoded.state_at(3).unwrap().fighters[0].motion.dash,Dash::Forward);
        let mut predicted=Session::new(State::default(),32);
        for (i,&input) in trace.iter().enumerate(){predicted.advance(if i==2 {[0,0]}else{input}).unwrap();}
        assert_ne!(predicted.state().checksum(),decoded.final_checksum());
        predicted.correct(2,[RIGHT,0]).unwrap();
        assert_eq!(predicted.state().checksum(),decoded.final_checksum());
    }
}
