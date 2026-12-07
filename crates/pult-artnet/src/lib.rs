//! Art-Net 4 packets Pult sends and answers. Pure encoding/decoding; sockets
//! live in the daemon.
//!
//! ArtDmx layout (same as backdrop's `artnet.js` parses):
//! `"Art-Net\0"`, OpCode 0x5000 (LE), ProtVer 14 (BE), Sequence, Physical,
//! SubUni + Net (15-bit port address, LE), Length (BE), data.

pub const PORT: u16 = 6454;
pub const ID: &[u8; 8] = b"Art-Net\0";
pub const PROTOCOL_VERSION: u16 = 14;

pub const OP_POLL: u16 = 0x2000;
pub const OP_POLL_REPLY: u16 = 0x2100;
pub const OP_DMX: u16 = 0x5000;

pub const ART_DMX_HEADER: usize = 18;
pub const ART_POLL_REPLY_LEN: usize = 239;

/// Encodes an ArtDmx packet.
///
/// `sequence` should run 1..=255 and wrap to 1; 0 tells receivers to ignore
/// ordering. `data` is padded to an even length (2..=512) as the spec asks.
pub fn art_dmx(port_address: u16, sequence: u8, physical: u8, data: &[u8]) -> Vec<u8> {
    let mut len = data.len().clamp(2, 512);
    if len % 2 == 1 {
        len += 1;
    }
    let mut p = Vec::with_capacity(ART_DMX_HEADER + len);
    p.extend_from_slice(ID);
    p.extend_from_slice(&OP_DMX.to_le_bytes());
    p.extend_from_slice(&PROTOCOL_VERSION.to_be_bytes());
    p.push(sequence);
    p.push(physical);
    p.extend_from_slice(&(port_address & 0x7fff).to_le_bytes()); // SubUni, Net
    p.extend_from_slice(&(len as u16).to_be_bytes());
    let n = data.len().min(512);
    p.extend_from_slice(&data[..n]);
    p.resize(ART_DMX_HEADER + len, 0);
    p
}

/// OpCode of an Art-Net packet, or `None` if it is not Art-Net.
pub fn opcode(buf: &[u8]) -> Option<u16> {
    if buf.len() < 10 || &buf[..8] != ID {
        return None;
    }
    Some(u16::from_le_bytes([buf[8], buf[9]]))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtDmx<'a> {
    pub sequence: u8,
    pub physical: u8,
    pub port_address: u16,
    pub data: &'a [u8],
}

pub fn parse_art_dmx(buf: &[u8]) -> Option<ArtDmx<'_>> {
    if opcode(buf)? != OP_DMX || buf.len() < ART_DMX_HEADER {
        return None;
    }
    let len = u16::from_be_bytes([buf[16], buf[17]]) as usize;
    let data = buf.get(ART_DMX_HEADER..ART_DMX_HEADER + len)?;
    Some(ArtDmx {
        sequence: buf[12],
        physical: buf[13],
        port_address: u16::from_le_bytes([buf[14], buf[15]]) & 0x7fff,
        data,
    })
}

/// Sequence counter for one output: 1..=255, wraps to 1.
#[derive(Debug, Default, Clone)]
pub struct Sequencer(u8);

impl Sequencer {
    pub fn advance(&mut self) -> u8 {
        self.0 = if self.0 == 255 { 1 } else { self.0 + 1 };
        self.0
    }
}

/// What Pult reports about itself in an ArtPollReply.
#[derive(Debug, Clone)]
pub struct PollReplyInfo {
    pub ip: [u8; 4],
    pub short_name: String,
    pub long_name: String,
    pub node_report: String,
    /// Up to 4 port addresses that share net and sub-net. Pult reports them
    /// as input ports (it puts DMX *onto* the network).
    pub port_addresses: Vec<u16>,
    /// 1-based index when several replies describe one device.
    pub bind_index: u8,
    pub mac: [u8; 6],
}

