//! Lion's transport layer.
//!
//! One connection has two lives. It begins as a small cleartext exchange —
//! `HELLO`, `HELLO-ACK`, `101` — so both sides can reject a mismatch before
//! paying for a TLS handshake. Then the same socket becomes TLS 1.3 with ALPN
//! `lion/1`, and every byte after that is encrypted.
//!
//! This crate is the only place in Lion that talks to the operating system's
//! sockets. The engine above it sees [`FetchResponse`] values, not streams,
//! which keeps layout and painting testable without a network.

#![forbid(unsafe_code)]

pub mod client;
pub mod server;
pub mod tls;
pub mod url;

use std::fmt;
use std::io::{self, Read, Write};

use lion_proto::protocol::{end_of_head, MAX_HEAD_BYTES};
use lion_proto::Status;

pub use client::{fetch, FetchRequest, FetchResponse};
pub use server::{serve_connection, serve_listener, Reply, ServerTls};
pub use tls::{cert_key_of, client_config, server_config};
pub use url::{parse_url, Target};

#[derive(Debug)]
pub enum NetError {
    Io(io::Error),
    /// A peer sent bytes that are not a valid `LION/1.0` message.
    Protocol(lion_proto::Error),
    Tls(rustls::Error),
    /// The address cannot be used as a TLS server name.
    InvalidName(String),
    /// A certificate could not be read as X.509.
    InvalidCertificate(String),
    /// The connection ended before a complete head arrived.
    Closed,
    /// The server answered the `HELLO` with a refusal.
    Rejected {
        status: Status,
        message: String,
    },
    /// The key in the TLS certificate is not the key the server announced.
    CertKeyMismatch {
        announced: String,
        presented: String,
    },
    /// The handshake finished without the `lion/1` ALPN, or without a key.
    MissingCertKey,
    /// The response has no usable length, so its body cannot be framed.
    Unframed(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Io(e) => write!(f, "network i/o: {e}"),
            NetError::Protocol(e) => write!(f, "protocol: {e}"),
            NetError::Tls(e) => write!(f, "tls: {e}"),
            NetError::InvalidName(name) => write!(f, "`{name}` is not a valid host name"),
            NetError::InvalidCertificate(e) => write!(f, "certificate: {e}"),
            NetError::Closed => write!(f, "the connection closed before a complete message"),
            NetError::Rejected { status, message } => {
                write!(f, "server refused the connection: {status} ({message})")
            }
            NetError::CertKeyMismatch {
                announced,
                presented,
            } => write!(
                f,
                "certificate key mismatch: server announced {announced}, certificate presents {presented}"
            ),
            NetError::MissingCertKey => {
                write!(f, "the server did not identify its certificate key")
            }
            NetError::Unframed(reason) => write!(f, "body cannot be framed: {reason}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<io::Error> for NetError {
    fn from(value: io::Error) -> Self {
        NetError::Io(value)
    }
}

impl From<lion_proto::Error> for NetError {
    fn from(value: lion_proto::Error) -> Self {
        NetError::Protocol(value)
    }
}

impl From<rustls::Error> for NetError {
    fn from(value: rustls::Error) -> Self {
        NetError::Tls(value)
    }
}

pub type Result<T> = std::result::Result<T, NetError>;

/// Buffers reads until a complete `\r\n\r\n` head arrives, keeping any bytes
/// that belong to what follows.
///
/// A read can always overshoot: the sender may put the TLS `ClientHello` in
/// the same packet as the cleartext `HELLO`, or the body in the same packet as
/// the response head. Anything past the delimiter stays buffered here and is
/// returned by the next [`HeadReader::read_exact`].
pub(crate) struct HeadReader<R> {
    inner: R,
    buf: Vec<u8>,
}

impl<R: Read> HeadReader<R> {
    pub(crate) fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
        }
    }

    /// Reads one complete head, leaving trailing bytes buffered.
    pub(crate) fn read_head(&mut self) -> Result<Vec<u8>> {
        loop {
            if let Some(end) = end_of_head(&self.buf) {
                return Ok(self.buf.drain(..end).collect());
            }
            if self.buf.len() > MAX_HEAD_BYTES {
                return Err(NetError::Protocol(lion_proto::Error::malformed(
                    "head exceeds 32 KiB",
                )));
            }
            let mut chunk = [0u8; 4096];
            match self.inner.read(&mut chunk) {
                Ok(0) => return Err(NetError::Closed),
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(NetError::Io(e)),
            }
        }
    }

    /// Reads exactly `len` body bytes, starting with anything already buffered.
    pub(crate) fn read_exact(&mut self, len: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        let buffered = len.min(self.buf.len());
        out.extend(self.buf.drain(..buffered));
        while out.len() < len {
            let mut chunk = vec![0u8; (len - out.len()).min(16 * 1024)];
            match self.inner.read(&mut chunk) {
                Ok(0) => return Err(NetError::Closed),
                Ok(n) => out.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(NetError::Io(e)),
            }
        }
        Ok(out)
    }

    /// Splits the reader into its inner stream and any bytes read ahead.
    pub(crate) fn into_parts(self) -> (R, Vec<u8>) {
        (self.inner, self.buf)
    }
}

/// Reads buffered bytes before the underlying stream.
///
/// The cleartext reader may have consumed the first bytes of the TLS
/// `ClientHello` while looking for the blank line that ends the `HELLO`.
/// Rewinding a `TcpStream` is impossible, so the leftover is replayed through
/// this adapter instead.
pub(crate) struct Prefixed<R> {
    prefix: Vec<u8>,
    pos: usize,
    inner: R,
}

impl<R> Prefixed<R> {
    pub(crate) fn new(prefix: Vec<u8>, inner: R) -> Self {
        Self {
            prefix,
            pos: 0,
            inner,
        }
    }
}

impl<R: Read> Read for Prefixed<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.prefix.len() {
            let take = (self.prefix.len() - self.pos).min(buf.len());
            buf[..take].copy_from_slice(&self.prefix[self.pos..self.pos + take]);
            self.pos += take;
            return Ok(take);
        }
        self.inner.read(buf)
    }
}

impl<R: Write> Write for Prefixed<R> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Reads a response body using its framing headers.
pub(crate) fn framed_body<R: Read>(
    reader: &mut HeadReader<R>,
    headers: &lion_proto::Headers,
    request_method: &lion_proto::protocol::Method,
) -> Result<Vec<u8>> {
    use lion_proto::protocol::Method;

    if matches!(request_method, Method::Head) {
        return Ok(Vec::new());
    }
    let Some(text) = headers.get("content-length") else {
        // A response with no length is legal only when it has no body.
        return Ok(Vec::new());
    };
    let len = text
        .trim()
        .parse::<usize>()
        .map_err(|_| NetError::Unframed(format!("bad content-length `{text}`")))?;
    reader.read_exact(len)
}
