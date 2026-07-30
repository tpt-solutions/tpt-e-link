# tpt-e-link — Implementation Checklist

Tracks implementation work for the design in [`spec.txt`](spec.txt). See "Open Design Decisions" below for places where this checklist deviates from the literal spec text.

## Open Design Decisions (resolved)

The spec is a Phase 1 draft and has a few internal conflicts. These were resolved before breaking down tasks:

- **Alloc strategy (zero-alloc):** The spec's `DeviceManifest` uses `Vec<Capability>` and `semver::Version`, but the spec also requires no_std + zero-allocation. Resolved as **fully zero-alloc**: use `heapless::Vec<Capability, N>` (fixed max capabilities) instead of `Vec`, and a small custom `Version { major: u8, minor: u8, patch: u8 }` struct instead of the `semver` crate.
- **Async trait:** The spec shows `#[async_trait] pub trait LinkTransport`, but `async_trait` requires heap allocation (`Box<dyn Future>`), which conflicts with zero-alloc on embedded targets. Resolved to use Rust's **native `async fn` in trait** (stable since 1.75) instead. This sets an MSRV of 1.75+. The spec's snippet is a starting sketch, not literal.
- **Repo structure:** Single crate (`tpt-e-link`), `no_std` by default, with a `std` Cargo feature that unlocks the mock TCP/WebSocket transport for CI/host-side testing (not a multi-crate workspace).

## Repo & Tooling Setup

- [ ] `cargo init --lib`, set edition 2021, MSRV 1.75
- [ ] Cargo.toml metadata (name, description, license, repository, keywords)
- [ ] Dual MIT/Apache-2.0 LICENSE files (standard for Rust ecosystem crates)
- [ ] README.md (mirrors spec's Executive Summary)
- [ ] .gitignore (Rust/Cargo defaults)
- [ ] rustfmt.toml + clippy lint config
- [ ] `no_std` + `std` feature flags wired up in Cargo.toml (default = no_std path; `std` enables mock transport)

## CI/CD

- [ ] GitHub Actions workflow: `cargo test` (std feature), `cargo clippy -- -D warnings`, `cargo fmt --check`
- [ ] Separate CI job: `cargo build --no-default-features --target thumbv7em-none-eabihf` (or similar) to verify true no_std compiles

## Phase 1 — Core Types & Serialization

- [ ] Define `LinkMessage` enum (Handshake, Telemetry, Log, Command, Ack, Heartbeat variants) with postcard-compatible derives
- [ ] Define `DeviceManifest` struct using `heapless::Vec<Capability, N>` and custom `Version` struct (per resolved decision above)
- [ ] Define `Capability` enum (e.g. LittleFS, OTA, BLE_Provision — placeholder variants, expand as needed)
- [ ] Define `Arch` enum (Esp32Xtensa, RiscV32, …)
- [ ] Define `TelemetryFrame`, `LogLine`, `CommandPayload`, `AckPayload` payload structs (currently unspecified in spec — need definition)
- [ ] Wire up `postcard` serialize/deserialize for all message types
- [ ] Unit tests: byte-level determinism (same struct → same bytes, round-trip serialize/deserialize)

## Phase 2 — Transport Abstraction & Mock

- [ ] Define `LinkTransport` trait using native async fn in trait (`read_exact`, `write_all`), returning `Result<(), LinkError>`
- [ ] Define `LinkError` enum
- [ ] Implement mock transport (TCP or WebSocket, gated behind `std` feature) for host-side CI testing
- [ ] Integration tests exercising `LinkTransport` against the mock

## Phase 3 — Framing Layer

- [ ] Implement frame writer: Magic bytes (`0xAA 0x55`) + 2-byte length prefix + 1-byte message type + postcard payload + 4-byte CRC32
- [ ] Pick and add a no_std-compatible CRC32 crate (e.g. `crc`)
- [ ] Implement frame parser/reader handling partial reads (byte-at-a-time or chunked, since UART/BLE delivers fragmented data)
- [ ] Implement resync-on-garbage logic (scan for magic bytes if stream is corrupted)
- [ ] Tests: partial-read simulation, corrupted-frame rejection, CRC mismatch handling
