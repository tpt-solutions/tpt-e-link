# tpt-e-link — Implementation Checklist

Tracks implementation work for the design in [`spec.txt`](spec.txt). See "Open Design Decisions" below for places where this checklist deviates from the literal spec text.

## Open Design Decisions (resolved)

The spec is a Phase 1 draft and has a few internal conflicts. These were resolved before breaking down tasks:

- **Alloc strategy (zero-alloc):** The spec's `DeviceManifest` uses `Vec<Capability>` and `semver::Version`, but the spec also requires no_std + zero-allocation. Resolved as **fully zero-alloc**: use `heapless::Vec<Capability, N>` (fixed max capabilities) instead of `Vec`, and a small custom `Version { major: u8, minor: u8, patch: u8 }` struct instead of the `semver` crate.
- **Async trait:** The spec shows `#[async_trait] pub trait LinkTransport`, but `async_trait` requires heap allocation (`Box<dyn Future>`), which conflicts with zero-alloc on embedded targets. Resolved to use Rust's **native `async fn` in trait** (stable since 1.75) instead. This sets an MSRV of 1.75+. The spec's snippet is a starting sketch, not literal.
- **Repo structure:** Single crate (`tpt-e-link`), `no_std` by default, with a `std` Cargo feature that unlocks the mock TCP/WebSocket transport for CI/host-side testing (not a multi-crate workspace).

## Repo & Tooling Setup

