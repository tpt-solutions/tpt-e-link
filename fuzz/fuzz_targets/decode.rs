//! Fuzz target for `FrameDecoder`: the one function in this crate whose job
//! is surviving untrusted/corrupted byte streams (noisy UART, truncated
//! BLE packets, or arbitrary garbage). Feeds raw fuzzer input straight into
//! `feed_and_drain` and relies on libFuzzer's sanitizers to catch panics,
//! out-of-bounds access, or infinite loops that unit/property tests missed.
//!
//! Run with (requires nightly + `cargo install cargo-fuzz`):
//!
//! ```sh
//! cargo fuzz run decode
//! ```

#![no_main]

use libfuzzer_sys::fuzz_target;
use tpt_e_link::frame::FrameDecoder;

fuzz_target!(|data: &[u8]| {
    let mut decoder = FrameDecoder::new();
    decoder.feed_and_drain(data, |_result| {});
});
