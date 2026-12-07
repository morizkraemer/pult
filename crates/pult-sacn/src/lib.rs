//! sACN (ANSI E1.31-2018) data packets. Pure encoding; sockets live in the
//! daemon.

use std::net::Ipv4Addr;

pub const PORT: u16 = 5568;
pub const PACKET_LEN: usize = 638;
const ACN_ID: &[u8; 12] = b"ASC-E1.17\0\0\0";
const VECTOR_ROOT_E131_DATA: u32 = 0x0000_0004;
const VECTOR_E131_DATA_PACKET: u32 = 0x0000_0002;
const VECTOR_DMP_SET_PROPERTY: u8 = 0x02;

pub const OPTION_PREVIEW: u8 = 0x80;
pub const OPTION_STREAM_TERMINATED: u8 = 0x40;

/// Multicast group for a universe (1-63999): 239.255.hi.lo.
pub fn multicast_addr(universe: u16) -> Ipv4Addr {
    let [hi, lo] = universe.to_be_bytes();
    Ipv4Addr::new(239, 255, hi, lo)
}

pub struct DataPacket<'a> {
    pub cid: [u8; 16],
    pub source_name: &'a str,
    /// 0-200, default 100.
    pub priority: u8,
    pub sequence: u8,
    pub options: u8,
    /// 1-63999.
    pub universe: u16,
    /// Up to 512 slots; shorter data is sent as is.
    pub data: &'a [u8],
}

fn flags_len(len: usize) -> [u8; 2] {
    (0x7000 | (len as u16 & 0x0fff)).to_be_bytes()
}

/// Encodes an E1.31 data packet (start code 0).
pub fn data_packet(p: &DataPacket) -> Vec<u8> {
    let slots = p.data.len().min(512);
    let len = 126 + slots;
    let mut b = vec![0u8; len];
    // Root layer
    b[0..2].copy_from_slice(&0x0010u16.to_be_bytes());
    b[2..4].copy_from_slice(&0u16.to_be_bytes());
    b[4..16].copy_from_slice(ACN_ID);
    b[16..18].copy_from_slice(&flags_len(len - 16));
    b[18..22].copy_from_slice(&VECTOR_ROOT_E131_DATA.to_be_bytes());
    b[22..38].copy_from_slice(&p.cid);
    // Framing layer
    b[38..40].copy_from_slice(&flags_len(len - 38));
    b[40..44].copy_from_slice(&VECTOR_E131_DATA_PACKET.to_be_bytes());
    let name = p.source_name.as_bytes();
    let n = name.len().min(63);
    b[44..44 + n].copy_from_slice(&name[..n]);
    b[108] = p.priority.min(200);
    // 109-110 sync address 0
    b[111] = p.sequence;
    b[112] = p.options;
    b[113..115].copy_from_slice(&p.universe.to_be_bytes());
    // DMP layer
    b[115..117].copy_from_slice(&flags_len(len - 115));
    b[117] = VECTOR_DMP_SET_PROPERTY;
    b[118] = 0xa1;
    b[119..121].copy_from_slice(&0u16.to_be_bytes());
    b[121..123].copy_from_slice(&1u16.to_be_bytes());
    b[123..125].copy_from_slice(&((slots + 1) as u16).to_be_bytes());
    b[125] = 0; // DMX start code
    b[126..].copy_from_slice(&p.data[..slots]);
    b
}

/// Universe and slot data of an E1.31 data packet, for tests and tools.
pub fn parse_data_packet(b: &[u8]) -> Option<(u16, u8, &[u8])> {
    if b.len() < 126 || &b[4..16] != ACN_ID || b[125] != 0 {
        return None;
    }
    let count = u16::from_be_bytes([b[123], b[124]]) as usize;
    let universe = u16::from_be_bytes([b[113], b[114]]);
    Some((universe, b[111], b.get(126..125 + count)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_e131() {
        let data = [7u8; 512];
        let b = data_packet(&DataPacket {
            cid: [0xab; 16],
            source_name: "Pult",
            priority: 100,
            sequence: 3,
            options: 0,
            universe: 0x0102,
            data: &data,
        });
        assert_eq!(b.len(), PACKET_LEN);
        assert_eq!(&b[0..4], &[0x00, 0x10, 0x00, 0x00]);
        assert_eq!(&b[4..16], b"ASC-E1.17\0\0\0");
        assert_eq!(&b[16..18], &[0x72, 0x6e]);
        assert_eq!(&b[18..22], &[0, 0, 0, 4]);
        assert_eq!(&b[38..40], &[0x72, 0x58]);
        assert_eq!(&b[40..44], &[0, 0, 0, 2]);
        assert_eq!(&b[44..48], b"Pult");
        assert_eq!(b[108], 100);
        assert_eq!(b[111], 3);
        assert_eq!(&b[113..115], &[1, 2]);
        assert_eq!(&b[115..117], &[0x72, 0x0b]);
        assert_eq!(&b[117..126], &[0x02, 0xa1, 0, 0, 0, 1, 0x02, 0x01, 0]);
        assert_eq!(b[126], 7);
        assert_eq!(parse_data_packet(&b).unwrap().2.len(), 512);
    }

    #[test]
    fn multicast_groups() {
        assert_eq!(multicast_addr(1), Ipv4Addr::new(239, 255, 0, 1));
        assert_eq!(multicast_addr(300), Ipv4Addr::new(239, 255, 1, 44));
    }
}
