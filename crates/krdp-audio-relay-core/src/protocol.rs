//! Wire protocol: framed messages over a TCP connection from sender to receiver.
//!
//! All integers are little-endian.
//!
//! ```text
//! offset size field
//! 0      4    magic = b"KRDA"
//! 4      2    version = 1
//! 6      1    kind (1 HELLO, 2 AUDIO, 3 BYE)
//! 7      1    codec id (1 Opus, 2 PCM s16le)
//! 8      4    sequence number (per audio frame, starts at 0)
//! 12     8    timestamp in samples at 48 kHz of the first sample of the frame
//! 20     2    payload length in bytes
//! 22     n    payload
//! ```
//!
//! HELLO payload (10 bytes): channels u8, frame_ms u8, sample_rate u32, bitrate u32.
//! AUDIO payload:
//!   * Opus: exactly one Opus packet for one 10 ms stereo 48 kHz frame.
//!   * PCM:  480 stereo s16le frames (1920 bytes), interleaved L R.

use std::io::{self, Write};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;
pub const FRAME_MS: u16 = 10;
pub const FRAME_SAMPLES: usize = (SAMPLE_RATE as usize * FRAME_MS as usize) / 1000; // 480 per channel
pub const FRAME_I16_SAMPLES: usize = FRAME_SAMPLES * CHANNELS as usize; // 960 interleaved
pub const FRAME_PCM_BYTES: usize = FRAME_I16_SAMPLES * 2; // s16le: 1920 bytes

pub const MAGIC: &[u8; 4] = b"KRDA";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 22;
pub const MAX_PAYLOAD: usize = 16 * 1024;

pub const KIND_HELLO: u8 = 1;
pub const KIND_AUDIO: u8 = 2;
pub const KIND_BYE: u8 = 3;
/// Receiver → sender: playback latency feedback (12-byte payload, see [`PeerStats`]).
pub const KIND_STATS: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub codec: u8,
    pub seq: u32,
    pub timestamp: u64,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(kind: u8, codec: u8, seq: u32, timestamp: u64, payload: Vec<u8>) -> Self {
        Self {
            kind,
            codec,
            seq,
            timestamp,
            payload,
        }
    }

    pub fn encode(&self) -> io::Result<Vec<u8>> {
        if self.payload.len() > u16::MAX as usize || self.payload.len() > MAX_PAYLOAD {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "frame payload too large",
            ));
        }
        let mut out = Vec::with_capacity(HEADER_LEN + self.payload.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.push(self.kind);
        out.push(self.codec);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.timestamp.to_le_bytes());
        out.extend_from_slice(&(self.payload.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    pub fn write_to<W: Write>(&self, w: &mut W) -> io::Result<()> {
        let bytes = self.encode()?;
        w.write_all(&bytes)
    }
}

/// Try to parse one complete frame from the front of `buf`, consuming its bytes.
/// Returns `Ok(None)` when more data is needed.
pub fn try_parse_frame(buf: &mut Vec<u8>) -> io::Result<Option<Frame>> {
    if buf.len() < HEADER_LEN {
        return Ok(None);
    }
    if &buf[0..4] != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bad frame magic (not a KRdp Audio Relay stream)",
        ));
    }
    let version = u16::from_le_bytes([buf[4], buf[5]]);
    if version != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported protocol version {version}"),
        ));
    }
    let kind = buf[6];
    let codec = buf[7];
    let seq = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
    let timestamp = u64::from_le_bytes([
        buf[12], buf[13], buf[14], buf[15], buf[16], buf[17], buf[18], buf[19],
    ]);
    let payload_len = u16::from_le_bytes([buf[20], buf[21]]) as usize;
    if payload_len > MAX_PAYLOAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame payload too large: {payload_len}"),
        ));
    }
    let total = HEADER_LEN + payload_len;
    if buf.len() < total {
        return Ok(None);
    }
    let payload = buf[HEADER_LEN..total].to_vec();
    buf.drain(..total);
    Ok(Some(Frame {
        kind,
        codec,
        seq,
        timestamp,
        payload,
    }))
}

/// Stream description sent in the initial HELLO frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hello {
    pub channels: u8,
    pub frame_ms: u8,
    pub sample_rate: u32,
    pub bitrate: u32,
}

impl Hello {
    pub fn new(bitrate: u32) -> Self {
        Self {
            channels: CHANNELS as u8,
            frame_ms: FRAME_MS as u8,
            sample_rate: SAMPLE_RATE,
            bitrate,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(10);
        v.push(self.channels);
        v.push(self.frame_ms);
        v.extend_from_slice(&self.sample_rate.to_le_bytes());
        v.extend_from_slice(&self.bitrate.to_le_bytes());
        v
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 10 {
            return None;
        }
        Some(Self {
            channels: bytes[0],
            frame_ms: bytes[1],
            sample_rate: u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]),
            bitrate: u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]),
        })
    }
}

/// Receiver playback latency, sent back to the sender so its GUI can show the
/// same latency figure. Payload: three little-endian u32 values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PeerStats {
    /// Total estimated playback latency in ms (`queue_ms + device_ms`).
    pub total_ms: u32,
    /// Playout buffer latency in ms.
    pub queue_ms: u32,
    /// Output device latency in ms.
    pub device_ms: u32,
}

impl PeerStats {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(12);
        v.extend_from_slice(&self.total_ms.to_le_bytes());
        v.extend_from_slice(&self.queue_ms.to_le_bytes());
        v.extend_from_slice(&self.device_ms.to_le_bytes());
        v
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 12 {
            return None;
        }
        Some(Self {
            total_ms: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            queue_ms: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            device_ms: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_frame() {
        let f = Frame::new(KIND_AUDIO, 1, 7, 3360, vec![1, 2, 3, 4]);
        let bytes = f.encode().unwrap();
        let mut buf = Vec::new();
        // Feed one byte at a time to exercise partial parsing.
        let mut parsed = None;
        for b in bytes {
            buf.push(b);
            if let Some(p) = try_parse_frame(&mut buf).unwrap() {
                parsed = Some(p);
            }
        }
        assert_eq!(parsed, Some(f));
        assert!(buf.is_empty());
    }

    #[test]
    fn hello_roundtrip() {
        let h = Hello::new(128_000);
        assert_eq!(Hello::from_bytes(&h.to_bytes()), Some(h));
    }

    #[test]
    fn peer_stats_roundtrip() {
        let s = PeerStats {
            total_ms: 35,
            queue_ms: 10,
            device_ms: 25,
        };
        assert_eq!(PeerStats::from_bytes(&s.to_bytes()), Some(s));
    }
}
