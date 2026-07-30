//! The wire framing layer.
//!
//! ```text
//! +-------------+-------------+------------+-----------------+-----------+
//! | Magic (2B)  | Length (2B) | Type (1B)  | Payload (N B)   | CRC32 (4B)|
//! | 0xAA 0x55   | LE, payload | see        | postcard-encoded| LE, over  |
//! |             | length only | MessageType| inner payload   | Type+     |
//! |             |             |            |                 | Payload   |
//! +-------------+-------------+------------+-----------------+-----------+
//! ```
//!
//! [`encode`] writes a single complete frame into a caller-provided buffer.
//! [`FrameDecoder`] consumes bytes incrementally (as they arrive from a
//! fragmented UART/BLE stream) and yields decoded [`LinkMessage`]s, scanning
//! forward for the next magic sequence if the stream is corrupted.
//!
//! Byte-oriented transports (UART, BLE) should call
//! [`FrameDecoder::feed`] followed by a [`FrameDecoder::try_parse`] loop.
//! Chunk-oriented transports (TCP, WebSocket), where a single read may
//! return more than one frame's worth of bytes, should use
//! [`FrameDecoder::feed_and_drain`] instead — see that method's docs for why.

use heapless::Vec;

use crate::error::LinkError;
use crate::manifest::DeviceManifest;
use crate::message::{AckPayload, CommandPayload, LinkMessage, LogLine, TelemetryFrame};

/// Start-of-frame marker.
pub const MAGIC: [u8; 2] = [0xAA, 0x55];

const HEADER_LEN: usize = 5; // magic(2) + length(2) + type(1)
const CRC_LEN: usize = 4;

/// Maximum postcard-encoded payload size a single frame can carry.
pub const MAX_PAYLOAD_SIZE: usize = 256;
/// Maximum size of a fully encoded frame (header + payload + CRC).
pub const MAX_FRAME_SIZE: usize = HEADER_LEN + MAX_PAYLOAD_SIZE + CRC_LEN;

/// The 1-byte wire discriminator identifying which payload type follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MessageType {
    Handshake = 0,
    Telemetry = 1,
    Log = 2,
    Command = 3,
    Ack = 4,
    Heartbeat = 5,
}

impl TryFrom<u8> for MessageType {
    type Error = LinkError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Handshake),
            1 => Ok(Self::Telemetry),
            2 => Ok(Self::Log),
            3 => Ok(Self::Command),
            4 => Ok(Self::Ack),
            5 => Ok(Self::Heartbeat),
            other => Err(LinkError::UnknownMessageType(other)),
        }
    }
}

fn message_type_of(msg: &LinkMessage) -> MessageType {
    match msg {
        LinkMessage::Handshake(_) => MessageType::Handshake,
        LinkMessage::Telemetry(_) => MessageType::Telemetry,
        LinkMessage::Log(_) => MessageType::Log,
        LinkMessage::Command(_) => MessageType::Command,
        LinkMessage::Ack(_) => MessageType::Ack,
        LinkMessage::Heartbeat => MessageType::Heartbeat,
    }
}

fn decode_payload(msg_type: MessageType, payload: &[u8]) -> Result<LinkMessage, LinkError> {
    Ok(match msg_type {
        MessageType::Handshake => LinkMessage::Handshake(
            postcard::from_bytes::<DeviceManifest>(payload).map_err(|_| LinkError::Decode)?,
        ),
        MessageType::Telemetry => LinkMessage::Telemetry(
            postcard::from_bytes::<TelemetryFrame>(payload).map_err(|_| LinkError::Decode)?,
        ),
        MessageType::Log => LinkMessage::Log(
            postcard::from_bytes::<LogLine>(payload).map_err(|_| LinkError::Decode)?,
        ),
        MessageType::Command => LinkMessage::Command(
            postcard::from_bytes::<CommandPayload>(payload).map_err(|_| LinkError::Decode)?,
        ),
        MessageType::Ack => LinkMessage::Ack(
            postcard::from_bytes::<AckPayload>(payload).map_err(|_| LinkError::Decode)?,
        ),
        MessageType::Heartbeat => LinkMessage::Heartbeat,
    })
}

