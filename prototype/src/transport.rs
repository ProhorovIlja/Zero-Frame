//! Experimental bounded reliable input exchange, independent of socket I/O.
//! Intended for private loopback tests, not authenticated Internet play.
use crate::{peer::{Peer, Error as PeerError}, wire::{Packet, MAX_INPUTS}, State};
use std::collections::{BTreeMap, VecDeque};

const WINDOW: usize = MAX_INPUTS;
const CONTROL_MAGIC: &[u8;4] = b"ZFCT";
const CONTROL_SIZE: usize = 32;
// Bump on incompatible combat rules, serialization or session protocol changes.
const RULES_REVISION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Configuration, Format, Context, Rules, AckAhead, Future, Conflict, Simulation }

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
}

impl Endpoint {
    pub fn new(state: State, session: u64, player: u8) -> Result<Self,Error> {
        if session == 0 || player > 1 { return Err(Error::Configuration); }
        Ok(Self {
            peer:Peer::new(state,usize::from(player),WINDOW).map_err(|_| Error::Configuration)?,
            session,player,initial_checksum:state.checksum(),ready:false,acked:0,offered:0,
            outgoing:VecDeque::new(),future:BTreeMap::new(),
        })
    }
    pub fn peer(&self) -> &Peer { &self.peer }
    pub fn ready(&self) -> bool { self.ready }
    pub fn player(&self) -> u8 { self.player }
    pub fn acked_before(&self) -> u64 { self.acked }
    pub fn unacked(&self) -> usize { self.outgoing.len() }

    /// False = wait for handshake/ack/prediction capacity; caller retries that frame.
    pub fn advance(&mut self, local: u8) -> Result<bool,Error> {
        if local > 31 { return Err(Error::Format); }
        if !self.ready || self.outgoing.len() == WINDOW { return Ok(false); }
        let f=self.peer.frame();
        match self.peer.advance(local,self.future.get(&f).copied()) {
            Ok(()) => { self.future.remove(&f); self.outgoing.push_back(local); Ok(true) }
            Err(PeerError::WindowFull) => Ok(false),
            Err(_) => Err(Error::Simulation),
        }
    }

    /// Send this even while stalled or with no inputs. It is also a handshake
    /// and lets a peer acknowledge a final packet without advancing its match.
    pub fn control(&self) -> [u8;CONTROL_SIZE] {
        let mut b=[0;CONTROL_SIZE];
        b[..4].copy_from_slice(CONTROL_MAGIC);
        b[4]=1; b[5]=self.player;
        b[6..8].copy_from_slice(&RULES_REVISION.to_le_bytes());
        b[8..16].copy_from_slice(&self.session.to_le_bytes());
        b[16..24].copy_from_slice(&self.initial_checksum.to_le_bytes());
        b[24..32].copy_from_slice(&self.peer.confirmed_before().to_le_bytes());
        b
    }

    /// Re-send the entire unacknowledged input window, never evicting an
    /// unacknowledged local frame. Offered is an upper bound for remote ACKs.
    pub fn inputs(&mut self) -> Option<Vec<u8>> {
        if !self.ready || self.outgoing.is_empty() { return None; }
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
        if bytes.starts_with(CONTROL_MAGIC) {
            if bytes.len()!=CONTROL_SIZE || bytes[4]!=1 { return Err(Error::Format); }
            if bytes[5]!=1-self.player || u64::from_le_bytes(bytes[8..16].try_into().unwrap())!=self.session {
                return Err(Error::Context);
            }
            if u16::from_le_bytes(bytes[6..8].try_into().unwrap())!=RULES_REVISION ||
                u64::from_le_bytes(bytes[16..24].try_into().unwrap())!=self.initial_checksum {
                return Err(Error::Rules);
            }
            let ack=u64::from_le_bytes(bytes[24..32].try_into().unwrap());
            self.validate_ack(ack)?;
            self.apply_ack(ack);
            self.ready=true;
            return Ok(());
        }
        let packet=Packet::decode(bytes,self.session,1-self.player).map_err(|_| Error::Format)?;
        if !self.ready { return Err(Error::Context); }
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
        Ok(())
    }
}

/// Connected, non-blocking IPv4 loopback adapter. All I/O is driven by the
/// caller; no threads, background jobs or Internet-facing listener.
pub struct LoopbackLink {
    socket: std::net::UdpSocket,
    endpoint: Endpoint,
    rejected: u64,
}

