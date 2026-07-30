//! Phase 2: integration tests exercising `LinkTransport` against the mock
//! TCP transport. Only compiled when the `std` feature is enabled.
#![cfg(feature = "std")]

mod common;

use common::*;
use tpt_e_link::frame::{encode, FrameDecoder, MAX_FRAME_SIZE};
use tpt_e_link::transport::mock::MockTcpTransport;
use tpt_e_link::{LinkMessage, LinkTransport};

#[test]
fn raw_bytes_round_trip_over_mock_transport() {
    let (mut a, mut b) = MockTcpTransport::pair().unwrap();

    let payload = b"hello tpt-e-link";
    pollster::block_on(a.write_all(payload)).unwrap();

    let mut received = [0u8; 16];
    pollster::block_on(b.read_exact(&mut received)).unwrap();

    assert_eq!(&received, payload);
}

#[test]
fn link_message_frame_round_trips_over_mock_transport() {
    for msg in all_sample_messages() {
        let (mut tx, mut rx) = MockTcpTransport::pair().unwrap();

        let mut buf = [0u8; MAX_FRAME_SIZE];
        let frame_len = encode(&msg, &mut buf).unwrap();
        pollster::block_on(tx.write_all(&buf[..frame_len])).unwrap();

        // Header is fixed-size (magic[2] + length[2] + type[1]); read it
        // first to learn the payload length, then read the rest.
        let mut header = [0u8; 5];
        pollster::block_on(rx.read_exact(&mut header)).unwrap();
        let payload_len = u16::from_le_bytes([header[2], header[3]]) as usize;

        let mut rest = [0u8; MAX_FRAME_SIZE];
        let rest_len = payload_len + 4; // payload + CRC32
        pollster::block_on(rx.read_exact(&mut rest[..rest_len])).unwrap();

        let mut decoder = FrameDecoder::new();
        decoder.feed(&header).unwrap();
        decoder.feed(&rest[..rest_len]).unwrap();

        assert_eq!(decoder.try_parse(), Ok(Some(msg)));
    }
}

#[test]
fn read_exact_errors_when_peer_closes_early() {
    let (a, mut b) = MockTcpTransport::pair().unwrap();
    drop(a);

    let mut buf = [0u8; 4];
    let result = pollster::block_on(b.read_exact(&mut buf));
    assert!(result.is_err());
}

#[test]
fn heartbeat_round_trips_over_mock_transport() {
    let (mut tx, mut rx) = MockTcpTransport::pair().unwrap();

    let mut buf = [0u8; MAX_FRAME_SIZE];
    let frame_len = encode(&LinkMessage::Heartbeat, &mut buf).unwrap();
    pollster::block_on(tx.write_all(&buf[..frame_len])).unwrap();

    let mut received = vec![0u8; frame_len];
    pollster::block_on(rx.read_exact(&mut received)).unwrap();

    let mut decoder = FrameDecoder::new();
    decoder.feed(&received).unwrap();
    assert_eq!(decoder.try_parse(), Ok(Some(LinkMessage::Heartbeat)));
}
