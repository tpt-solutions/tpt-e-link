//! Phase 3: framing layer tests — partial reads, corrupted-frame rejection,
//! CRC mismatch handling, and resync-on-garbage.

mod common;

use common::*;
use tpt_e_link::frame::{encode, FrameDecoder, MAX_FRAME_SIZE};
use tpt_e_link::{LinkError, LinkMessage};

fn encode_to_vec(msg: &LinkMessage) -> Vec<u8> {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    let len = encode(msg, &mut buf).unwrap();
    buf[..len].to_vec()
}

/// Feed `try_parse` up to `attempts` times, returning the first `Some(msg)`.
fn drain_until_message(decoder: &mut FrameDecoder, attempts: usize) -> Option<LinkMessage> {
    for _ in 0..attempts {
        match decoder.try_parse() {
            Ok(Some(msg)) => return Some(msg),
            Ok(None) => return None,
            Err(_) => continue, // decoder already advanced past the bad frame
        }
    }
    None
}

#[test]
fn encode_decode_round_trip_all_variants() {
    for msg in all_sample_messages() {
        let bytes = encode_to_vec(&msg);
        let mut decoder = FrameDecoder::new();
        decoder.feed(&bytes).unwrap();
        assert_eq!(decoder.try_parse(), Ok(Some(msg)));
    }
}

#[test]
fn byte_at_a_time_partial_reads_reassemble() {
    let msg = LinkMessage::Heartbeat;
    let bytes = encode_to_vec(&msg);
    let mut decoder = FrameDecoder::new();

    for &b in &bytes[..bytes.len() - 1] {
        decoder.feed(&[b]).unwrap();
        assert_eq!(decoder.try_parse(), Ok(None), "should not complete before last byte");
    }
    decoder.feed(&bytes[bytes.len() - 1..]).unwrap();
    assert_eq!(decoder.try_parse(), Ok(Some(msg)));
}

#[test]
fn chunked_partial_reads_reassemble() {
    let msg = LinkMessage::Ack(sample_ack());
    let bytes = encode_to_vec(&msg);
    let mut decoder = FrameDecoder::new();

    let mut result = None;
    for chunk in bytes.chunks(3) {
        decoder.feed(chunk).unwrap();
        while let Some(m) = decoder.try_parse().unwrap() {
            result = Some(m);
        }
    }
    assert_eq!(result, Some(msg));
}

#[test]
fn incomplete_frame_yields_none_until_final_byte_arrives() {
    let msg = LinkMessage::Log(sample_log());
    let bytes = encode_to_vec(&msg);
    let mut decoder = FrameDecoder::new();

    decoder.feed(&bytes[..bytes.len() - 1]).unwrap();
    assert_eq!(decoder.try_parse(), Ok(None));

    decoder.feed(&bytes[bytes.len() - 1..]).unwrap();
    assert_eq!(decoder.try_parse(), Ok(Some(msg)));
}

#[test]
fn crc_trailer_corruption_is_rejected() {
    let msg = LinkMessage::Heartbeat;
    let mut bytes = encode_to_vec(&msg);
    let last = bytes.len() - 1;
    bytes[last] ^= 0xFF;

    let mut decoder = FrameDecoder::new();
    decoder.feed(&bytes).unwrap();
    assert_eq!(decoder.try_parse(), Err(LinkError::CrcMismatch));
}

#[test]
fn payload_corruption_is_rejected_by_crc() {
    let msg = LinkMessage::Ack(sample_ack());
    let mut bytes = encode_to_vec(&msg);
    // Byte 5 is the first payload byte (after 5-byte header); flip it.
    bytes[5] ^= 0xFF;

    let mut decoder = FrameDecoder::new();
    decoder.feed(&bytes).unwrap();
    assert_eq!(decoder.try_parse(), Err(LinkError::CrcMismatch));
}

#[test]
fn corrupted_length_field_is_rejected_then_decoder_resyncs() {
    let msg = LinkMessage::Heartbeat;
    let good_frame = encode_to_vec(&msg);

    // A frame header claiming an absurd (out-of-range) payload length,
    // followed by a legitimate frame.
    let mut stream = vec![0xAA, 0x55, 0xFF, 0xFF, 0x00];
    stream.extend_from_slice(&good_frame);

    let mut decoder = FrameDecoder::new();
    decoder.feed(&stream).unwrap();

    assert_eq!(decoder.try_parse(), Err(LinkError::InvalidFrame));
    assert_eq!(decoder.try_parse(), Ok(Some(msg)));
}

