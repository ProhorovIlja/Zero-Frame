//! Experimental v1 input datagram. Framing only, not a secure/reliable transport.
const MAGIC: &[u8; 4] = b"ZFRM";
const VERSION: u8 = 1;
const HEADER: usize = 32;
pub const MAX_INPUTS: usize = 32;
pub const MAX_DATAGRAM: usize = HEADER + MAX_INPUTS;
const INPUT_MASK: u8 = crate::LEFT | crate::RIGHT | crate::ATTACK | crate::JUMP | crate::GUARD;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub session: u64,
    pub sender: u8,
    pub first_frame: u64,
    /// Remote input frames strictly below this boundary are confirmed.
    /// Must be validated against sent history by the eventual transport.
    pub confirmed_before: u64,
    pub inputs: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Length, Magic, Version, Sender, Session, Reserved, Input, FrameOverflow }
impl Packet {
    fn validate(&self) -> Result<(),Error> {
        if self.session == 0 { return Err(Error::Session); }
        if self.sender > 1 { return Err(Error::Sender); }
        if self.inputs.is_empty() || self.inputs.len() > MAX_INPUTS { return Err(Error::Length); }
        if self.inputs.iter().any(|&v| v & !INPUT_MASK != 0) { return Err(Error::Input); }
        // Exclusive end must be representable.
        self.first_frame.checked_add(self.inputs.len() as u64).ok_or(Error::FrameOverflow)?;
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>,Error> {
        self.validate()?;
        let mut bytes=Vec::with_capacity(HEADER+self.inputs.len());
        bytes.extend(MAGIC);
        bytes.extend([VERSION,self.sender,self.inputs.len() as u8,0]);
        bytes.extend(self.session.to_le_bytes());
        bytes.extend(self.first_frame.to_le_bytes());
        bytes.extend(self.confirmed_before.to_le_bytes());
        bytes.extend(&self.inputs);
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], expected_session: u64, expected_sender: u8) -> Result<Self,Error> {
        if bytes.len() < HEADER || bytes.len() > MAX_DATAGRAM { return Err(Error::Length); }
        if &bytes[..4] != MAGIC { return Err(Error::Magic); }
        if bytes[4] != VERSION { return Err(Error::Version); }
        if bytes[7] != 0 { return Err(Error::Reserved); }
        let count=usize::from(bytes[6]);
        if count == 0 || count > MAX_INPUTS || bytes.len() != HEADER+count { return Err(Error::Length); }
        let packet=Self {
            session:u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            sender:bytes[5],
            first_frame:u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            confirmed_before:u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            inputs:bytes[32..].to_vec(),
        };
        packet.validate()?;
        if packet.session != expected_session { return Err(Error::Session); }
        if packet.sender != expected_sender { return Err(Error::Sender); }
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{peer::Peer,State,ATTACK,LEFT,RIGHT,GUARD};
    fn example() -> Packet { Packet { session:42,sender:1,first_frame:5,confirmed_before:3,inputs:vec![0,LEFT,ATTACK] } }
    #[test]
    fn exact_framing_and_roundtrip() {
        let p=example(); let bytes=p.encode().unwrap();
        assert_eq!(&bytes[..8],b"ZFRM\x01\x01\x03\x00");
        assert_eq!(&bytes[8..16],&42u64.to_le_bytes());
        assert_eq!(Packet::decode(&bytes,42,1),Ok(p));
        for n in 0..bytes.len() { assert!(Packet::decode(&bytes[..n],42,1).is_err()); }
        let mut trailing=bytes; trailing.push(0);
        assert_eq!(Packet::decode(&trailing,42,1),Err(Error::Length));
    }
    #[test]
    fn rejects_wrong_context_and_invalid_fields() {
        let bytes=example().encode().unwrap();
        assert_eq!(Packet::decode(&bytes,43,1),Err(Error::Session));
        assert_eq!(Packet::decode(&bytes,42,0),Err(Error::Sender));
        for (index,value,error) in [(0,0,Error::Magic),(4,2,Error::Version),(5,2,Error::Sender),(6,33,Error::Length),(7,1,Error::Reserved),(32,255,Error::Input)] {
            let mut mutated=bytes.clone(); mutated[index]=value;
            assert_eq!(Packet::decode(&mutated,42,1),Err(error));
        }
        let mut p=example(); p.first_frame=u64::MAX;
        assert_eq!(p.encode(),Err(Error::FrameOverflow));
        let mut p=example(); p.inputs=vec![0;33];
        assert_eq!(p.encode(),Err(Error::Length));
    }
    #[test]
    fn loopback_udp_two_peers_converge() {
        use std::{net::UdpSocket,time::Duration};
        let a=UdpSocket::bind("127.0.0.1:0").unwrap();
        let b=UdpSocket::bind("127.0.0.1:0").unwrap();
        a.connect(b.local_addr().unwrap()).unwrap();
        b.connect(a.local_addr().unwrap()).unwrap();
        for socket in [&a,&b] { socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap(); }
        let mut p0=Peer::new(State::default(),0,32).unwrap();
        let mut p1=Peer::new(State::default(),1,32).unwrap();
        let mut truth=State::default();
        for chunk in 0..30u64 {
            let mut i0=Vec::new(); let mut i1=Vec::new();
            for offset in 0..4 {
                let frame=chunk*4+offset;
                let x=if frame%17==0 { ATTACK } else { RIGHT };
                let y=if frame%11==0 { GUARD } else { LEFT };
                p0.advance(x,None).unwrap(); p1.advance(y,None).unwrap();
                truth.step([x,y]); i0.push(x); i1.push(y);
            }
            for (sender,socket,receiver,inputs) in [(0,&a,&p0,i0),(1,&b,&p1,i1)] {
                let packet=Packet { session:123,sender,first_frame:chunk*4,confirmed_before:receiver.confirmed_before(),inputs };
                let encoded=packet.encode().unwrap();
                assert_eq!(socket.send(&encoded).unwrap(),encoded.len());
            }
            for (sock,peer,sender) in [(&a,&mut p0,1),(&b,&mut p1,0)] {
                // One extra byte detects oversized/truncated datagrams on Linux.
                let mut buf=[0u8;MAX_DATAGRAM+1];
                let n=sock.recv(&mut buf).unwrap();
                let packet=Packet::decode(&buf[..n],123,sender).unwrap();
                for (offset,input) in packet.inputs.into_iter().enumerate() {
                    peer.receive(packet.first_frame+offset as u64,input).unwrap();
                }
            }
            assert_eq!(p0.state(),truth);
            assert_eq!(p1.state(),truth);
        }
        assert_eq!(p0.confirmed_before(),120);
        assert_eq!(p1.confirmed_before(),120);
        println!("UDP_LOOPBACK=PASS frames=120");
    }
}
