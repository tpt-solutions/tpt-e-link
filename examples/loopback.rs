//! End-to-end demo: a simulated "device" and "host" exchange a handshake,
//! a telemetry frame, and a heartbeat over the in-process mock TCP
//! transport — no physical hardware required.
//!
//! This is the reference to copy from when wiring `tpt-e-link` into
//! `tpt-e-node` (device side) or `tpt-basestation` (host side): the shape of
//! the code is the same regardless of which real `LinkTransport` is plugged
//! in later (UART, BLE, ...).
//!
//! Run with:
//!
//! ```sh
//! cargo run --example loopback --features std
//! ```

use tpt_e_link::frame::{encode, FrameDecoder, MAX_FRAME_SIZE};
use tpt_e_link::transport::mock::MockTcpTransport;
use tpt_e_link::{
    Arch, Capability, DeviceManifest, LinkMessage, LinkTransport, TelemetryFrame, TelemetrySample,
    Version,
};

/// Encodes `msg` and writes it as a complete frame over `transport`.
async fn send(transport: &mut MockTcpTransport, msg: &LinkMessage) {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    let len = encode(msg, &mut buf).expect("message fits in a single frame");
    transport.write_all(&buf[..len]).await.expect("write_all failed");
}

/// Reads exactly one frame from `transport` and decodes it.
///
/// Real byte-oriented transports (UART/BLE) would instead read whatever is
/// available and call `FrameDecoder::feed` + `try_parse` in a loop; here we
/// know each write corresponds to exactly one frame, so we read the
/// fixed-size header first to learn the payload length, then read the rest.
async fn receive(transport: &mut MockTcpTransport) -> LinkMessage {
    let mut header = [0u8; 5]; // magic(2) + length(2) + type(1)
    transport.read_exact(&mut header).await.expect("read_exact (header) failed");
    let payload_len = u16::from_le_bytes([header[2], header[3]]) as usize;

    let mut rest = [0u8; MAX_FRAME_SIZE];
    let rest_len = payload_len + 4; // payload + CRC32
    transport.read_exact(&mut rest[..rest_len]).await.expect("read_exact (rest) failed");

    let mut decoder = FrameDecoder::new();
    decoder.feed(&header).unwrap();
    decoder.feed(&rest[..rest_len]).unwrap();
    decoder.try_parse().expect("decode failed").expect("a complete frame was fed")
}

fn main() {
    pollster::block_on(async {
        let (mut device, mut host) = MockTcpTransport::pair().expect("failed to pair transports");

        // 1. Device -> Host: handshake advertising capabilities.
        let mut manifest =
            DeviceManifest::new(*b"e2e-demo", Version::new(0, 1, 0), Arch::Esp32Xtensa);
        manifest.push_capability(Capability::Wifi).unwrap();
        manifest.push_capability(Capability::Ota).unwrap();
        send(&mut device, &LinkMessage::Handshake(manifest)).await;

        match receive(&mut host).await {
            LinkMessage::Handshake(m) => {
                println!(
                    "host: received handshake from device {:?}, arch={:?}",
                    m.device_id, m.architecture
                );
            }
            other => panic!("expected Handshake, got {other:?}"),
        }

        // 2. Device -> Host: a batch of sensor readings.
        let mut telemetry = TelemetryFrame::new(1_000);
        telemetry.push_sample(TelemetrySample { sensor_id: 1, value: 21.5 }).unwrap();
        telemetry.push_sample(TelemetrySample { sensor_id: 2, value: 55.0 }).unwrap();
        send(&mut device, &LinkMessage::Telemetry(telemetry)).await;

        match receive(&mut host).await {
            LinkMessage::Telemetry(t) => {
                println!(
                    "host: received {} telemetry sample(s) at t={}ms",
                    t.samples.len(),
                    t.timestamp_ms
                );
            }
            other => panic!("expected Telemetry, got {other:?}"),
        }

        // 3. Bidirectional heartbeat.
        send(&mut host, &LinkMessage::Heartbeat).await;
        match receive(&mut device).await {
            LinkMessage::Heartbeat => println!("device: received heartbeat from host"),
            other => panic!("expected Heartbeat, got {other:?}"),
        }
    });
}
