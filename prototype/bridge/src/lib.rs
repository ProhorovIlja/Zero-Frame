//! Godot presentation boundary. Rust owns authoritative combat state.
use godot::prelude::*;
use zero_frame_core::{State, peer::LatencyLab, rollback::Session, transport::{LoopbackLink,Error as NetError}};

enum Mode { Local(Session), Simulated(LatencyLab), Direct(LoopbackLink) }
impl Mode {
    fn new(simulated: bool) -> Self {
        if simulated { Self::Simulated(LatencyLab::new(State::default())) }
        else { Self::Local(Session::new(State::default(),32)) }
    }
    fn state(&self) -> State {
        match self { Self::Local(s) => s.state(), Self::Simulated(l) => l.peer().state(), Self::Direct(l) => l.endpoint().peer().state() }
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct CombatBridge {
    base: Base<RefCounted>,
    mode: Mode,
}

#[godot_api]
impl IRefCounted for CombatBridge {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base, mode: Mode::new(false) }
    }
}

#[godot_api]
impl CombatBridge {
    #[func]
    fn step(&mut self, p1: i64, p2: i64) -> bool {
        if !(0..=31).contains(&p1) || !(0..=31).contains(&p2) { return false; }
        match &mut self.mode {
            Mode::Local(s) => s.advance([p1 as u8,p2 as u8]).is_ok(),
            Mode::Simulated(l) => l.step(p1 as u8,p2 as u8).is_ok(),
            Mode::Direct(l) => {
                if l.poll().is_err() { return false; }
                let input=if l.endpoint().player()==0 { p1 } else { p2 };
                // A full prediction/send window or handshake waits without advancing.
                l.advance(input as u8).is_ok()
            }
        }
    }

    #[func]
    fn reset(&mut self) {
        if !matches!(self.mode,Mode::Direct(_)) { self.mode = Mode::new(matches!(self.mode,Mode::Simulated(_))); }
    }

    // Changing the lab mode always starts a new match.
    #[func]
    fn set_latency_lab(&mut self, enabled: bool) {
        if !matches!(self.mode,Mode::Direct(_)) { self.mode = Mode::new(enabled); }
    }

    // Private loopback only. No listener on LAN or public IP addresses.
    #[func]
    fn start_loopback(&mut self, local_port:i64, remote_port:i64, session:i64, player:i64) -> bool {
        if matches!(self.mode,Mode::Direct(_)) || !(1..=65535).contains(&local_port) ||
            !(1..=65535).contains(&remote_port) || session<=0 || !(0..=1).contains(&player) { return false; }
        match LoopbackLink::bind(local_port as u16,remote_port as u16,session as u64,player as u8) {
            Ok(l) => { self.mode=Mode::Direct(l); true }
            Err(_) => false,
        }
    }

    // Allows polling the link without advancing match state.
    #[func]
    fn net_poll(&mut self) -> bool {
        match &mut self.mode { Mode::Direct(l) => l.poll().is_ok(), _ => false }
    }

    // Ready, fighter, input ACK, unacked, rejected, verified, peer verified, peer frame, pacing stalls, failure.
    #[func]
    fn net_stats(&self) -> PackedInt64Array {
        match &self.mode {
            Mode::Direct(l) => {
                let e=l.endpoint();
                let failure=match l.failure() { None=>0, Some(NetError::Timeout)=>1, Some(NetError::Desync)=>2, Some(_)=>3 };
                PackedInt64Array::from([i64::from(e.ready()),e.player() as i64,e.acked_before() as i64,e.unacked() as i64,l.rejected() as i64,
                    e.verified_before() as i64,e.remote_verified_before() as i64,e.remote_frame() as i64,e.lead_stalls() as i64,failure].as_slice())
            }
            _ => PackedInt64Array::new(),
        }
    }

    // Test only: drain the modeled link without advancing the simulation.
    #[func]
    fn flush_latency_lab(&mut self) -> bool {
        match &mut self.mode {
            Mode::Local(_) => true,
            Mode::Simulated(l) => l.flush().is_ok(),
            Mode::Direct(_) => false,
        }
    }

    // Mode, frame, confirmed-before boundary, corrections, replayed frames, pending.
    #[func]
    fn rollback_stats(&self) -> PackedInt64Array {
        let values = match &self.mode {
            Mode::Local(s) => [0,s.frame() as i64,s.frame() as i64,0,0,0],
            Mode::Simulated(l) => {
                let p=l.peer();
                [1,p.frame() as i64,p.confirmed_before() as i64,p.corrections() as i64,p.replayed() as i64,p.pending() as i64]
            }
            Mode::Direct(l) => {
                let p=l.endpoint().peer();
                [2,p.frame() as i64,p.confirmed_before() as i64,p.corrections() as i64,p.replayed() as i64,p.pending() as i64]
            }
        };
        PackedInt64Array::from(values.as_slice())
    }

    #[func]
    fn checksum(&self) -> GString { format!("{:016x}",self.mode.state().checksum()).as_str().into() }

    // Fixed field order: tick, remaining, then each fighter's x/y/hp/attack age/facing.
    #[func]
    fn snapshot(&self) -> PackedInt32Array {
        let state = self.mode.state();
        let mut values = vec![state.tick as i32, state.remaining as i32];
        for f in state.fighters {
            values.extend([f.x, f.y, i32::from(f.health), i32::from(f.age), i32::from(f.facing)]);
        }
        PackedInt32Array::from(values.as_slice())
    }
}

struct ZeroFrameExtension;
#[gdextension]
unsafe impl ExtensionLibrary for ZeroFrameExtension {}