/// Encodes an ArtPollReply (239 bytes) for one bind index.
pub fn art_poll_reply(info: &PollReplyInfo) -> Vec<u8> {
    let mut p = vec![0u8; ART_POLL_REPLY_LEN];
    p[0..8].copy_from_slice(ID);
    p[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
    p[10..14].copy_from_slice(&info.ip);
    p[14..16].copy_from_slice(&PORT.to_le_bytes());
    p[16..18].copy_from_slice(&1u16.to_be_bytes()); // firmware version
    let first = info.port_addresses.first().copied().unwrap_or(0);
    p[18] = ((first >> 8) & 0x7f) as u8; // NetSwitch
    p[19] = ((first >> 4) & 0x0f) as u8; // SubSwitch
                                         // Oem 0x00ff = "unknown"/development.
    p[20] = 0x00;
    p[21] = 0xff;
    p[23] = 0b1110_0000; // Status1: indicators normal, addresses set from network
                         // EstaMan 0x7FF0 is reserved for prototyping (LE).
    p[24] = 0xf0;
    p[25] = 0x7f;
    put_str(&mut p[26..44], &info.short_name);
    put_str(&mut p[44..108], &info.long_name);
    put_str(&mut p[108..172], &info.node_report);
    let ports = info.port_addresses.len().min(4);
    p[172..174].copy_from_slice(&(ports as u16).to_be_bytes());
    for (i, pa) in info.port_addresses.iter().take(4).enumerate() {
        p[174 + i] = 0x40; // can input onto Art-Net, protocol DMX512
        p[178 + i] = 0x80; // GoodInput: data received
        p[186 + i] = (pa & 0x0f) as u8; // SwIn
    }
    p[200] = 0x01; // Style: StController
    p[201..207].copy_from_slice(&info.mac);
    p[207..211].copy_from_slice(&info.ip); // BindIp
    p[211] = info.bind_index.max(1);
    p[212] = 0b0000_1000; // Status2: supports 15-bit port addresses
    p
}

fn put_str(dst: &mut [u8], s: &str) {
    // Null-terminated, truncated to fit.
    let n = s.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_dmx_layout_matches_spec() {
        let mut data = [0u8; 512];
        data[0] = 255;
        data[511] = 7;
        let p = art_dmx(0x0123, 42, 0, &data);
        assert_eq!(p.len(), 18 + 512);
        assert_eq!(&p[0..8], b"Art-Net\0");
        assert_eq!(&p[8..10], &[0x00, 0x50]); // 0x5000 little endian
        assert_eq!(&p[10..12], &[0, 14]);
        assert_eq!(p[12], 42);
        assert_eq!(&p[14..16], &[0x23, 0x01]); // SubUni, Net
        assert_eq!(&p[16..18], &[0x02, 0x00]); // 512 big endian
        assert_eq!(p[18], 255);
        assert_eq!(p[18 + 511], 7);
    }

    #[test]
    fn short_and_odd_data_is_padded_even() {
        let p = art_dmx(0, 1, 0, &[1, 2, 3]);
        assert_eq!(&p[16..18], &[0, 4]);
        assert_eq!(&p[18..], &[1, 2, 3, 0]);
        let p = art_dmx(0, 1, 0, &[]);
        assert_eq!(&p[16..18], &[0, 2]);
    }

    #[test]
    fn roundtrip() {
        let p = art_dmx(0x7fff, 9, 1, &[10, 20]);
        let d = parse_art_dmx(&p).unwrap();
        assert_eq!(
            d,
            ArtDmx {
                sequence: 9,
                physical: 1,
                port_address: 0x7fff,
                data: &[10, 20]
            }
        );
        assert_eq!(parse_art_dmx(b"nope"), None);
    }

    #[test]
    fn sequencer_skips_zero() {
        let mut s = Sequencer::default();
        assert_eq!(s.advance(), 1);
        for _ in 0..253 {
            s.advance();
        }
        assert_eq!(s.advance(), 255);
        assert_eq!(s.advance(), 1);
    }

    #[test]
    fn poll_reply_layout() {
        let p = art_poll_reply(&PollReplyInfo {
            ip: [192, 168, 178, 50],
            short_name: "Pult".into(),
            long_name: "Pult lighting engine".into(),
            node_report: "#0001 [0000] ok".into(),
            port_addresses: vec![0x0012],
            bind_index: 1,
            mac: [0; 6],
        });
        assert_eq!(p.len(), 239);
        assert_eq!(opcode(&p), Some(OP_POLL_REPLY));
        assert_eq!(&p[10..14], &[192, 168, 178, 50]);
        assert_eq!(&p[14..16], &[0x36, 0x19]);
        assert_eq!(p[19], 1); // sub-net
        assert_eq!(p[186], 2); // universe
        assert_eq!(&p[26..30], b"Pult");
        assert_eq!(p[30], 0);
        assert_eq!(p[200], 1);
    }
}