fn crc32(data: &[u8]) -> u32 {
    const CRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC);
    CRC.checksum(data)
}

/// Encodes `msg` as a complete wire frame into `out`, returning the number
/// of bytes written.
///
/// Fails with [`LinkError::BufferTooSmall`] if `out` (or the message's
/// encoded payload) doesn't fit within [`MAX_PAYLOAD_SIZE`].
pub fn encode(msg: &LinkMessage, out: &mut [u8]) -> Result<usize, LinkError> {
    if out.len() < HEADER_LEN + CRC_LEN {
        return Err(LinkError::BufferTooSmall);
    }

    let msg_type = message_type_of(msg);

    let payload_len = match msg {
        LinkMessage::Handshake(m) => {
            postcard::to_slice(m, &mut out[HEADER_LEN..]).map_err(|_| LinkError::Encode)?.len()
        }
        LinkMessage::Telemetry(m) => {
            postcard::to_slice(m, &mut out[HEADER_LEN..]).map_err(|_| LinkError::Encode)?.len()
        }
        LinkMessage::Log(m) => {
            postcard::to_slice(m, &mut out[HEADER_LEN..]).map_err(|_| LinkError::Encode)?.len()
        }
        LinkMessage::Command(m) => {
            postcard::to_slice(m, &mut out[HEADER_LEN..]).map_err(|_| LinkError::Encode)?.len()
        }
        LinkMessage::Ack(m) => {
            postcard::to_slice(m, &mut out[HEADER_LEN..]).map_err(|_| LinkError::Encode)?.len()
        }
        LinkMessage::Heartbeat => 0,
    };

    if payload_len > MAX_PAYLOAD_SIZE {
        return Err(LinkError::BufferTooSmall);
    }

    let frame_len = HEADER_LEN + payload_len + CRC_LEN;
    if out.len() < frame_len {
        return Err(LinkError::BufferTooSmall);
    }

    out[0] = MAGIC[0];
    out[1] = MAGIC[1];
    let len_bytes = (payload_len as u16).to_le_bytes();
    out[2] = len_bytes[0];
    out[3] = len_bytes[1];
    out[4] = msg_type as u8;

    let crc = crc32(&out[4..HEADER_LEN + payload_len]);
    out[HEADER_LEN + payload_len..frame_len].copy_from_slice(&crc.to_le_bytes());

    Ok(frame_len)
}

/// Incrementally reassembles [`LinkMessage`]s from a byte stream that may
/// arrive fragmented (one byte at a time, or in arbitrary chunks) and may
/// contain corrupted or garbage bytes.
///
/// Usage: call [`feed`](Self::feed) whenever new bytes arrive, then call
/// [`try_parse`](Self::try_parse) in a loop until it returns `Ok(None)`
/// (need more data).
pub struct FrameDecoder {
    buf: Vec<u8, MAX_FRAME_SIZE>,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameDecoder {
    /// Creates an empty decoder.
    pub const fn new() -> Self {
        Self { buf: Vec::new() }
    }

    /// Appends newly received bytes to the decoder's internal buffer.
    ///
    /// Fails with [`LinkError::BufferTooSmall`] (and resets the decoder) if
    /// the internal buffer would overflow [`MAX_FRAME_SIZE`] — this should
    /// not happen if [`try_parse`](Self::try_parse) is called after every
    /// `feed`, since a full or garbage-only buffer is drained each time.
    ///
    /// # A note on chunk size
    ///
    /// This method does *not* resync or parse internally — it only
    /// appends. A byte-oriented transport (UART, BLE) that hands you a few
    /// bytes at a time and calls [`try_parse`](Self::try_parse) after every
    /// `feed` is safe. But a chunk-oriented transport (TCP, WebSocket) can
    /// return a single read far larger than [`MAX_FRAME_SIZE`] — e.g. several
    /// frames, or a burst of line noise, concatenated together. Feeding that
    /// whole chunk in one call *before* draining can overflow the buffer and
    /// discard everything in it, including already-buffered valid data. For
    /// chunk-oriented transports, prefer
    /// [`feed_and_drain`](Self::feed_and_drain), which is safe for input of
    /// any size.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), LinkError> {
        for &b in bytes {
            if self.buf.push(b).is_err() {
                self.buf.clear();
                return Err(LinkError::BufferTooSmall);
            }
        }
        Ok(())
    }

