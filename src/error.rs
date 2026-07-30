use core::fmt;

/// Errors that can occur while transporting or framing `tpt-e-link` messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum LinkError {
    /// The underlying transport failed (I/O error, disconnect, etc).
    Io,
    /// The transport closed before the requested number of bytes were read.
    UnexpectedEof,
    /// A destination buffer was too small to hold the encoded data.
    BufferTooSmall,
    /// A fixed-capacity collection (e.g. a `heapless::Vec` or `String` field
    /// on a payload type) is already full and can't accept another element.
    CapacityExceeded,
    /// A frame's length prefix was out of range for the configured max payload size.
    InvalidFrame,
    /// A frame's CRC32 did not match its payload.
    CrcMismatch,
    /// A frame declared a message type byte that isn't a known `MessageType`.
    UnknownMessageType(u8),
    /// Postcard failed to serialize a payload.
    Encode,
    /// Postcard failed to deserialize a payload.
    Decode,
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Io => write!(f, "transport I/O error"),
            LinkError::UnexpectedEof => write!(f, "unexpected end of stream"),
            LinkError::BufferTooSmall => write!(f, "buffer too small"),
            LinkError::CapacityExceeded => write!(f, "fixed-capacity collection is full"),
            LinkError::InvalidFrame => write!(f, "invalid frame"),
            LinkError::CrcMismatch => write!(f, "CRC32 mismatch"),
            LinkError::UnknownMessageType(t) => write!(f, "unknown message type: {t}"),
            LinkError::Encode => write!(f, "postcard encode error"),
            LinkError::Decode => write!(f, "postcard decode error"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for LinkError {}
