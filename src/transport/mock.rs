//! A pure-Rust, loopback-TCP mock [`LinkTransport`], gated behind the `std`
//! feature, so the protocol can be exercised in CI without physical hardware.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::error::LinkError;
use crate::transport::LinkTransport;

/// A [`LinkTransport`] backed by a loopback TCP socket.
///
/// `std::net::TcpStream`'s `Read`/`Write` are blocking, so the `async fn`
/// bodies below never actually yield — they resolve on first poll. That's
/// fine for a test-only mock; real embedded transports (UART/BLE) are where
/// the `async` in [`LinkTransport`] earns its keep.
pub struct MockTcpTransport {
    stream: TcpStream,
}

impl MockTcpTransport {
    /// Wraps an already-connected [`TcpStream`].
    pub fn from_stream(stream: TcpStream) -> Self {
        Self { stream }
    }

    /// Creates a connected pair of in-process mock transports, suitable for
    /// driving both ends of a `LinkMessage` exchange in a single test.
    pub fn pair() -> std::io::Result<(Self, Self)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;

        let client = TcpStream::connect(addr)?;
        let (server, _) = listener.accept()?;

        server.set_nodelay(true)?;
        client.set_nodelay(true)?;

        Ok((Self::from_stream(server), Self::from_stream(client)))
    }
}

impl LinkTransport for MockTcpTransport {
    async fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), LinkError> {
        self.stream.read_exact(buf).map_err(|_| LinkError::Io)
    }

    async fn write_all(&mut self, buf: &[u8]) -> Result<(), LinkError> {
        self.stream.write_all(buf).map_err(|_| LinkError::Io)
    }
}
