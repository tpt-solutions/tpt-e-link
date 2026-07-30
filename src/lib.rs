//! `tpt-e-link` — the transport-agnostic, `no_std`, zero-alloc protocol
//! shared between hosts (`tpt-basestation`) and devices (`tpt-e-node`) in
//! the TPT Embedded Edge Ecosystem.
//!
//! See the crate [README](https://github.com/tpt-solutions/tpt-e-link) for
//! the full design rationale.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

pub mod error;
pub mod frame;
pub mod manifest;
pub mod message;
pub mod transport;
pub mod version;

pub use error::LinkError;
pub use frame::{FrameDecoder, MAGIC, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE};
pub use manifest::{Arch, Capability, DeviceManifest, MAX_CAPABILITIES, PROTOCOL_VERSION};
pub use message::{
    AckPayload, CommandPayload, LinkMessage, LogLevel, LogLine, TelemetryFrame, TelemetrySample,
};
pub use transport::LinkTransport;
pub use version::Version;
