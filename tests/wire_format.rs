//! Golden-byte tests: pin the *exact* encoded bytes of representative
//! messages.
//!
//! Unlike the round-trip tests in `frame.rs`/`message_serde.rs` (which only
//! check that encode-then-decode returns the original struct), these tests
//! fail if the wire format itself ever changes — e.g. an enum variant gets
//! reordered, a field is added/removed/retyped, or postcard's encoding for
//! a type changes. That's the failure mode a self-consistent round-trip
//! test cannot catch, and exactly the class of bug that would silently
//! break compatibility between already-deployed device firmware and a
//! newer host (or vice versa).
//!
//! If one of these tests fails after an intentional wire-format change,
//! bump [`tpt_e_link::PROTOCOL_VERSION`] and regenerate the expected bytes
//! below.

use tpt_e_link::frame::{encode, MAX_FRAME_SIZE};
use tpt_e_link::{
    AckPayload, Arch, Capability, CommandPayload, DeviceManifest, LinkMessage, LogLevel, LogLine,
    TelemetryFrame, TelemetrySample, Version,
};

fn encode_to_vec(msg: &LinkMessage) -> Vec<u8> {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    let len = encode(msg, &mut buf).unwrap();
    buf[..len].to_vec()
}

#[test]
fn heartbeat_wire_bytes_are_pinned() {
    let bytes = encode_to_vec(&LinkMessage::Heartbeat);
    assert_eq!(bytes, [170, 85, 0, 0, 5, 2, 27, 104, 162]);
}

#[test]
fn ack_wire_bytes_are_pinned() {
    let ack = AckPayload { command_id: 7, success: true, error_code: 0 };
    let bytes = encode_to_vec(&LinkMessage::Ack(ack));
    assert_eq!(bytes, [170, 85, 3, 0, 4, 7, 1, 0, 143, 111, 114, 178]);
}

#[test]
fn handshake_wire_bytes_are_pinned() {
    let mut manifest =
        DeviceManifest::new([1, 2, 3, 4, 5, 6, 7, 8], Version::new(1, 2, 3), Arch::Esp32Xtensa);
    manifest.push_capability(Capability::LittleFs).unwrap();
    manifest.push_capability(Capability::Ota).unwrap();
    let bytes = encode_to_vec(&LinkMessage::Handshake(manifest));
    assert_eq!(
        bytes,
        [170, 85, 16, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 0, 1, 2, 0, 1, 70, 122, 85, 75]
    );
}

#[test]
fn telemetry_wire_bytes_are_pinned() {
    let mut frame = TelemetryFrame::new(123_456);
    frame.push_sample(TelemetrySample { sensor_id: 1, value: 21.5 }).unwrap();
    let bytes = encode_to_vec(&LinkMessage::Telemetry(frame));
    assert_eq!(bytes, [170, 85, 9, 0, 1, 192, 196, 7, 1, 1, 0, 0, 172, 65, 181, 15, 145, 122]);
}

#[test]
fn log_wire_bytes_are_pinned() {
    let log = LogLine::new(LogLevel::Warn, 42, "hi").unwrap();
    let bytes = encode_to_vec(&LinkMessage::Log(log));
    assert_eq!(bytes, [170, 85, 5, 0, 2, 3, 42, 2, 104, 105, 31, 217, 235, 238]);
}

#[test]
fn command_wire_bytes_are_pinned() {
    let cmd = CommandPayload::new(7, &[1, 2, 3, 4]).unwrap();
    let bytes = encode_to_vec(&LinkMessage::Command(cmd));
    assert_eq!(bytes, [170, 85, 6, 0, 3, 7, 4, 1, 2, 3, 4, 74, 119, 121, 211]);
}