#[test]
fn resync_skips_garbage_before_magic_bytes() {
    let msg = LinkMessage::Ack(sample_ack());
    let good_frame = encode_to_vec(&msg);

    let mut stream: Vec<u8> = vec![0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22];
    stream.extend_from_slice(&good_frame);

    let mut decoder = FrameDecoder::new();
    decoder.feed(&stream).unwrap();

    let decoded = drain_until_message(&mut decoder, stream.len() + 2);
    assert_eq!(decoded, Some(msg));
}

#[test]
fn resync_handles_stray_magic_first_byte_in_garbage() {
    let msg = LinkMessage::Telemetry(sample_telemetry());
    let good_frame = encode_to_vec(&msg);

    // Garbage that itself contains a lone, non-matching magic first byte.
    let mut stream: Vec<u8> = vec![0x00, 0xAA, 0x00, 0xAA, 0x11];
    stream.extend_from_slice(&good_frame);

    let mut decoder = FrameDecoder::new();
    decoder.feed(&stream).unwrap();

    let decoded = drain_until_message(&mut decoder, stream.len() + 2);
    assert_eq!(decoded, Some(msg));
}

#[test]
fn unknown_message_type_with_valid_crc_is_reported_and_skipped() {
    let msg = LinkMessage::Heartbeat;
    let mut bytes = encode_to_vec(&msg);
    bytes[4] = 0xEF; // corrupt the type byte to an unassigned discriminator

    // Recompute the CRC over the (now-corrupted) type byte + payload so the
    // frame is otherwise well-formed -- this isolates "unknown type" from
    // "bad CRC".
    let crc = {
        const CRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC);
        CRC.checksum(&bytes[4..bytes.len() - 4])
    };
    let crc_bytes = crc.to_le_bytes();
    let len = bytes.len();
    bytes[len - 4..].copy_from_slice(&crc_bytes);

    let mut decoder = FrameDecoder::new();
    decoder.feed(&bytes).unwrap();
    assert_eq!(decoder.try_parse(), Err(LinkError::UnknownMessageType(0xEF)));
    // The bad-but-well-framed message was fully consumed, not just 1 byte.
    assert_eq!(decoder.try_parse(), Ok(None));
}

#[test]
fn encode_reports_buffer_too_small() {
    let msg = LinkMessage::Ack(sample_ack());
    let mut tiny = [0u8; 4];
    assert_eq!(encode(&msg, &mut tiny), Err(LinkError::BufferTooSmall));
}

#[test]
fn frame_starts_with_magic_bytes() {
    let bytes = encode_to_vec(&LinkMessage::Heartbeat);
    assert_eq!(&bytes[..2], &tpt_e_link::MAGIC);
}

#[test]
fn feed_with_a_chunk_larger_than_max_frame_size_can_lose_data() {
    // Regression guard documenting the exact failure `feed_and_drain` (see
    // below) exists to avoid: naively `feed`-ing one big, undrained chunk
    // that exceeds `MAX_FRAME_SIZE` -- as a single TCP `read()` easily could,
    // since it has no notion of frame boundaries -- overflows the internal
    // buffer and silently discards everything in it, including any earlier,
    // still-undecoded valid frame.
    let msg = LinkMessage::Heartbeat;
    let one_frame = encode_to_vec(&msg);

    let mut big_chunk = Vec::new();
    while big_chunk.len() <= MAX_FRAME_SIZE {
        big_chunk.extend_from_slice(&one_frame);
    }

    let mut decoder = FrameDecoder::new();
    assert_eq!(decoder.feed(&big_chunk), Err(LinkError::BufferTooSmall));
}

#[test]
fn feed_and_drain_handles_a_chunk_larger_than_max_frame_size() {
    let msg = LinkMessage::Ack(sample_ack());
    let one_frame = encode_to_vec(&msg);

    // Many copies of a valid frame, interspersed with garbage, concatenated
    // into a single chunk well over `MAX_FRAME_SIZE` -- simulating a large
    // buffered TCP read containing several backed-up messages.
    let mut big_chunk = Vec::new();
    let mut expected_messages = 0;
    while big_chunk.len() <= MAX_FRAME_SIZE * 3 {
        big_chunk.extend_from_slice(&[0xDE, 0xAD]); // garbage between frames
        big_chunk.extend_from_slice(&one_frame);
        expected_messages += 1;
    }

    let mut decoder = FrameDecoder::new();
    let mut decoded = 0;
    decoder.feed_and_drain(&big_chunk, |result| {
        if let Ok(m) = result {
            assert_eq!(m, msg);
            decoded += 1;
        }
    });

    assert_eq!(decoded, expected_messages);
}