impl LoopbackLink {
    pub fn bind(local_port:u16, remote_port:u16, session:u64, player:u8) -> std::io::Result<Self> {
        use std::{io::{Error,ErrorKind},net::{Ipv4Addr,UdpSocket}};
        if remote_port==0 || local_port==remote_port {
            return Err(Error::new(ErrorKind::InvalidInput,"invalid ports"));
        }
        let endpoint=Endpoint::new(State::default(),session,player).map_err(|_| Error::new(ErrorKind::InvalidInput,"invalid session/player"))?;
        let socket=UdpSocket::bind((Ipv4Addr::LOCALHOST,local_port))?;
        socket.connect((Ipv4Addr::LOCALHOST,remote_port))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket,endpoint,rejected:0 })
    }
    pub fn endpoint(&self) -> &Endpoint { &self.endpoint }
    pub fn rejected(&self) -> u64 { self.rejected }
    pub fn poll(&mut self) -> std::io::Result<()> {
        use std::io::ErrorKind;
        // Large enough to reject an oversized UDP datagram without truncation.
        let mut buf=[0u8;65536];
        // Cap work per game tick, even with unexpected/malformed traffic.
        for _ in 0..64 {
            match self.socket.recv(&mut buf) {
                Ok(n) => if self.endpoint.receive(&buf[..n]).is_err() { self.rejected=self.rejected.saturating_add(1); },
                Err(e) if matches!(e.kind(),ErrorKind::WouldBlock | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset) => break,
                Err(e) => return Err(e),
            }
        }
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
    pub fn advance(&mut self, local:u8) -> Result<bool,Error> { self.endpoint.advance(local) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ATTACK,GUARD,LEFT,RIGHT};
    fn pair()->(Endpoint,Endpoint) {
        (Endpoint::new(State::default(),123,0).unwrap(),Endpoint::new(State::default(),123,1).unwrap())
    }
    fn handshake(a:&mut Endpoint,b:&mut Endpoint) {
        a.receive(&b.control()).unwrap(); b.receive(&a.control()).unwrap();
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
        for _ in 0..WINDOW { assert_eq!(a.advance(RIGHT),Ok(true)); }
        assert_eq!(a.advance(RIGHT),Ok(false));
        let bytes=a.inputs().unwrap(); b.receive(&bytes).unwrap();
        assert_eq!(b.future.len(),WINDOW);
        let invalid=Packet { session:123,sender:0,first_frame:31,confirmed_before:0,inputs:vec![LEFT,0] }.encode().unwrap();
        assert_eq!(b.receive(&invalid),Err(Error::Conflict));
        assert_eq!(b.future.len(),WINDOW);
        let too_far=Packet { session:123,sender:0,first_frame:32,confirmed_before:0,inputs:vec![0] }.encode().unwrap();
        assert_eq!(b.receive(&too_far),Err(Error::Future));
        for _ in 0..WINDOW { b.advance(LEFT).unwrap(); }
        a.receive(&b.inputs().unwrap()).unwrap();
        a.receive(&b.control()).unwrap();
        assert_eq!(a.unacked(),0);
        assert_eq!(a.peer.state(),b.peer.state());
        assert_eq!(a.advance(0),Ok(true));
        // Reordered old ACK must never rewind the cumulative boundary.
        let mut old=b.control(); old[24..32].copy_from_slice(&0u64.to_le_bytes());
        a.receive(&old).unwrap(); assert_eq!(a.acked_before(),32);
    }
    #[test]
    fn lossy_reordered_duplicate_exchange_converges_and_drains() {
        let (mut a,mut b)=pair();
        let mut trace=State::default();
        for f in 0..900u64 { trace.step([input(0,f),input(1,f)]); }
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
            if a.peer.confirmed_before()==900 && b.peer.confirmed_before()==900 && a.unacked()==0 && b.unacked()==0 {
                assert_eq!(a.peer.state(),trace); assert_eq!(b.peer.state(),trace);
                assert!(dropped>0 && duplicates>0);
                println!("RELIABLE_SIM=PASS frames=900 ticks={tick} dropped={dropped} duplicates={duplicates}");
                return;
            }
        }
        panic!("delivery never converged");
    }
    fn input(player:u8,f:u64)->u8 {
        if player==0 { if f%19==0 { ATTACK } else { RIGHT } }
        else { if f%7==0 { GUARD } else { LEFT } }
    }
}
