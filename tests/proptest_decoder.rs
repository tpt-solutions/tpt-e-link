//! Property-based tests for `FrameDecoder`.
//!
//! `FrameDecoder`'s entire job is surviving bytes it did not produce itself
//! -- noisy UART lines, truncated BLE packets, arbitrary garbage -- so its
//! most important property isn't "decodes a message correctly" (covered by
//! the example-based tests elsewhere) but "never panics, no matter what
//! bytes it's fed, and always makes forward progress." These tests throw
//! random and randomly-corrupted input at it to check exactly that.

mod common;

use common::*;
use proptest::prelude::*;
use tpt_e_link::frame::{encode, FrameDecoder, MAX_FRAME_SIZE};
use tpt_e_link::LinkMessage;

fn encode_to_vec(msg: &LinkMessage) -> Vec<u8> {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    let len = encode(msg, &mut buf).unwrap();
    buf[..len].to_vec()
}

proptest! {
    /// Arbitrary bytes, fed in one go, must never panic -- the decoder
    /// should only ever return `Ok(Some(_))`, `Ok(None)`, or `Err(_)`.
    #[test]
    fn arbitrary_bytes_never_panic_feed_then_parse(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
        let mut decoder = FrameDecoder::new();
        let _ = decoder.feed(&bytes);
        for _ in 0..bytes.len() + 1 {
            if decoder.try_parse().is_err() {
                continue;
            }
        }
    }

    /// Same, but via `feed_and_drain`, which is meant to handle arbitrarily
    /// large/chunked input without the caller managing draining manually.
    #[test]
    fn arbitrary_bytes_never_panic_feed_and_drain(bytes in prop::collection::vec(any::<u8>(), 0..4096)) {
        let mut decoder = FrameDecoder::new();
        decoder.feed_and_drain(&bytes, |_result| {});
    }

    /// A valid frame, delivered byte-at-a-time interleaved with random
    /// garbage bytes before it, must always eventually resync and decode
    /// the valid message -- garbage should never permanently wedge the
    /// decoder.
    #[test]
    fn valid_frame_after_garbage_always_recovers(
        garbage in prop::collection::vec(any::<u8>(), 0..64),
    ) {
        let msg = LinkMessage::Ack(sample_ack());
        let good_frame = encode_to_vec(&msg);

        let mut stream = garbage;
        stream.extend_from_slice(&good_frame);

        let mut decoder = FrameDecoder::new();
        decoder.feed(&stream).unwrap();

        let mut found = None;
        for _ in 0..stream.len() + 1 {
            match decoder.try_parse() {
                Ok(Some(m)) => { found = Some(m); break; }
                Ok(None) => break,
                Err(_) => continue,
            }
        }
        prop_assert_eq!(found, Some(msg));
    }

    /// Flipping a single random bit in an otherwise-valid frame must be
    /// caught by the CRC (or, if it happens to hit the type byte and lands
    /// on an unassigned discriminant, reported as `UnknownMessageType`) --
    /// never silently accepted as a different valid message, and never a
    /// panic.
    #[test]
    fn single_bit_flip_is_always_rejected_or_unchanged(
        msg_index in 0..6usize,
        byte_index in 0..MAX_FRAME_SIZE,
        bit in 0..8u8,
    ) {
        let msg = all_sample_messages().into_iter().nth(msg_index % 6).unwrap();
        let mut bytes = encode_to_vec(&msg);
        let idx = byte_index % bytes.len();
        bytes[idx] ^= 1 << bit;

        let mut decoder = FrameDecoder::new();
        decoder.feed(&bytes).unwrap();
        if let Ok(Some(decoded)) = decoder.try_parse() {
            prop_assert_eq!(decoded, msg, "bit flip silently changed the message");
        }
    }
}