    /// Feeds `bytes` and drains every message (or per-frame error) decoded
    /// along the way via `on_message`, one byte at a time internally so the
    /// buffer is never asked to hold more than one frame's worth of data
    /// regardless of how large or fragmented `bytes` is.
    ///
    /// Prefer this over [`feed`](Self::feed) when reading from a
    /// chunk-oriented transport (TCP, WebSocket, or anything where a single
    /// read can return more than one frame's worth of bytes at once).
    pub fn feed_and_drain(
        &mut self,
        bytes: &[u8],
        mut on_message: impl FnMut(Result<LinkMessage, LinkError>),
    ) {
        for &b in bytes {
            // A single byte always fits: draining below guarantees the
            // buffer never holds more than one in-progress frame.
            let _ = self.feed(&[b]);
            loop {
                match self.try_parse() {
                    Ok(Some(msg)) => on_message(Ok(msg)),
                    Ok(None) => break,
                    Err(e) => on_message(Err(e)),
                }
            }
        }
    }

    /// Attempts to parse a single complete frame out of the buffered bytes.
    ///
    /// Returns:
    /// - `Ok(Some(msg))` — a full frame was decoded and consumed.
    /// - `Ok(None)` — not enough data buffered yet for a full frame.
    /// - `Err(_)` — a frame boundary was found but it was corrupt (bad
    ///   length or CRC mismatch) or carried an unknown message type; the
    ///   decoder has already advanced past the bad data, so calling
    ///   `try_parse` again will continue resyncing / parsing forward.
    pub fn try_parse(&mut self) -> Result<Option<LinkMessage>, LinkError> {
        self.resync();

        if self.buf.len() < HEADER_LEN {
            return Ok(None);
        }

        let len = u16::from_le_bytes([self.buf[2], self.buf[3]]) as usize;
        if len > MAX_PAYLOAD_SIZE {
            // Declared length can't possibly be a real frame; skip past this
            // bogus magic sequence and let the next call resync further.
            self.drop_front(1);
            return Err(LinkError::InvalidFrame);
        }

        let frame_len = HEADER_LEN + len + CRC_LEN;
        if self.buf.len() < frame_len {
            return Ok(None);
        }

        let msg_type_byte = self.buf[4];
        let expected_crc = u32::from_le_bytes([
            self.buf[HEADER_LEN + len],
            self.buf[HEADER_LEN + len + 1],
            self.buf[HEADER_LEN + len + 2],
            self.buf[HEADER_LEN + len + 3],
        ]);
        let actual_crc = crc32(&self.buf[4..HEADER_LEN + len]);

        if actual_crc != expected_crc {
            self.drop_front(1);
            return Err(LinkError::CrcMismatch);
        }

        let result = MessageType::try_from(msg_type_byte)
            .and_then(|mt| decode_payload(mt, &self.buf[HEADER_LEN..HEADER_LEN + len]));

        self.drop_front(frame_len);
        result.map(Some)
    }

    /// Drops leading bytes until the buffer starts with [`MAGIC`], keeping a
    /// trailing lone `MAGIC[0]` byte in case the next `feed` completes it.
    fn resync(&mut self) {
        let len = self.buf.len();
        if len < 2 {
            if len == 1 && self.buf[0] != MAGIC[0] {
                self.buf.clear();
            }
            return;
        }

        for i in 0..=len - 2 {
            if self.buf[i] == MAGIC[0] && self.buf[i + 1] == MAGIC[1] {
                if i > 0 {
                    self.drop_front(i);
                }
                return;
            }
        }

        if self.buf[len - 1] == MAGIC[0] {
            self.drop_front(len - 1);
        } else {
            self.buf.clear();
        }
    }

    fn drop_front(&mut self, n: usize) {
        let len = self.buf.len();
        if n >= len {
            self.buf.clear();
            return;
        }
        self.buf.copy_within(n.., 0);
        self.buf.truncate(len - n);
    }
}