- [x] `cargo init --lib`, set edition 2021, MSRV 1.75
- [x] Cargo.toml metadata (name, description, license, repository, keywords)
- [x] Dual MIT/Apache-2.0 LICENSE files (standard for Rust ecosystem crates)
- [x] README.md (mirrors spec's Executive Summary)
- [x] .gitignore (Rust/Cargo defaults)
- [x] rustfmt.toml + clippy lint config
- [x] `no_std` + `std` feature flags wired up in Cargo.toml (default = no_std path; `std` enables mock transport)

## CI/CD

- [x] GitHub Actions workflow: `cargo test` (std feature), `cargo clippy -- -D warnings`, `cargo fmt --check`
- [x] Separate CI job: `cargo build --no-default-features --target thumbv7em-none-eabihf` (or similar) to verify true no_std compiles

## Phase 1 — Core Types & Serialization

- [x] Define `LinkMessage` enum (Handshake, Telemetry, Log, Command, Ack, Heartbeat variants) with postcard-compatible derives
- [x] Define `DeviceManifest` struct using `heapless::Vec<Capability, N>` and custom `Version` struct (per resolved decision above)
- [x] Define `Capability` enum (e.g. LittleFS, OTA, BLE_Provision — placeholder variants, expand as needed)
- [x] Define `Arch` enum (Esp32Xtensa, RiscV32, …)
- [x] Define `TelemetryFrame`, `LogLine`, `CommandPayload`, `AckPayload` payload structs (currently unspecified in spec — need definition)
- [x] Wire up `postcard` serialize/deserialize for all message types
- [x] Unit tests: byte-level determinism (same struct → same bytes, round-trip serialize/deserialize)

## Phase 2 — Transport Abstraction & Mock

- [x] Define `LinkTransport` trait using native async fn in trait (`read_exact`, `write_all`), returning `Result<(), LinkError>`
- [x] Define `LinkError` enum
- [x] Implement mock transport (TCP or WebSocket, gated behind `std` feature) for host-side CI testing
- [x] Integration tests exercising `LinkTransport` against the mock

## Phase 3 — Framing Layer

- [x] Implement frame writer: Magic bytes (`0xAA 0x55`) + 2-byte length prefix + 1-byte message type + postcard payload + 4-byte CRC32
- [x] Pick and add a no_std-compatible CRC32 crate (e.g. `crc`)
- [x] Implement frame parser/reader handling partial reads (byte-at-a-time or chunked, since UART/BLE delivers fragmented data)
- [x] Implement resync-on-garbage logic (scan for magic bytes if stream is corrupted)
- [x] Tests: partial-read simulation, corrupted-frame rejection, CRC mismatch handling

## Phase 4 — Hardening, Ergonomics & Adoption (from code review 2026-07-31)

### Bugs & Robustness

- [x] Add explicit `#[repr(u8)]` discriminants to `Capability`, `Arch`, `LogLevel` (postcard serializes enums by declaration-order index; these are the only enums besides `MessageType` without pinned discriminants, and `Capability`'s doc comment explicitly invites future variants — document the append-only invariant loudly)
- [x] Add golden/fixture byte tests pinning the exact encoded bytes of every `LinkMessage` variant, so an accidental wire-format change (reorder, retype) fails CI even though self round-trip tests would still pass (`tests/wire_format.rs`)
- [x] Fix `FrameDecoder` large-chunk overflow: a single `feed()` call larger than `MAX_FRAME_SIZE` (e.g. a big TCP read containing several frames or garbage) can overflow and wipe the whole buffer, including already-buffered valid data. Added `FrameDecoder::feed_and_drain`, which processes input byte-by-byte with draining interleaved, safe for arbitrarily large/chunked input
- [x] Add fallible constructors (`LogLine::new`, `CommandPayload::new`, `TelemetryFrame::new`/`push_sample`, `DeviceManifest::new`/`push_capability`) so callers never need to touch `heapless` directly or risk an `unwrap()` panic on a fixed-capacity collection
- [x] Add `LinkError::CapacityExceeded` for "fixed-capacity collection is full" distinct from `BufferTooSmall` (encode-buffer-specific)
- [x] Remove duplicate `heapless`/`crc` entries from `[dev-dependencies]` in Cargo.toml (already in `[dependencies]`)
- [x] Add a test asserting the worst-case encoded size of every message/payload type fits within `MAX_PAYLOAD_SIZE`, so bumping `MAX_TELEMETRY_SAMPLES`/`MAX_LOG_MESSAGE_LEN` etc. fails loudly instead of at runtime (`tests/payload_bounds.rs`)

### Testing

- [x] Add `proptest` property tests: decoder never panics on arbitrary bytes; a valid frame with random single-byte corruption always resyncs or CRC-rejects, never panics (`tests/proptest_decoder.rs`)
- [x] Scaffold a `cargo-fuzz` harness targeting `FrameDecoder::feed_and_drain` (`fuzz/`) — compiles clean under `cargo check`; running it for real needs a nightly toolchain + `cargo install cargo-fuzz` (`cargo fuzz run decode`), not currently wired into CI

### Missing Features

- [x] Add `defmt` support behind an optional `defmt` feature flag (standard pairing with `heapless`/`postcard` in embedded Rust; needed for `tpt-e-node` firmware logging over RTT). CI now checks `std,defmt` (clippy) and `no_std,defmt` (embedded target) builds
- [x] Add a `PROTOCOL_VERSION` const surfaced in `DeviceManifest` so a host/device pair running mismatched `tpt-e-link` versions can detect it explicitly instead of getting opaque decode/CRC errors
- [x] Add `#![forbid(unsafe_code)]` at the crate root (no unsafe used today; make it a compiler-enforced guarantee)
- [ ] (Future, needs design discussion) A capability-update message so a device can report newly available capabilities after boot without a full re-handshake

### Adoption

- [x] Add `examples/loopback.rs`: a runnable end-to-end demo (handshake → telemetry → heartbeat) over `MockTcpTransport`, gated on the `std` feature
- [x] Add a "Quickstart" code snippet to README.md
- [x] Add `[package.metadata.docs.rs] features = ["std", "defmt"]` to Cargo.toml so docs.rs renders the mock transport and defmt impls
- [x] Add CI/crates.io/docs.rs badges to README.md

### Automation (future / cross-repo)

- [ ] (Future) Evaluate `release-plz` or similar to automate CHANGELOG generation and version-bump PRs across `tpt-e-link`, `tpt-basestation`, and `tpt-e-node`, reinforcing the zero-desync guarantee at the release-process level
