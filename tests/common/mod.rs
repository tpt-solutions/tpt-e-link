// Not every test binary that includes this shared fixture module uses every
// helper in it; that's expected for a common `tests/common` module and
// shouldn't be a per-binary dead_code warning (which `-D warnings` in CI
// would turn into a failure).
#![allow(dead_code)]

use tpt_e_link::{
    AckPayload, Arch, Capability, CommandPayload, DeviceManifest, LinkMessage, LogLevel, LogLine,
    TelemetryFrame, TelemetrySample, Version,
};

pub fn sample_manifest() -> DeviceManifest {
    let mut manifest =
        DeviceManifest::new([1, 2, 3, 4, 5, 6, 7, 8], Version::new(1, 2, 3), Arch::Esp32Xtensa);
    manifest.push_capability(Capability::LittleFs).unwrap();
    manifest.push_capability(Capability::Ota).unwrap();
    manifest.push_capability(Capability::BleProvision).unwrap();
    manifest
}

pub fn sample_telemetry() -> TelemetryFrame {
    let mut frame = TelemetryFrame::new(123_456);
    frame.push_sample(TelemetrySample { sensor_id: 1, value: 21.5 }).unwrap();
    frame.push_sample(TelemetrySample { sensor_id: 2, value: 55.0 }).unwrap();
    frame
}

pub fn sample_log() -> LogLine {
    LogLine::new(LogLevel::Warn, 42, "boot ok").unwrap()
}

pub fn sample_command() -> CommandPayload {
    CommandPayload::new(7, &[1, 2, 3, 4]).unwrap()
}

pub fn sample_ack() -> AckPayload {
    AckPayload { command_id: 7, success: true, error_code: 0 }
}

/// One instance of every `LinkMessage` variant, for exhaustive round-trip tests.
pub fn all_sample_messages() -> [LinkMessage; 6] {
    [
        LinkMessage::Handshake(sample_manifest()),
        LinkMessage::Telemetry(sample_telemetry()),
        LinkMessage::Log(sample_log()),
        LinkMessage::Command(sample_command()),
        LinkMessage::Ack(sample_ack()),
        LinkMessage::Heartbeat,
    ]
}
