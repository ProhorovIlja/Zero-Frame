//! Experimental bounded reliable input exchange, independent of socket I/O.
//! Intended for private loopback tests, not authenticated Internet play.
use crate::{peer::{Peer, Error as PeerError}, wire::{Packet, MAX_INPUTS}, State};
use std::collections::{BTreeMap, VecDeque};

const WINDOW: usize = MAX_INPUTS;
const CONTROL_MAGIC: &[u8;4] = b"ZFCT";
const CONTROL_SIZE: usize = 64;
const CHECK_STRIDE: u64 = 8;
const MAX_CHECK_BACKLOG: u64 = 64;
pub const MAX_LEAD: u64 = 8;
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
// Bump on incompatible combat rules, serialization or session protocol changes.
const RULES_REVISION: u16 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Configuration, Format, Context, Rules, AckAhead, Future, Conflict, Simulation, Desync, Checkpoint, Timeout }

pub struct Endpoint {
    peer: Peer,
    session: u64,
    player: u8,
    initial_checksum: u64,
    ready: bool,
    acked: u64,
    offered: u64,
    outgoing: VecDeque<u8>,
    future: BTreeMap<u64,u8>,
    remote_frame: u64,
    collected: u64,
    verified: u64,
    remote_verified: u64,
    checks: BTreeMap<u64,u64>,
    pending_check: Option<(u64,u64)>,
    failed: Option<Error>,
    lead_stalls: u64,
}

impl Endpoint {
    pub fn new(state: State, session: u64, player: u8) -> Result<Self,Error> {
        if session == 0 || player > 1 { return Err(Error::Configuration); }
        Ok(Self {
            peer:Peer::new(state,usize::from(player),WINDOW).map_err(|_| Error::Configuration)?,
            session,player,initial_checksum:state.checksum(),ready:false,acked:0,offered:0,
            outgoing:VecDeque::new(),future:BTreeMap::new(),
            remote_frame:0,collected:0,verified:0,remote_verified:0,
            checks:BTreeMap::new(),pending_check:None,failed:None,lead_stalls:0,
        })
    }
    pub fn peer(&self) -> &Peer { &self.peer }
    pub fn ready(&self) -> bool { self.ready }
    pub fn player(&self) -> u8 { self.player }
    pub fn acked_before(&self) -> u64 { self.acked }
    pub fn unacked(&self) -> usize { self.outgoing.len() }
    pub fn remote_frame(&self) -> u64 { self.remote_frame }
    pub fn verified_before(&self) -> u64 { self.verified }
    pub fn remote_verified_before(&self) -> u64 { self.remote_verified }
    pub fn failed(&self) -> Option<Error> { self.failed }
    pub fn lead_stalls(&self) -> u64 { self.lead_stalls }

    fn fail(&mut self, error:Error) -> Error {
        self.failed=Some(error); error
    }
    fn refresh_checks(&mut self) -> Result<(),Error> {
        while let Some(next)=self.collected.checked_add(CHECK_STRIDE) {
            if next>self.peer.confirmed_before() { break; }
            let state=self.peer.confirmed_state_at(next).ok_or(Error::Simulation)?;
            self.checks.insert(next,state.checksum());
            self.collected=next;
        }
        if let Some((frame,hash))=self.pending_check {
            if let Some(&ours)=self.checks.get(&frame) {
                if ours!=hash { return Err(self.fail(Error::Desync)); }
                self.verified=frame;
                self.pending_check=None;
            }
        }
        let retire=self.verified.min(self.remote_verified);
        self.checks.retain(|&frame,_| frame>retire);
        Ok(())
    }

