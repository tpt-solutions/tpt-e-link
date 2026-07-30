use heapless::{String, Vec};
use serde::{Deserialize, Serialize};

use crate::error::LinkError;
use crate::manifest::DeviceManifest;

/// Maximum number of samples a single [`TelemetryFrame`] can carry.
pub const MAX_TELEMETRY_SAMPLES: usize = 8;
/// Maximum encoded length (bytes) of a [`LogLine`] message.
pub const MAX_LOG_MESSAGE_LEN: usize = 128;
/// Maximum length (bytes) of a [`CommandPayload`]'s argument blob.
pub const MAX_COMMAND_ARGS_LEN: usize = 32;

/// A single sensor reading, identified by a device-defined numeric ID.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct TelemetrySample {
    pub sensor_id: u16,
    pub value: f32,
}

/// A batch of sensor readings captured at a single point in time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct TelemetryFrame {
    pub timestamp_ms: u32,
    pub samples: Vec<TelemetrySample, MAX_TELEMETRY_SAMPLES>,
}

impl TelemetryFrame {
    /// Creates an empty telemetry frame. Add readings with
    /// [`push_sample`](Self::push_sample).
    pub const fn new(timestamp_ms: u32) -> Self {
        Self { timestamp_ms, samples: Vec::new() }
    }

    /// Appends a sample, failing with [`LinkError::CapacityExceeded`] if
    /// [`MAX_TELEMETRY_SAMPLES`] is already reached.
    pub fn push_sample(&mut self, sample: TelemetrySample) -> Result<(), LinkError> {
        self.samples.push(sample).map_err(|_| LinkError::CapacityExceeded)
    }
}

/// Severity of a [`LogLine`].
///
/// See [`crate::manifest::Capability`]'s "Wire compatibility" note: only
/// append new variants, never reorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
#[repr(u8)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

/// A single log message emitted by a device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct LogLine {
    pub level: LogLevel,
    pub timestamp_ms: u32,
    pub message: String<MAX_LOG_MESSAGE_LEN>,
}

impl LogLine {
    /// Creates a log line, failing with [`LinkError::CapacityExceeded`] if
    /// `message` is longer than [`MAX_LOG_MESSAGE_LEN`] bytes.
    pub fn new(level: LogLevel, timestamp_ms: u32, message: &str) -> Result<Self, LinkError> {
        Ok(Self {
            level,
            timestamp_ms,
            message: message.try_into().map_err(|_| LinkError::CapacityExceeded)?,
        })
    }
}

/// A host-to-device command. `args` is command-specific raw payload bytes,
/// interpreted according to `command_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CommandPayload {
    pub command_id: u32,
    pub args: Vec<u8, MAX_COMMAND_ARGS_LEN>,
}

impl CommandPayload {
    /// Creates a command payload, failing with
    /// [`LinkError::CapacityExceeded`] if `args` is longer than
    /// [`MAX_COMMAND_ARGS_LEN`] bytes.
    pub fn new(command_id: u32, args: &[u8]) -> Result<Self, LinkError> {
        let mut buf = Vec::new();
        buf.extend_from_slice(args).map_err(|_| LinkError::CapacityExceeded)?;
        Ok(Self { command_id, args: buf })
    }
}

/// A device's acknowledgement of a previously received [`CommandPayload`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AckPayload {
    pub command_id: u32,
    pub success: bool,
    /// Command-specific error code; `0` when `success` is `true`.
    pub error_code: u16,
}

/// The unified message envelope for all `tpt-e-link` communication.
///
/// Rust doesn't allow explicit discriminants on data-carrying enum variants,
/// so unlike [`crate::manifest::Capability`] this enum can't pin its
/// variant-index-based serde encoding directly. That's fine for the actual
/// wire format: [`crate::frame::encode`]/[`crate::frame::FrameDecoder`]
/// never serialize this enum as a whole — they tag frames with the
/// explicitly-numbered `MessageType` byte and serialize only the inner
/// payload. Only variant *order* here matters if some other caller
/// serializes a `LinkMessage` directly with `postcard` (as the test suite
/// does); append new variants at the end to keep that path stable too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum LinkMessage {
    // Device -> Host
    Handshake(DeviceManifest),
    Telemetry(TelemetryFrame),
    Log(LogLine),

    // Host -> Device
    Command(CommandPayload),
    Ack(AckPayload),

    // Bidirectional
    Heartbeat,
}
