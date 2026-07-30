use crate::error::LinkError;

/// Abstraction over a byte-oriented, bidirectional link (UART, BLE, TCP,
/// WebSocket, ...).
///
/// `tpt-e-link` only defines *what* is sent (see [`crate::message`] and
/// [`crate::frame`]); implementations of this trait — living in `tpt-e-node`
/// for real hardware, or [`mock`] for host-side testing — decide *how*.
///
/// Uses native `async fn` in traits (stable since Rust 1.75), which avoids
/// the heap allocation `#[async_trait]` requires and keeps this crate usable
/// on bare-metal, zero-alloc targets.
///
/// This intentionally forgoes `Send` bounds on the returned futures (the
/// alternative to silencing `async_fn_in_trait`): `tpt-e-node` runs
/// single-threaded executors on-device, so `Send` would only add friction
/// for no benefit.
#[allow(async_fn_in_trait)]
pub trait LinkTransport {
    /// Reads exactly `buf.len()` bytes, blocking (asynchronously) until the
    /// buffer is full or the transport errors.
    async fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), LinkError>;

    /// Writes all of `buf`, blocking (asynchronously) until every byte has
    /// been accepted by the transport or it errors.
    async fn write_all(&mut self, buf: &[u8]) -> Result<(), LinkError>;
}

#[cfg(feature = "std")]
pub mod mock;
