//! Asserts that the worst-case (maximally full) instance of every message
//! type still fits within `MAX_PAYLOAD_SIZE`/`MAX_FRAME_SIZE`.
//!
//! `encode()` already returns `LinkError::BufferTooSmall` at runtime if a
//! payload doesn't fit, but that's only discovered when someone happens to
//! build a maximal message. If a future change bumps `MAX_CAPABILITIES`,
//! `MAX_TELEMETRY_SAMPLES`, `MAX_LOG_MESSAGE_LEN`, or `MAX_COMMAND_ARGS_LEN`
//! far enough that a fully-populated message no longer fits, this test
//! catches it immediately in CI instead of at runtime on a device.

mod common;

use common::sample_manifest;
use tpt_e_link::frame::{encode, MAX_FRAME_SIZE};
use tpt_e_link::message::{MAX_COMMAND_ARGS_LEN, MAX_LOG_MESSAGE_LEN, MAX_TELEMETRY_SAMPLES};
use tpt_e_link::{
    Capability, CommandPayload, LinkMessage, LogLevel, LogLine, TelemetryFrame, TelemetrySample,
    MAX_CAPABILITIES,
};

fn assert_fits(msg: &LinkMessage) {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    encode(msg, &mut buf)
        .unwrap_or_else(|e| panic!("maximal {msg:?} no longer fits a frame: {e:?}"));
}

#[test]
fn max_handshake_fits() {
    let mut manifest = sample_manifest();
    // sample_manifest() only pushes 3 capabilities; fill to capacity.
    while manifest.capabilities.len() < MAX_CAPABILITIES {
        manifest.push_capability(Capability::Gpio).unwrap();
    }
    assert_fits(&LinkMessage::Handshake(manifest));
}

#[test]
fn max_telemetry_fits() {
    let mut frame = TelemetryFrame::new(u32::MAX);
    for i in 0..MAX_TELEMETRY_SAMPLES {
        frame.push_sample(TelemetrySample { sensor_id: i as u16, value: f32::MAX }).unwrap();
    }
    assert_fits(&LinkMessage::Telemetry(frame));
}

#[test]
fn max_log_line_fits() {
    let message = "x".repeat(MAX_LOG_MESSAGE_LEN);
    let log = LogLine::new(LogLevel::Error, u32::MAX, &message).unwrap();
    assert_fits(&LinkMessage::Log(log));
}

#[test]
fn max_command_fits() {
    let args = [0xFFu8; MAX_COMMAND_ARGS_LEN];
    let cmd = CommandPayload::new(u32::MAX, &args).unwrap();
    assert_fits(&LinkMessage::Command(cmd));
}