    /// False = wait for handshake/ack/prediction capacity; caller retries that frame.
    pub fn advance(&mut self, local: u8) -> Result<bool,Error> {
        if let Some(e)=self.failed { return Err(e); }
        if !self.peer.state().styles()[usize::from(self.player)].accepts(local) { return Err(Error::Format); }
        if !self.ready || self.outgoing.len() == WINDOW { return Ok(false); }
        let f=self.peer.frame();
        if f.saturating_sub(self.remote_frame)>=MAX_LEAD {
            self.lead_stalls=self.lead_stalls.saturating_add(1);
            return Ok(false);
        }
        if f.saturating_sub(self.verified.min(self.remote_verified))>=MAX_CHECK_BACKLOG { return Ok(false); }
        match self.peer.advance(local,self.future.get(&f).copied()) {
            Ok(()) => { self.future.remove(&f); self.outgoing.push_back(local); self.refresh_checks()?; Ok(true) }
            Err(PeerError::WindowFull) => Ok(false),
            Err(_) => Err(Error::Simulation),
        }
    }

    /// Send this even while stalled or with no inputs. It is also a handshake
    /// and lets a peer acknowledge a final packet without advancing its match.
    pub fn control(&self) -> [u8;CONTROL_SIZE] {
        let mut b=[0;CONTROL_SIZE];
        b[..4].copy_from_slice(CONTROL_MAGIC);
        b[4]=2; b[5]=self.player;
        b[6..8].copy_from_slice(&RULES_REVISION.to_le_bytes());
        b[8..16].copy_from_slice(&self.session.to_le_bytes());
        b[16..24].copy_from_slice(&self.initial_checksum.to_le_bytes());
        b[24..32].copy_from_slice(&self.peer.confirmed_before().to_le_bytes());
        b[32..40].copy_from_slice(&self.peer.frame().to_le_bytes());
        // Stop-and-wait checksum exchange, independent of input ACKs.
        if let Some(next)=self.remote_verified.checked_add(CHECK_STRIDE) {
            if let Some(&hash)=self.checks.get(&next) {
                b[40..48].copy_from_slice(&next.to_le_bytes());
                b[48..56].copy_from_slice(&hash.to_le_bytes());
            }
        }
        b[56..64].copy_from_slice(&self.verified.to_le_bytes());
        b
    }

    /// Re-send the entire unacknowledged input window, never evicting an
    /// unacknowledged local frame. Offered is an upper bound for remote ACKs.
    pub fn inputs(&mut self) -> Option<Vec<u8>> {
        if self.failed.is_some() || !self.ready || self.outgoing.is_empty() { return None; }
        let p=Packet { session:self.session,sender:self.player,first_frame:self.acked,
            confirmed_before:self.peer.confirmed_before(),inputs:self.outgoing.iter().copied().collect() };
        let b=p.encode().expect("bounded, validated outgoing inputs");
        self.offered=self.peer.frame();
        Some(b)
    }

    fn validate_ack(&self, ack: u64) -> Result<(),Error> {
        if ack > self.offered { Err(Error::AckAhead) } else { Ok(()) }
    }
    fn apply_ack(&mut self, ack: u64) {
        if ack > self.acked {
            let count=(ack-self.acked) as usize;
            self.outgoing.drain(..count);
            self.acked=ack;
        }
    }

