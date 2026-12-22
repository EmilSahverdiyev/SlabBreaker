pub mod packet;
pub mod peer;

pub use packet::{
    crc16_ccitt, PacketHeader, PacketKind, FLAG_DUEL_HOST, FLAG_HAS_EVENTS, FLAG_RELIABLE,
    HEADER_SIZE, MAX_PAYLOAD, PACKET_MAGIC, PROTO_VERSION,
};
pub use peer::{DuelPeer, DuelSnapshot, NetEvent, NetInputFrame, ReliableEvent};
