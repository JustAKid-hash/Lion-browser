//! The server side: answer `HELLO`, upgrade, dispatch one request.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lion_proto::protocol::{end_of_head, Hello, HelloAck, Method, Request, Response, VERSION};
use lion_proto::{Headers, Status};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

use crate::tls::cert_key_of;
use crate::{HeadReader, NetError, Result};

/// A response body paired with its head.
pub struct Reply {
    pub status: Status,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn new(status: Status) -> Self {
        Self {
            status,
            headers: Headers::new(),
            body: Vec::new(),
        }
    }

    /// A UTF-8 body with a `content-type` header.
    pub fn text(status: Status, content_type: &str, body: impl Into<String>) -> Self {
        let mut reply = Self::new(status);
        reply
            .headers
            .set("content-type", content_type)
            .expect("literal content type is valid");
        reply.body = body.into().into_bytes();
        reply
    }

    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        // Handler-supplied literals are trusted; a bad name is a programmer
        // error worth surfacing during development rather than dropping.
        assert!(
            self.headers.set(name, value).is_ok(),
            "handler produced an invalid header"
        );
        self
    }
}

/// A configured TLS terminator, plus the key hash to announce in `HELLO-ACK`.
pub struct ServerTls {
    config: Arc<ServerConfig>,
    cert_key: String,
}

impl ServerTls {
    pub fn new(cert_pem: &[u8], key_pem: &[u8]) -> Result<Self> {
        let cert_key = first_cert_key(cert_pem)?;
        let config = crate::tls::server_config(cert_pem, key_pem)?;
        Ok(Self { config, cert_key })
    }

    pub fn from_files(cert: impl AsRef<Path>, key: impl AsRef<Path>) -> Result<Self> {
        let cert = std::fs::read(cert)?;
        let key = std::fs::read(key)?;
        Self::new(&cert, &key)
    }

    pub fn cert_key(&self) -> &str {
        &self.cert_key
    }
}

fn first_cert_key(cert_pem: &[u8]) -> Result<String> {
    let mut reader = std::io::BufReader::new(cert_pem);
    let certs = rustls_pemfile::certs(&mut reader)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| NetError::InvalidCertificate(format!("server chain: {e}")))?;
    let first = certs
        .first()
        .ok_or_else(|| NetError::InvalidCertificate("the server chain is empty".into()))?;
    cert_key_of(first.as_ref())
}

/// Serves one already-accepted connection to completion.
///
/// One request per connection is deliberate for now: the cleartext phase is
/// per-connection, so keeping it short keeps the code honest. Connection reuse
/// arrives with the document pipeline, where the payoff is real.
pub fn serve_connection(
    stream: TcpStream,
    tls: &ServerTls,
    handler: impl Fn(&Request) -> Reply,
) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(
        lion_proto::protocol::HEAD_TIMEOUT_SECS,
    )))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    stream.set_nodelay(true)?;

    // --- cleartext phase -------------------------------------------------
    let mut reader = HeadReader::new(stream);
    let hello_bytes = match reader.read_head() {
        Ok(bytes) => bytes,
        Err(NetError::Closed) => return Ok(()),
        Err(other) => return Err(other),
    };
    let (hello, _) = Hello::parse(&hello_bytes)?;
    let (mut stream, leftover) = reader.into_parts();

    if hello.version.major != VERSION.major {
        let ack = HelloAck::reject(hello.version, Status::ProtocolVersionMismatch);
        stream.write_all(ack.encode().as_bytes())?;
        stream.flush()?;
        return Ok(());
    }

    let mut ack = HelloAck::new(VERSION);
    ack.cert_key = Some(tls.cert_key.clone());
    stream.write_all(ack.encode().as_bytes())?;
    stream.flush()?;

    // --- encrypted phase -------------------------------------------------
    let stream = crate::Prefixed::new(leftover, stream);
    let conn = ServerConnection::new(tls.config.clone())?;
    let mut stream = StreamOwned::new(conn, stream);

    let mut reader = HeadReader::new(&mut stream);
    let request_bytes = match reader.read_head() {
        Ok(bytes) => bytes,
        Err(NetError::Closed) => return Ok(()),
        Err(other) => return Err(other),
    };
    let (request, _) = Request::parse(&request_bytes)?;
    let body_len = request
        .headers
        .get("content-length")
        .and_then(|text| text.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if body_len > 0 {
        // Reading the body is part of accepting the request; POST handlers
        // arrive with the form pipeline, but the framing works now.
        let _ = reader.read_exact(body_len)?;
    }
    drop(reader);

    let mut reply = handler(&request);
    if reply.headers.get("content-length").is_none() {
        reply
            .headers
            .set("content-length", reply.body.len().to_string())
            .ok();
    }
    reply
        .headers
        .set("connection", "close")
        .expect("literal header is valid");
    if reply.headers.get("content-type").is_none() {
        reply
            .headers
            .set("content-type", "text/lion-html; charset=utf-8")
            .ok();
    }

    let head = Response {
        status: reply.status,
        headers: reply.headers,
    };
    stream.write_all(head.encode().as_bytes())?;
    if !reply.body.is_empty() {
        stream.write_all(&reply.body)?;
    }
    stream.flush()?;
    stream.conn.send_close_notify();
    let _ = stream.flush();
    Ok(())
}

/// Serves connections until the listener is dropped.
///
/// A panic in one handler must not take down the server, so each connection
/// gets its own thread and the result is logged by the caller.
pub fn serve_listener<H>(listener: std::net::TcpListener, tls: Arc<ServerTls>, handler: H) -> !
where
    H: Fn(&Request) -> Reply + Send + Sync + Clone + 'static,
{
    loop {
        let Ok((stream, _peer)) = listener.accept() else {
            continue;
        };
        let tls = tls.clone();
        let handler = handler.clone();
        std::thread::spawn(move || {
            let _ = serve_connection(stream, &tls, handler);
        });
    }
}

/// Case-insensitive method check used by handlers.
pub fn is_read_method(method: &Method) -> bool {
    matches!(method, Method::Get | Method::Head)
}

/// Reads a whole request head from a plain stream. Exposed for tests and
/// tools that speak the protocol without TLS.
pub fn read_head<R: Read>(reader: &mut R) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    loop {
        if let Some(end) = end_of_head(&buf) {
            buf.truncate(end);
            return Ok(buf);
        }
        let mut chunk = [0u8; 4096];
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            return Err(NetError::Closed);
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}