    pub fn receive(&mut self, bytes: &[u8]) -> Result<(),Error> {
        if let Some(e)=self.failed { return Err(e); }
        if bytes.starts_with(CONTROL_MAGIC) {
            if bytes.len()!=CONTROL_SIZE || bytes[4]!=2 { return Err(Error::Format); }
            if bytes[5]!=1-self.player || u64::from_le_bytes(bytes[8..16].try_into().unwrap())!=self.session {
                return Err(Error::Context);
            }
            if u16::from_le_bytes(bytes[6..8].try_into().unwrap())!=RULES_REVISION ||
                u64::from_le_bytes(bytes[16..24].try_into().unwrap())!=self.initial_checksum {
                return Err(Error::Rules);
            }
            let ack=u64::from_le_bytes(bytes[24..32].try_into().unwrap());
            self.validate_ack(ack)?;
            let remote_frame=u64::from_le_bytes(bytes[32..40].try_into().unwrap());
            let check=u64::from_le_bytes(bytes[40..48].try_into().unwrap());
            let hash=u64::from_le_bytes(bytes[48..56].try_into().unwrap());
            let verified=u64::from_le_bytes(bytes[56..64].try_into().unwrap());
            if ack>remote_frame || remote_frame.saturating_sub(self.peer.frame())>WINDOW as u64 ||
                check>ack || verified>ack || check%CHECK_STRIDE!=0 || verified%CHECK_STRIDE!=0 ||
                (check==0 && hash!=0) || verified>self.collected ||
                verified>self.remote_verified.saturating_add(CHECK_STRIDE) ||
                check>self.verified.saturating_add(CHECK_STRIDE) {
                return Err(Error::Checkpoint);
            }
            if check>self.verified {
                if self.pending_check.is_some_and(|p| p!=(check,hash)) {
                    return Err(self.fail(Error::Desync));
                }
                if self.checks.get(&check).is_some_and(|&ours| ours!=hash) {
                    return Err(self.fail(Error::Desync));
                }
                self.pending_check=Some((check,hash));
            }
            self.apply_ack(ack);
            self.remote_frame=self.remote_frame.max(remote_frame);
            self.remote_verified=self.remote_verified.max(verified);
            self.ready=true;
            return self.refresh_checks();
        }
        let packet=Packet::decode(bytes,self.session,1-self.player).map_err(|_| Error::Format)?;
        if !self.ready { return Err(Error::Context); }
        if packet.inputs.iter().any(|&b|!self.peer.state().styles()[usize::from(1-self.player)].accepts(b)){return Err(Error::Format);}
        self.validate_ack(packet.confirmed_before)?;
        let frame=self.peer.frame();
        // Preflight ALL frames before committing any input or ACK. Expired
        // frames were confirmed before eviction; ignore them (no rewrite).
        for (i,&input) in packet.inputs.iter().enumerate() {
            let f=packet.first_frame+i as u64;
            if f>=frame {
                if f-frame>=WINDOW as u64 { return Err(Error::Future); }
                if self.future.get(&f).is_some_and(|&old| old!=input) { return Err(Error::Conflict); }
            } else {
                match self.peer.validate_remote(f,input) {
                    Ok(()) | Err(PeerError::Expired) => {},
                    Err(PeerError::Conflict) => return Err(Error::Conflict),
                    Err(_) => return Err(Error::Simulation),
                }
            }
        }
        for (i,input) in packet.inputs.into_iter().enumerate() {
            let f=packet.first_frame+i as u64;
            if f>=frame { self.future.insert(f,input); }
            else {
                match self.peer.receive(f,input) {
                    Ok(()) | Err(PeerError::Expired) => {},
                    Err(_) => return Err(Error::Simulation),
                }
            }
        }
        self.apply_ack(packet.confirmed_before);
        self.refresh_checks()
    }
}

/// Connected, non-blocking IPv4 loopback adapter. All I/O is driven by the
/// caller; no threads, background jobs or Internet-facing listener.
pub struct LoopbackLink {
    socket: std::net::UdpSocket,
    endpoint: Endpoint,
    rejected: u64,
    last_valid: std::time::Instant,
    timed_out: bool,
}

