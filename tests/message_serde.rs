//! Phase 1: byte-level determinism and round-trip tests for postcard
//! serialization of the core message/manifest types.

mod common;

use common::*;
use tpt_e_link::{DeviceManifest, LinkMessage};

#[test]
fn same_struct_serializes_to_same_bytes() {
    let manifest = sample_manifest();

    let mut buf_a = [0u8; 256];
    let mut buf_b = [0u8; 256];
    let bytes_a = postcard::to_slice(&manifest, &mut buf_a).unwrap();
    let bytes_b = postcard::to_slice(&manifest, &mut buf_b).unwrap();

    assert_eq!(bytes_a, bytes_b);
}

#[test]
fn manifest_round_trips() {
    let manifest = sample_manifest();
    let mut buf = [0u8; 256];
    let bytes = postcard::to_slice(&manifest, &mut buf).unwrap();
    let decoded: DeviceManifest = postcard::from_bytes(bytes).unwrap();
    assert_eq!(decoded, manifest);
}

#[test]
fn every_link_message_variant_round_trips() {
    for msg in all_sample_messages() {
        let mut buf = [0u8; 512];
        let bytes = postcard::to_slice(&msg, &mut buf).unwrap();
        let decoded: LinkMessage = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded, msg, "round trip mismatch for {msg:?}");
    }
}

#[test]
fn every_link_message_variant_is_deterministic() {
    for msg in all_sample_messages() {
        let mut buf_a = [0u8; 512];
        let mut buf_b = [0u8; 512];
        let bytes_a = postcard::to_slice(&msg, &mut buf_a).unwrap();
        let bytes_b = postcard::to_slice(&msg, &mut buf_b).unwrap();
        assert_eq!(bytes_a, bytes_b, "non-deterministic encoding for {msg:?}");
    }
}

#[test]
fn capabilities_over_max_are_rejected_by_heapless_vec() {
    use heapless::Vec;
    use tpt_e_link::{Capability, MAX_CAPABILITIES};

    let mut caps: Vec<Capability, MAX_CAPABILITIES> = Vec::new();
    for _ in 0..MAX_CAPABILITIES {
        caps.push(Capability::Gpio).unwrap();
    }
    assert!(caps.push(Capability::Gpio).is_err());
}