impl LoopbackLink {
    pub fn bind(local_port:u16, remote_port:u16, session:u64, player:u8) -> std::io::Result<Self> {
        Self::bind_with_movesets(local_port,remote_port,session,player,[crate::moveset::Moveset::default();2])
    }
    pub fn bind_with_movesets(local_port:u16,remote_port:u16,session:u64,player:u8,pair:[crate::moveset::Moveset;2])->std::io::Result<Self> {
        Self::bind_with_config(local_port,remote_port,session,player,pair,[crate::controls::Style::Classic;2])
    }
    pub fn bind_with_config(local_port:u16,remote_port:u16,session:u64,player:u8,pair:[crate::moveset::Moveset;2],styles:[crate::controls::Style;2])->std::io::Result<Self> {
        Self::bind_with_profiles(local_port,remote_port,session,player,pair,styles,[crate::profiles::Profile::Balanced;2])
    }
    pub fn bind_with_profiles(local_port:u16,remote_port:u16,session:u64,player:u8,pair:[crate::moveset::Moveset;2],styles:[crate::controls::Style;2],profiles:[crate::profiles::Profile;2])->std::io::Result<Self> {
        Self::bind_with_appearance(local_port,remote_port,session,player,pair,styles,profiles,crate::appearance::DEFAULT_PAIR)
    }
    pub fn bind_with_appearance(local_port:u16,remote_port:u16,session:u64,player:u8,pair:[crate::moveset::Moveset;2],styles:[crate::controls::Style;2],profiles:[crate::profiles::Profile;2],appearance:[crate::appearance::Appearance;2])->std::io::Result<Self> {
        use std::{io::{Error,ErrorKind},net::{Ipv4Addr,UdpSocket}};
        if remote_port==0 || local_port==remote_port {
            return Err(Error::new(ErrorKind::InvalidInput,"invalid ports"));
        }
        let endpoint=Endpoint::new(State::with_appearance(pair,styles,profiles,appearance),session,player).map_err(|_| Error::new(ErrorKind::InvalidInput,"invalid session/player"))?;
        let socket=UdpSocket::bind((Ipv4Addr::LOCALHOST,local_port))?;
        socket.connect((Ipv4Addr::LOCALHOST,remote_port))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket,endpoint,rejected:0,last_valid:std::time::Instant::now(),timed_out:false })
    }
    pub fn endpoint(&self) -> &Endpoint { &self.endpoint }
    pub fn rejected(&self) -> u64 { self.rejected }
    pub fn failure(&self) -> Option<Error> { if self.timed_out { Some(Error::Timeout) } else { self.endpoint.failed() } }
    fn check_timeout(&mut self, now:std::time::Instant) -> std::io::Result<()> {
        if now.saturating_duration_since(self.last_valid)>=TIMEOUT { self.timed_out=true; }
        if self.timed_out { Err(std::io::Error::new(std::io::ErrorKind::TimedOut,"loopback peer timeout")) } else { Ok(()) }
    }
    pub fn poll(&mut self) -> std::io::Result<()> {
        use std::io::ErrorKind;
        if self.timed_out { return self.check_timeout(std::time::Instant::now()); }
        if self.endpoint.failed().is_some() { return Err(std::io::Error::new(ErrorKind::InvalidData,"terminal desync")); }
        // Large enough to reject an oversized UDP datagram without truncation.
        let mut buf=[0u8;65536];
        // Cap work per game tick, even with unexpected/malformed traffic.
        for _ in 0..64 {
            match self.socket.recv(&mut buf) {
                Ok(n) => match self.endpoint.receive(&buf[..n]) {
                    Ok(()) => self.last_valid=std::time::Instant::now(),
                    Err(Error::Desync) => return Err(std::io::Error::new(ErrorKind::InvalidData,"confirmed state desync")),
                    Err(_) => self.rejected=self.rejected.saturating_add(1),
                },
                Err(e) if matches!(e.kind(),ErrorKind::WouldBlock | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset) => break,
                Err(e) => return Err(e),
            }
        }
        self.check_timeout(std::time::Instant::now())?;
        self.send(&self.endpoint.control())?;
        if let Some(inputs)=self.endpoint.inputs() { self.send(&inputs)?; }
        Ok(())
    }
    fn send(&self, bytes:&[u8]) -> std::io::Result<()> {
        use std::io::{Error,ErrorKind};
        match self.socket.send(bytes) {
            Ok(n) if n==bytes.len() => Ok(()),
            Ok(_) => Err(Error::new(ErrorKind::WriteZero,"partial UDP send")),
            Err(e) if matches!(e.kind(),ErrorKind::WouldBlock | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset) => Ok(()),
            Err(e) => Err(e),
        }
    }
    pub fn advance(&mut self, local:u8) -> Result<bool,Error> { if self.timed_out { Err(Error::Timeout) } else { self.endpoint.advance(local) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ATTACK,GUARD,LEFT,RIGHT,HEAVY,CROUCH,JUMP};
    fn pair()->(Endpoint,Endpoint) {
        (Endpoint::new(State::default(),123,0).unwrap(),Endpoint::new(State::default(),123,1).unwrap())
    }
    fn handshake(a:&mut Endpoint,b:&mut Endpoint) {
        a.receive(&b.control()).unwrap(); b.receive(&a.control()).unwrap();
    }
    #[test]
    fn styles_bind_handshake_and_reject_invalid_future_special_atomically() {
        use crate::{controls::Style,moveset::Moveset,SPECIAL};
        let configured=State::with_config([Moveset::default();2],[Style::Modern,Style::Classic]);
        let mut a=Endpoint::new(configured,123,0).unwrap();
        let wrong=Endpoint::new(State::default(),123,1).unwrap();
        assert_eq!(a.receive(&wrong.control()),Err(Error::Rules));
        assert!(!a.ready());
        let mut b=Endpoint::new(configured,123,1).unwrap();
        a.receive(&b.control()).unwrap();b.receive(&a.control()).unwrap();
        let invalid=Packet{session:123,sender:1,first_frame:0,confirmed_before:0,inputs:vec![0,SPECIAL]}.encode().unwrap();
        assert_eq!(a.receive(&invalid),Err(Error::Format));
        assert!(a.future.is_empty());
        assert_eq!(b.advance(SPECIAL),Err(Error::Format));
        assert_eq!(a.advance(SPECIAL),Ok(true));
        assert_eq!(a.peer.state().fighters[0].action,crate::combat::Move::ForwardSpecial);
    }
    #[test]
    fn handshake_and_ack_validation() {
        let (mut a,mut b)=pair();
        assert_eq!(a.advance(0),Ok(false));
        let mut wrong=b.control(); wrong[6]^=1;
        assert_eq!(a.receive(&wrong),Err(Error::Rules));
        assert!(!a.ready());
        handshake(&mut a,&mut b);
        a.advance(0).unwrap();
        let mut bad=b.control(); bad[24]=1;
        assert_eq!(a.receive(&bad),Err(Error::AckAhead));
        a.inputs().unwrap();
        bad[24]=2;
        assert_eq!(a.receive(&bad),Err(Error::AckAhead));
        assert_eq!(a.unacked(),1);
    }
    #[test]
    fn bounded_windows_and_atomic_conflict_rejection() {
        let (mut a,mut b)=pair(); handshake(&mut a,&mut b);
        let old=b.control();
        a.remote_frame=WINDOW as u64; // isolate send window from pacing
        for _ in 0..WINDOW { assert_eq!(a.advance(RIGHT),Ok(true)); }
        assert_eq!(a.advance(RIGHT),Ok(false));
        let bytes=a.inputs().unwrap(); b.receive(&bytes).unwrap();
        assert_eq!(b.future.len(),WINDOW);
        let invalid=Packet { session:123,sender:0,first_frame:31,confirmed_before:0,inputs:vec![LEFT,0] }.encode().unwrap();
        assert_eq!(b.receive(&invalid),Err(Error::Conflict));
        assert_eq!(b.future.len(),WINDOW);
        let too_far=Packet { session:123,sender:0,first_frame:32,confirmed_before:0,inputs:vec![0] }.encode().unwrap();
        assert_eq!(b.receive(&too_far),Err(Error::Future));
        b.remote_frame=WINDOW as u64;
        for _ in 0..WINDOW { assert_eq!(b.advance(LEFT),Ok(true)); }
        a.receive(&b.inputs().unwrap()).unwrap();
        a.receive(&b.control()).unwrap();
        assert_eq!(a.unacked(),0);
        assert_eq!(a.peer.state(),b.peer.state());
        assert_eq!(a.advance(0),Ok(true));
        // Reordered old ACK must never rewind the cumulative boundary.
        a.receive(&old).unwrap(); assert_eq!(a.acked_before(),32);
    }
    #[test]
    fn lossy_reordered_duplicate_exchange_converges_and_drains() {
        let (mut a,mut b)=pair();
        let mut trace=State::default();
        for f in 0..900u64 {
            trace.step([input(0,f),input(1,f)]);
            if f==15 { assert_eq!(trace.hitstop,3); }
            if f==16 { assert_eq!(trace.fighters[0].buffered,crate::combat::Move::Heavy); }
            if f==25 { assert_eq!(trace.fighters[1].health,801); }
            if f==52 { assert_eq!(trace.fighters[0].motion.dash,crate::movement::Dash::Back); }
            if f==65 { assert_eq!(trace.fighters[0].motion.dash,crate::movement::Dash::Air); }
            if f==117 {assert_eq!(trace.fighters[1].health,711);assert_eq!(trace.fighters[1].stun,crate::combat::Stun::Knockdown);}
            if f==136 {assert_eq!(trace.fighters[1].health,666);assert!(trace.fighters[1].ground_hit);}
            if f==139 {assert_eq!(trace.fighters[1].rise_dir,1);}
            if f==168 {assert_eq!(trace.fighters[1].health,467);assert!(trace.fighters[1].escape_ready());}
            if f==169 {assert!(trace.fighters[1].escape_queued);}
            if f==177 {assert_eq!(trace.fighters[1].result,crate::combat::ResultKind::EscapeSuccess);assert!(!trace.fighters[1].escape_available);}
        }
        let mut queue=Vec::<(u64,u8,Vec<u8>)>::new();
        let mut seq=0u64; let mut dropped=0; let mut duplicates=0;
        for tick in 0..4000u64 {
            for (p,sender) in [(&mut a,0),(&mut b,1)] {
                if p.peer.frame()<900 { let f=p.peer.frame(); p.advance(input(sender,f)).unwrap(); }
                let mut packets=vec![p.control().to_vec()];
                if let Some(x)=p.inputs(){ packets.push(x); }
                for bytes in packets {
                    seq+=1;
                    if seq%5==0 || (tick>=100 && tick<145) { dropped+=1; continue; }
                    let due=tick+seq%8;
                    if seq%11==0 { queue.push((due+3,sender,bytes.clone())); duplicates+=1; }
                    queue.push((due,sender,bytes));
                }
            }
            // Reverse-order due delivery to exercise reordered traffic.
            let mut i=queue.len();
            while i>0 {
                i-=1; if queue[i].0<=tick {
                    let (_,sender,bytes)=queue.remove(i);
                    let dest=if sender==0 { &mut b } else { &mut a };
                    match dest.receive(&bytes) {
                        Ok(()) | Err(Error::Context) | Err(Error::Future) => {},
                        e=>panic!("unexpected delivery error: {e:?}"),
                    }
                }
            }
            if a.peer.confirmed_before()==900 && b.peer.confirmed_before()==900 && a.unacked()==0 && b.unacked()==0 && a.verified>=896 && b.verified>=896 && a.remote_verified>=896 && b.remote_verified>=896 {
                assert_eq!(a.peer.state(),trace); assert_eq!(b.peer.state(),trace);
                assert!(dropped>0 && duplicates>0);
                println!("RELIABLE_SIM=PASS frames=900 ticks={tick} dropped={dropped} duplicates={duplicates} verified={} lead_stalls={}",a.verified,a.lead_stalls+b.lead_stalls);
                return;
            }
        }
        panic!("delivery never converged");
    }
    #[test]
    fn pacing_stalls_and_resumes_without_losing_inputs() {
        let (mut a,mut b)=pair(); handshake(&mut a,&mut b);
        for _ in 0..MAX_LEAD { assert_eq!(a.advance(RIGHT),Ok(true)); }
        let before=a.peer.state();
        assert_eq!(a.advance(ATTACK),Ok(false));
        assert_eq!(a.peer.state(),before);
        assert_eq!(a.lead_stalls(),1);
        // Keep polling while stalled; the slower peer can catch up.
        b.receive(&a.inputs().unwrap()).unwrap();
        b.advance(LEFT).unwrap();
        a.receive(&b.control()).unwrap();
        assert_eq!(a.advance(ATTACK),Ok(true));
        assert_eq!(a.peer.frame(),MAX_LEAD+1);
    }
    #[test]
    fn confirmed_checkpoint_mismatch_is_terminal() {
        let (mut a,mut b)=pair(); handshake(&mut a,&mut b);
        for _ in 0..CHECK_STRIDE {
            a.advance(RIGHT).unwrap(); b.advance(LEFT).unwrap();
        }
        assert_eq!(a.collected,0); // predicted inputs aren't checksum evidence
        assert_eq!(a.peer.confirmed_state_at(CHECK_STRIDE),None);
        let ad=a.inputs().unwrap(); let bd=b.inputs().unwrap();
        a.receive(&bd).unwrap(); b.receive(&ad).unwrap();
        assert_eq!(a.collected,CHECK_STRIDE);
        assert_eq!(a.peer.state(),b.peer.state());
        let mut corrupt=b.control();
        assert_eq!(u64::from_le_bytes(corrupt[40..48].try_into().unwrap()),CHECK_STRIDE);
        corrupt[48]^=1;
        let before=a.peer.state();
        assert_eq!(a.receive(&corrupt),Err(Error::Desync));
        assert_eq!(a.failed(),Some(Error::Desync));
        assert_eq!(a.advance(0),Err(Error::Desync));
        assert_eq!(a.receive(&b.control()),Err(Error::Desync));
        assert_eq!(a.peer.state(),before);
    }
    #[test]
    fn pending_checkpoint_waits_for_confirmed_state() {
        let (mut a,mut b)=pair(); handshake(&mut a,&mut b);
        for _ in 0..CHECK_STRIDE { a.advance(RIGHT).unwrap(); b.advance(LEFT).unwrap(); }
        let ad=a.inputs().unwrap(); let bd=b.inputs().unwrap();
        b.receive(&ad).unwrap();
        a.receive(&b.control()).unwrap();
        assert_eq!(a.verified,0);
        assert!(a.pending_check.is_some());
        a.receive(&bd).unwrap();
        assert_eq!(a.verified,CHECK_STRIDE);
        b.receive(&a.control()).unwrap();
        assert_eq!(b.verified,CHECK_STRIDE);
        a.receive(&b.control()).unwrap();
        assert_eq!(a.remote_verified,CHECK_STRIDE);
        assert!(a.checks.is_empty());
    }
    #[test]
    fn timeout_is_sticky_and_stops_simulation() {
        let remote=std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut link=LoopbackLink::bind(0,remote.local_addr().unwrap().port(),44,0).unwrap();
        let start=link.last_valid;
        assert!(link.check_timeout(start+TIMEOUT-std::time::Duration::from_millis(1)).is_ok());
        assert_eq!(link.check_timeout(start+TIMEOUT).unwrap_err().kind(),std::io::ErrorKind::TimedOut);
        assert_eq!(link.failure(),Some(Error::Timeout));
        assert_eq!(link.advance(0),Err(Error::Timeout));
        assert!(link.check_timeout(start).is_err());
    }
    fn input(player:u8,f:u64)->u8 {
        if f<12 {return if player==0 {RIGHT}else{LEFT};}
        if f<50 {return if player==0 && f==12 {ATTACK}else if player==0 && f==16 {HEAVY}else{0};}
        if f<85 {return if player!=0 {0}else{match f {50|52=>LEFT,62=>JUMP,63|65=>RIGHT,_=>0}};}
        if f<110 {return if player==0 {RIGHT}else{LEFT};}
        if f<146 {return match (player,f) {(0,110)=>CROUCH|HEAVY,(0,133)=>ATTACK|HEAVY,(1,139)=>RIGHT|JUMP,_=>0};}
        if f<155 {return if player==0 {RIGHT}else{LEFT};}
        if f<185 {return match (player,f) {(0,155)=>ATTACK,(0,159)=>HEAVY,(1,169)=>GUARD|JUMP,_=>0};}
        if player==0 { if f%41==0 { GUARD|HEAVY } else if f%19==0 { ATTACK|CROUCH } else { RIGHT } }
        else { if f%29==0 { GUARD|JUMP } else if f%37==0 { GUARD|ATTACK } else if f%7==0 { GUARD|CROUCH } else { LEFT } }
    }
}
